use std::fmt::{self, Write as _};
use std::fs::{File, OpenOptions};
use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::sync::Arc;

use chrono::{Local, Utc};
use parking_lot::Mutex;
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields, MakeWriter};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

const DEFAULT_FILTER: &str = "warn,Scoreko=info,scoreko_lib=info";
const SCOPE_WIDTH: usize = 10;

const DIM: &str = "\x1b[2m";
const CYAN: &str = "\x1b[36m";
const YELLOW: &str = "\x1b[33m";
const BOLD_RED: &str = "\x1b[1;31m";
const RESET: &str = "\x1b[0m";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Timestamp {
    LocalClock,
    UtcIso,
}

#[derive(Clone, Copy, Debug)]
struct ScorekoFormatter {
    ansi: bool,
    timestamp: Timestamp,
}

#[derive(Default)]
struct EventFields {
    message: String,
    scope: Option<String>,
    extra: Vec<(String, String)>,
}

impl Visit for EventFields {
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "message" => self.message = value.to_string(),
            "scope" => self.scope = Some(value.to_string()),
            name => self.extra.push((name.to_string(), value.to_string())),
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        match field.name() {
            "message" => self.message = format!("{:?}", value),
            "scope" => self.scope = Some(format!("{:?}", value)),
            name => self.extra.push((name.to_string(), format!("{:?}", value))),
        }
    }
}

pub fn scope_from_target(target: &str) -> String {
    let rest = match target.strip_prefix("scoreko_lib") {
        Some("") => return "server".to_string(),
        Some(rest) => rest.trim_start_matches("::"),
        None if target == "Scoreko" => return "core".to_string(),
        None => return target.split("::").next().unwrap_or(target).to_string(),
    };

    let mut parts = rest.split("::");
    let first = parts.next().unwrap_or_default();
    let scope = match first {
        "util" => match parts.next().unwrap_or_default() {
            "http_client" => "http",
            "token_store" => "tokens",
            "oauth" | "oauth_server" => "oauth",
            _ => "server",
        },
        "packs" | "startgg" | "challonge" | "replicants" | "shortcuts" | "updater" | "config"
        | "navigation" => first,
        _ => "server",
    };
    scope.to_string()
}

pub fn decide_ansi(
    no_color: Option<&str>,
    force_color: Option<&str>,
    clicolor_force: Option<&str>,
    is_tty: bool,
) -> bool {
    let non_empty = |v: Option<&str>| v.map(|s| !s.is_empty()).unwrap_or(false);

    if non_empty(no_color) {
        return false;
    }
    if let Some(force) = force_color {
        if force == "0" {
            return false;
        }
        if !force.is_empty() {
            return true;
        }
    }
    if non_empty(clicolor_force) && clicolor_force != Some("0") {
        return true;
    }
    is_tty
}

fn should_use_ansi(is_tty: bool) -> bool {
    let var = |name: &str| std::env::var(name).ok();
    decide_ansi(
        var("NO_COLOR").as_deref(),
        var("FORCE_COLOR").as_deref(),
        var("CLICOLOR_FORCE").as_deref(),
        is_tty,
    )
}

fn level_label(level: Level) -> &'static str {
    match level {
        Level::ERROR => "ERROR",
        Level::WARN => "WARN",
        Level::INFO => "INFO",
        Level::DEBUG => "DEBUG",
        Level::TRACE => "TRACE",
    }
}

fn level_color(level: Level) -> Option<&'static str> {
    match level {
        Level::ERROR => Some(BOLD_RED),
        Level::WARN => Some(YELLOW),
        Level::INFO => Some(CYAN),
        Level::DEBUG | Level::TRACE => Some(DIM),
    }
}

fn paint(out: &mut String, ansi: bool, color: Option<&str>, text: &str) {
    match (ansi, color) {
        (true, Some(code)) => {
            let _ = write!(out, "{code}{text}{RESET}");
        }
        _ => out.push_str(text),
    }
}

fn render_line(
    style: ScorekoFormatter,
    level: Level,
    scope: &str,
    message: &str,
    extra: &[(String, String)],
) -> String {
    let stamp = match style.timestamp {
        Timestamp::LocalClock => Local::now().format("%H:%M:%S").to_string(),
        Timestamp::UtcIso => Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
    };

    let mut line = String::with_capacity(64 + message.len());
    paint(&mut line, style.ansi, Some(DIM), &stamp);
    line.push_str("  ");
    paint(
        &mut line,
        style.ansi,
        level_color(level),
        &format!("{:<5}", level_label(level)),
    );
    line.push_str("  ");
    paint(
        &mut line,
        style.ansi,
        Some(DIM),
        &format!("{:<width$}", scope, width = SCOPE_WIDTH),
    );
    line.push_str("  ");
    line.push_str(message);

    for (key, value) in extra {
        line.push(' ');
        paint(&mut line, style.ansi, Some(DIM), &format!("{key}="));
        line.push_str(value);
    }
    line
}

impl<S, N> FormatEvent<S, N> for ScorekoFormatter
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        _ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let mut fields = EventFields::default();
        event.record(&mut fields);

        let metadata = event.metadata();
        let scope = fields
            .scope
            .unwrap_or_else(|| scope_from_target(metadata.target()));

        let line = render_line(
            *self,
            *metadata.level(),
            &scope,
            &fields.message,
            &fields.extra,
        );
        writeln!(writer, "{line}")
    }
}

#[derive(Clone)]
struct FileLogWriter(Arc<Mutex<File>>);

struct FileLogGuard(Arc<Mutex<File>>);

impl Write for FileLogGuard {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.lock().flush()
    }
}

impl<'a> MakeWriter<'a> for FileLogWriter {
    type Writer = FileLogGuard;

    fn make_writer(&'a self) -> Self::Writer {
        FileLogGuard(self.0.clone())
    }
}

const MAX_LOG_FILE_BYTES: u64 = 5 * 1024 * 1024;

fn rotate_log_if_oversized(log_file_path: &Path) {
    let Ok(meta) = std::fs::metadata(log_file_path) else {
        return;
    };
    if meta.len() < MAX_LOG_FILE_BYTES {
        return;
    }
    let backup_path = log_file_path.with_extension("log.1");
    let _ = std::fs::remove_file(&backup_path);
    let _ = std::fs::rename(log_file_path, &backup_path);
}

pub fn init_logging(log_file_path: &Path, enable_console: bool) {
    if let Some(parent) = log_file_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    rotate_log_if_oversized(log_file_path);

    let file_layer = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file_path)
        .ok()
        .map(|file| {
            tracing_subscriber::fmt::layer()
                .event_format(ScorekoFormatter {
                    ansi: false,
                    timestamp: Timestamp::UtcIso,
                })
                .with_writer(FileLogWriter(Arc::new(Mutex::new(file))))
        });

    let console_layer = enable_console.then(|| {
        tracing_subscriber::fmt::layer()
            .event_format(ScorekoFormatter {
                ansi: should_use_ansi(io::stdout().is_terminal()),
                timestamp: Timestamp::LocalClock,
            })
            .with_writer(io::stdout)
    });

    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER));

    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(console_layer)
        .with(file_layer)
        .try_init();
}

// works before init_logging runs and in the panic hook
pub fn write_fatal(scope: &str, message: &str) {
    let style = ScorekoFormatter {
        ansi: should_use_ansi(io::stderr().is_terminal()),
        timestamp: Timestamp::LocalClock,
    };
    let line = render_line(style, Level::ERROR, scope, message, &[]);
    let _ = writeln!(io::stderr(), "{line}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct SharedBuf(Arc<Mutex<Vec<u8>>>);

    struct SharedBufGuard(Arc<Mutex<Vec<u8>>>);

    impl Write for SharedBufGuard {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for SharedBuf {
        type Writer = SharedBufGuard;

        fn make_writer(&'a self) -> Self::Writer {
            SharedBufGuard(self.0.clone())
        }
    }

    fn capture(style: ScorekoFormatter, emit: impl FnOnce()) -> String {
        let buf = SharedBuf::default();
        let subscriber = tracing_subscriber::registry().with(
            tracing_subscriber::fmt::layer()
                .event_format(style)
                .with_writer(buf.clone()),
        );
        tracing::subscriber::with_default(subscriber, emit);
        let bytes = buf.0.lock().clone();
        String::from_utf8(bytes).unwrap()
    }

    const PLAIN_CONSOLE: ScorekoFormatter = ScorekoFormatter {
        ansi: false,
        timestamp: Timestamp::LocalClock,
    };

    #[test]
    fn scope_from_target_maps_internal_modules() {
        let cases = [
            ("scoreko_lib::packs::service", "packs"),
            ("scoreko_lib::startgg::service", "startgg"),
            ("scoreko_lib::challonge::service", "challonge"),
            ("scoreko_lib::replicants", "replicants"),
            ("scoreko_lib::shortcuts", "shortcuts"),
            ("scoreko_lib::updater", "updater"),
            ("scoreko_lib::config", "config"),
            ("scoreko_lib::navigation", "navigation"),
            ("scoreko_lib::util::http_client", "http"),
            ("scoreko_lib::util::token_store", "tokens"),
            ("scoreko_lib::util::oauth", "oauth"),
            ("scoreko_lib::util::something_else", "server"),
            ("scoreko_lib", "server"),
            ("Scoreko", "core"),
            ("hyper_util::client::legacy", "hyper_util"),
        ];
        for (target, expected) in cases {
            assert_eq!(scope_from_target(target), expected, "target {target}");
        }
    }

    #[test]
    fn decide_ansi_follows_env_and_tty() {
        assert!(decide_ansi(None, None, None, true));
        assert!(!decide_ansi(None, None, None, false));
        assert!(!decide_ansi(Some("1"), Some("1"), None, true));
        assert!(decide_ansi(Some(""), None, None, true));
        assert!(decide_ansi(None, Some("1"), None, false));
        assert!(!decide_ansi(None, Some("0"), None, true));
        assert!(decide_ansi(None, None, Some("1"), false));
        assert!(!decide_ansi(None, None, Some("0"), false));
    }

    #[test]
    fn console_format_aligns_columns_without_ansi() {
        let out = capture(PLAIN_CONSOLE, || {
            tracing::info!(scope = "server", "Listening on {}", "http://127.0.0.1:9090");
            tracing::warn!(scope = "updater", "Update check failed");
        });
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(!out.contains('\x1b'));
        assert!(
            lines[0][8..].starts_with("  INFO   server      Listening on http://127.0.0.1:9090")
        );
        assert!(lines[1][8..].starts_with("  WARN   updater     Update check failed"));
    }

    #[test]
    fn console_format_colors_levels_when_ansi_is_on() {
        let style = ScorekoFormatter {
            ansi: true,
            timestamp: Timestamp::LocalClock,
        };
        let out = capture(style, || {
            tracing::error!(scope = "ws", "boom");
        });
        assert!(out.contains(&format!("{BOLD_RED}ERROR{RESET}")));
        assert!(out.contains(&format!("{DIM}ws        {RESET}")));
        assert!(out.trim_end().ends_with("boom"));
    }

    #[test]
    fn scope_falls_back_to_target_and_extra_fields_render() {
        let out = capture(PLAIN_CONSOLE, || {
            tracing::info!(target: "scoreko_lib::packs::service", pack = "sf6", "Install done");
        });
        assert!(out.contains("INFO   packs       Install done pack=sf6"));
    }

    #[test]
    fn file_format_uses_utc_iso_and_no_ansi() {
        let style = ScorekoFormatter {
            ansi: false,
            timestamp: Timestamp::UtcIso,
        };
        let out = capture(style, || {
            tracing::info!(scope = "core", "Starting");
        });
        assert!(!out.contains('\x1b'));
        let (stamp, rest) = out.split_once("  ").unwrap();
        assert_eq!(stamp.len(), 24);
        assert!(stamp.ends_with('Z') && stamp.contains('T'));
        assert!(rest.starts_with("INFO   core        Starting"));
    }
}
