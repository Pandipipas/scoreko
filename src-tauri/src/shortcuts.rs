use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};
use tokio::sync::broadcast;
use tracing::{info, warn};

use crate::replicants::ReplicantStore;

const CUSTOM_LEFT_PLAYER_ID: &str = "__custom_left__";
const CUSTOM_RIGHT_PLAYER_ID: &str = "__custom_right__";
const CUSTOM_LEFT_PARTNER_ID: &str = "__custom_left_partner__";
const CUSTOM_RIGHT_PARTNER_ID: &str = "__custom_right_partner__";
const CURRENT_SHORTCUTS_CONFIG_VERSION: u32 = 2;
const DEFAULT_RESET_SCORES_SHORTCUT: &str = "Alt+0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutAction {
    LeftIncrement,
    LeftDecrement,
    RightIncrement,
    RightDecrement,
    SwapSides,
    ResetScores,
    ClearScoreboard,
    OpenReport,
}

impl ShortcutAction {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "leftIncrement" => Some(Self::LeftIncrement),
            "leftDecrement" => Some(Self::LeftDecrement),
            "rightIncrement" => Some(Self::RightIncrement),
            "rightDecrement" => Some(Self::RightDecrement),
            "swapSides" => Some(Self::SwapSides),
            "resetScores" => Some(Self::ResetScores),
            "clearScoreboard" => Some(Self::ClearScoreboard),
            "openReport" => Some(Self::OpenReport),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::LeftIncrement => "leftIncrement",
            Self::LeftDecrement => "leftDecrement",
            Self::RightIncrement => "rightIncrement",
            Self::RightDecrement => "rightDecrement",
            Self::SwapSides => "swapSides",
            Self::ResetScores => "resetScores",
            Self::ClearScoreboard => "clearScoreboard",
            Self::OpenReport => "openReport",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct GlobalShortcutsConfig {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub bindings: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct GlobalShortcutSyncStatus {
    pub supported: bool,
    pub enabled: bool,
    pub paused: bool,
    pub registered: Vec<String>,
    pub errors: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GlobalShortcutActionEvent {
    pub action: ShortcutAction,
}

fn parse_key_code(token: &str) -> Option<(Code, &'static str, bool)> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return None;
    }

    let upper = trimmed.to_ascii_uppercase();
    let function_key = match upper.as_str() {
        "F1" => Some((Code::F1, "F1")),
        "F2" => Some((Code::F2, "F2")),
        "F3" => Some((Code::F3, "F3")),
        "F4" => Some((Code::F4, "F4")),
        "F5" => Some((Code::F5, "F5")),
        "F6" => Some((Code::F6, "F6")),
        "F7" => Some((Code::F7, "F7")),
        "F8" => Some((Code::F8, "F8")),
        "F9" => Some((Code::F9, "F9")),
        "F10" => Some((Code::F10, "F10")),
        "F11" => Some((Code::F11, "F11")),
        "F12" => Some((Code::F12, "F12")),
        _ => None,
    };
    if let Some((code, label)) = function_key {
        return Some((code, label, true));
    }

    let special_key = match upper.as_str() {
        "ARROWUP" | "UP" => Some((Code::ArrowUp, "ArrowUp")),
        "ARROWDOWN" | "DOWN" => Some((Code::ArrowDown, "ArrowDown")),
        "ARROWLEFT" | "LEFT" => Some((Code::ArrowLeft, "ArrowLeft")),
        "ARROWRIGHT" | "RIGHT" => Some((Code::ArrowRight, "ArrowRight")),
        "SPACE" | "SPACEBAR" => Some((Code::Space, "Space")),
        "ENTER" | "RETURN" => Some((Code::Enter, "Enter")),
        "HOME" => Some((Code::Home, "Home")),
        "END" => Some((Code::End, "End")),
        "PAGEUP" => Some((Code::PageUp, "PageUp")),
        "PAGEDOWN" => Some((Code::PageDown, "PageDown")),
        "INSERT" => Some((Code::Insert, "Insert")),
        "DELETE" => Some((Code::Delete, "Delete")),
        "BACKSPACE" => Some((Code::Backspace, "Backspace")),
        "TAB" => Some((Code::Tab, "Tab")),
        "PLUS" | "EQUAL" | "=" => Some((Code::Equal, "=")),
        "MINUS" | "-" => Some((Code::Minus, "-")),
        "[" | "BRACKETLEFT" => Some((Code::BracketLeft, "[")),
        "]" | "BRACKETRIGHT" => Some((Code::BracketRight, "]")),
        ";" | "SEMICOLON" => Some((Code::Semicolon, ";")),
        "," | "COMMA" => Some((Code::Comma, ",")),
        "." | "PERIOD" => Some((Code::Period, ".")),
        "/" | "SLASH" => Some((Code::Slash, "/")),
        "`" | "BACKQUOTE" => Some((Code::Backquote, "`")),
        _ => None,
    };
    if let Some((code, label)) = special_key {
        return Some((code, label, false));
    }

    if upper.len() == 1 {
        let ch = upper.chars().next()?;
        let code_and_label = match ch {
            'A' => Some((Code::KeyA, "A")),
            'B' => Some((Code::KeyB, "B")),
            'C' => Some((Code::KeyC, "C")),
            'D' => Some((Code::KeyD, "D")),
            'E' => Some((Code::KeyE, "E")),
            'F' => Some((Code::KeyF, "F")),
            'G' => Some((Code::KeyG, "G")),
            'H' => Some((Code::KeyH, "H")),
            'I' => Some((Code::KeyI, "I")),
            'J' => Some((Code::KeyJ, "J")),
            'K' => Some((Code::KeyK, "K")),
            'L' => Some((Code::KeyL, "L")),
            'M' => Some((Code::KeyM, "M")),
            'N' => Some((Code::KeyN, "N")),
            'O' => Some((Code::KeyO, "O")),
            'P' => Some((Code::KeyP, "P")),
            'Q' => Some((Code::KeyQ, "Q")),
            'R' => Some((Code::KeyR, "R")),
            'S' => Some((Code::KeyS, "S")),
            'T' => Some((Code::KeyT, "T")),
            'U' => Some((Code::KeyU, "U")),
            'V' => Some((Code::KeyV, "V")),
            'W' => Some((Code::KeyW, "W")),
            'X' => Some((Code::KeyX, "X")),
            'Y' => Some((Code::KeyY, "Y")),
            'Z' => Some((Code::KeyZ, "Z")),
            '0' => Some((Code::Digit0, "0")),
            '1' => Some((Code::Digit1, "1")),
            '2' => Some((Code::Digit2, "2")),
            '3' => Some((Code::Digit3, "3")),
            '4' => Some((Code::Digit4, "4")),
            '5' => Some((Code::Digit5, "5")),
            '6' => Some((Code::Digit6, "6")),
            '7' => Some((Code::Digit7, "7")),
            '8' => Some((Code::Digit8, "8")),
            '9' => Some((Code::Digit9, "9")),
            _ => None,
        };
        if let Some((code, label)) = code_and_label {
            return Some((code, label, false));
        }
    }

    None
}

// rejects bare keys and Shift+letter combos so we don't hijack normal typing
pub fn parse_global_shortcut_spec(raw: &str) -> Result<(Shortcut, String), String> {
    let parts: Vec<&str> = raw
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();

    if parts.is_empty() {
        return Err("Empty shortcut".to_string());
    }

    let mut modifiers = Modifiers::empty();
    let mut key_code: Option<(Code, &'static str, bool)> = None;

    for part in parts {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers |= Modifiers::CONTROL,
            "alt" | "option" => modifiers |= Modifiers::ALT,
            "shift" => modifiers |= Modifiers::SHIFT,
            "meta" | "cmd" | "command" | "super" => modifiers |= Modifiers::SUPER,
            _ => {
                if key_code.is_some() {
                    return Err(format!("Shortcut specifies multiple keys ('{}')", part));
                }
                key_code = parse_key_code(part);
                if key_code.is_none() {
                    return Err(format!("Unsupported key '{}'", part));
                }
            }
        }
    }

    let (code, label, is_function_key) =
        key_code.ok_or_else(|| "Shortcut does not specify a key".to_string())?;

    let has_safe_modifier =
        modifiers.intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER);
    if !is_function_key && !has_safe_modifier {
        return Err("Shortcuts require Ctrl, Alt, Meta, or F1-F12".to_string());
    }

    let mut normalized_parts: Vec<&str> = Vec::with_capacity(5);
    if modifiers.contains(Modifiers::CONTROL) {
        normalized_parts.push("Ctrl");
    }
    if modifiers.contains(Modifiers::ALT) {
        normalized_parts.push("Alt");
    }
    if modifiers.contains(Modifiers::SHIFT) {
        normalized_parts.push("Shift");
    }
    if modifiers.contains(Modifiers::SUPER) {
        normalized_parts.push("Meta");
    }
    normalized_parts.push(label);

    let mods = if modifiers.is_empty() {
        None
    } else {
        Some(modifiers)
    };

    Ok((Shortcut::new(mods, code), normalized_parts.join("+")))
}

fn clamp_score(value: i64) -> i64 {
    value.clamp(0, 99)
}

fn get_score_field(obj: &serde_json::Map<String, Value>, key: &str) -> i64 {
    obj.get(key)
        .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f.floor() as i64)))
        .map(clamp_score)
        .unwrap_or(0)
}

fn take_string(obj: &serde_json::Map<String, Value>, key: &str) -> String {
    obj.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn empty_partner_value() -> Value {
    json!({
        "playerId": "",
        "nameOverride": "",
        "teamOverride": "",
        "countryOverride": ""
    })
}

// mutate replicants directly so overlays update even when the window is minimized
pub fn apply_scoreboard_shortcut_action(
    replicants: &ReplicantStore,
    action: ShortcutAction,
) -> Result<(), String> {
    if action == ShortcutAction::OpenReport {
        return Ok(());
    }

    let mut validation_err: Option<String> = None;
    replicants
        .mutate("scoreboard", |current| {
            let Some(obj) = current.as_object_mut() else {
                validation_err = Some("Scoreboard replicant is not a JSON object".to_string());
                return;
            };

            match action {
                ShortcutAction::LeftIncrement => {
                    let next = clamp_score(get_score_field(obj, "leftScore") + 1);
                    obj.insert("leftScore".to_string(), json!(next));
                }
                ShortcutAction::LeftDecrement => {
                    let next = clamp_score(get_score_field(obj, "leftScore") - 1);
                    obj.insert("leftScore".to_string(), json!(next));
                }
                ShortcutAction::RightIncrement => {
                    let next = clamp_score(get_score_field(obj, "rightScore") + 1);
                    obj.insert("rightScore".to_string(), json!(next));
                }
                ShortcutAction::RightDecrement => {
                    let next = clamp_score(get_score_field(obj, "rightScore") - 1);
                    obj.insert("rightScore".to_string(), json!(next));
                }
                ShortcutAction::SwapSides => {
                    let left_id = take_string(obj, "leftPlayerId");
                    let right_id = take_string(obj, "rightPlayerId");
                    let new_left_id = if right_id == CUSTOM_RIGHT_PLAYER_ID {
                        CUSTOM_LEFT_PLAYER_ID.to_string()
                    } else {
                        right_id
                    };
                    let new_right_id = if left_id == CUSTOM_LEFT_PLAYER_ID {
                        CUSTOM_RIGHT_PLAYER_ID.to_string()
                    } else {
                        left_id
                    };

                    let swap_pairs = [
                        ("leftNameOverride", "rightNameOverride"),
                        ("leftTeamOverride", "rightTeamOverride"),
                        ("leftCountryOverride", "rightCountryOverride"),
                        ("leftCharacter", "rightCharacter"),
                        ("leftAssist", "rightAssist"),
                        ("leftBracketStatus", "rightBracketStatus"),
                    ];

                    let left_score = get_score_field(obj, "leftScore");
                    let right_score = get_score_field(obj, "rightScore");

                    obj.insert("leftPlayerId".to_string(), json!(new_left_id));
                    obj.insert("rightPlayerId".to_string(), json!(new_right_id));
                    obj.insert("leftScore".to_string(), json!(right_score));
                    obj.insert("rightScore".to_string(), json!(left_score));

                    for (left_key, right_key) in swap_pairs {
                        let left_val = take_string(obj, left_key);
                        let right_val = take_string(obj, right_key);
                        obj.insert(left_key.to_string(), json!(right_val));
                        obj.insert(right_key.to_string(), json!(left_val));
                    }

                    let left_sec = obj
                        .get("leftSecondaryCharacters")
                        .filter(|v| v.is_array())
                        .cloned()
                        .unwrap_or_else(|| json!([]));
                    let right_sec = obj
                        .get("rightSecondaryCharacters")
                        .filter(|v| v.is_array())
                        .cloned()
                        .unwrap_or_else(|| json!([]));
                    obj.insert("leftSecondaryCharacters".to_string(), right_sec);
                    obj.insert("rightSecondaryCharacters".to_string(), left_sec);

                    let left_duo = obj
                        .get("leftDuoEnabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let right_duo = obj
                        .get("rightDuoEnabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    obj.insert("leftDuoEnabled".to_string(), json!(right_duo));
                    obj.insert("rightDuoEnabled".to_string(), json!(left_duo));

                    let mut next_left_partner = obj
                        .get("rightPartner")
                        .filter(|v| v.is_object())
                        .cloned()
                        .unwrap_or_else(empty_partner_value);
                    let mut next_right_partner = obj
                        .get("leftPartner")
                        .filter(|v| v.is_object())
                        .cloned()
                        .unwrap_or_else(empty_partner_value);
                    if let Some(p) = next_left_partner.as_object_mut() {
                        if p.get("playerId").and_then(Value::as_str)
                            == Some(CUSTOM_RIGHT_PARTNER_ID)
                        {
                            p.insert("playerId".to_string(), json!(CUSTOM_LEFT_PARTNER_ID));
                        }
                    }
                    if let Some(p) = next_right_partner.as_object_mut() {
                        if p.get("playerId").and_then(Value::as_str) == Some(CUSTOM_LEFT_PARTNER_ID)
                        {
                            p.insert("playerId".to_string(), json!(CUSTOM_RIGHT_PARTNER_ID));
                        }
                    }
                    obj.insert("leftPartner".to_string(), next_left_partner);
                    obj.insert("rightPartner".to_string(), next_right_partner);
                }
                ShortcutAction::ResetScores => {
                    obj.insert("leftScore".to_string(), json!(0));
                    obj.insert("rightScore".to_string(), json!(0));
                }
                ShortcutAction::ClearScoreboard => {
                    for key in [
                        "leftPlayerId",
                        "rightPlayerId",
                        "leftNameOverride",
                        "rightNameOverride",
                        "leftTeamOverride",
                        "rightTeamOverride",
                        "leftCountryOverride",
                        "rightCountryOverride",
                        "leftCharacter",
                        "rightCharacter",
                        "leftAssist",
                        "rightAssist",
                        "leftBracketStatus",
                        "rightBracketStatus",
                        "round",
                    ] {
                        obj.insert(key.to_string(), json!(""));
                    }
                    let empty_partner = empty_partner_value();
                    obj.insert("leftSecondaryCharacters".to_string(), json!([]));
                    obj.insert("rightSecondaryCharacters".to_string(), json!([]));
                    obj.insert("leftPartner".to_string(), empty_partner.clone());
                    obj.insert("rightPartner".to_string(), empty_partner);
                    obj.insert("leftScore".to_string(), json!(0));
                    obj.insert("rightScore".to_string(), json!(0));
                }
                ShortcutAction::OpenReport => {}
            }
        })
        .map_err(|e| format!("Failed to update scoreboard: {}", e))?;

    if let Some(err) = validation_err {
        return Err(err);
    }

    if action == ShortcutAction::ClearScoreboard {
        let _ = replicants.mutate("attachedBracket", |val| {
            if let Some(attached) = val.as_object_mut() {
                if attached
                    .get("activeMatchId")
                    .is_some_and(|id| !id.is_null())
                {
                    attached.insert("activeMatchId".to_string(), Value::Null);
                }
            }
        });
    }

    Ok(())
}

fn migrate_shortcuts_config(mut config: GlobalShortcutsConfig) -> (GlobalShortcutsConfig, bool) {
    if config.version >= CURRENT_SHORTCUTS_CONFIG_VERSION {
        return (config, false);
    }

    // Alt+R collides with NVIDIA/AMD overlays on Windows
    if let Some(binding) = config.bindings.get_mut("resetScores") {
        if let Ok((_, normalized)) = parse_global_shortcut_spec(binding) {
            if normalized == "Alt+R" {
                *binding = DEFAULT_RESET_SCORES_SHORTCUT.to_string();
            }
        }
    }

    config.version = CURRENT_SHORTCUTS_CONFIG_VERSION;
    (config, true)
}

fn format_registration_error(shortcut_label: &str, raw_error: &str) -> String {
    if raw_error
        .to_ascii_lowercase()
        .contains("already registered")
    {
        return format!(
            "Shortcut '{}' is already in use by another application",
            shortcut_label
        );
    }
    raw_error.to_string()
}

struct ShortcutRuntimeState {
    config: GlobalShortcutsConfig,
    status: GlobalShortcutSyncStatus,
    shortcut_actions: HashMap<u32, ShortcutAction>,
    has_synced: bool,
}

pub struct GlobalShortcutService {
    replicants: Arc<ReplicantStore>,
    config_path: PathBuf,
    app_handle: RwLock<Option<AppHandle>>,
    sync_lock: parking_lot::Mutex<()>,
    persist_lock: Arc<parking_lot::Mutex<()>>,
    pending_persist: Arc<parking_lot::Mutex<Option<String>>>,
    state: RwLock<ShortcutRuntimeState>,
    action_tx: broadcast::Sender<GlobalShortcutActionEvent>,
}

impl GlobalShortcutService {
    pub fn new(replicants: Arc<ReplicantStore>, config_path: PathBuf) -> Self {
        let (loaded_config, migrated) = Self::load_persisted_config(&config_path);
        let (action_tx, _) = broadcast::channel(64);
        let loaded_enabled = loaded_config.enabled;
        let service = Self {
            replicants,
            config_path,
            app_handle: RwLock::new(None),
            sync_lock: parking_lot::Mutex::new(()),
            persist_lock: Arc::new(parking_lot::Mutex::new(())),
            pending_persist: Arc::new(parking_lot::Mutex::new(None)),
            state: RwLock::new(ShortcutRuntimeState {
                config: GlobalShortcutsConfig {
                    paused: false,
                    ..loaded_config.clone()
                },
                status: GlobalShortcutSyncStatus {
                    supported: cfg!(desktop),
                    enabled: loaded_enabled,
                    paused: false,
                    registered: Vec::new(),
                    errors: BTreeMap::new(),
                },
                shortcut_actions: HashMap::new(),
                has_synced: false,
            }),
            action_tx,
        };
        if migrated {
            service.persist_config(&loaded_config);
        }
        service
    }

    fn load_persisted_config(config_path: &PathBuf) -> (GlobalShortcutsConfig, bool) {
        let Ok(raw) = fs::read_to_string(config_path) else {
            return (
                GlobalShortcutsConfig {
                    version: CURRENT_SHORTCUTS_CONFIG_VERSION,
                    ..GlobalShortcutsConfig::default()
                },
                false,
            );
        };
        let parsed = serde_json::from_str::<GlobalShortcutsConfig>(&raw).unwrap_or_default();
        migrate_shortcuts_config(parsed)
    }

    fn persist_config(&self, config: &GlobalShortcutsConfig) {
        let persisted = GlobalShortcutsConfig {
            version: config.version.max(CURRENT_SHORTCUTS_CONFIG_VERSION),
            enabled: config.enabled,
            paused: false,
            bindings: config.bindings.clone(),
        };
        let Ok(json_str) = serde_json::to_string_pretty(&persisted) else {
            return;
        };
        // always overwrite the pending slot so out-of-order blocking tasks can't write stale bindings
        *self.pending_persist.lock() = Some(json_str);
        let config_path = self.config_path.clone();
        let persist_lock = self.persist_lock.clone();
        let pending_persist = self.pending_persist.clone();
        let write_fn = move || {
            let _guard = persist_lock.lock();
            while let Some(payload) = pending_persist.lock().take() {
                if let Err(err) = crate::util::fs::write_atomic(&config_path, payload.as_bytes()) {
                    warn!(
                        "Failed to persist global shortcuts config at {}: {:#}",
                        config_path.display(),
                        err
                    );
                }
            }
        };

        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn_blocking(write_fn);
        } else {
            write_fn();
        }
    }

    pub fn set_app_handle(&self, handle: AppHandle) {
        *self.app_handle.write() = Some(handle);
        let current_cfg = self.state.read().config.clone();
        self.sync_config(current_cfg);
    }

    pub fn subscribe_actions(&self) -> broadcast::Receiver<GlobalShortcutActionEvent> {
        self.action_tx.subscribe()
    }

    pub fn get_config(&self) -> GlobalShortcutsConfig {
        self.state.read().config.clone()
    }

    pub fn sync_config(&self, config: GlobalShortcutsConfig) -> GlobalShortcutSyncStatus {
        let _sync_guard = self.sync_lock.lock();
        self.sync_config_locked(config)
    }

    fn sync_config_locked(&self, config: GlobalShortcutsConfig) -> GlobalShortcutSyncStatus {
        let (config, _) = migrate_shortcuts_config(config);
        let app_handle_opt = self.app_handle.read().clone();

        {
            let guard = self.state.read();
            if guard.has_synced
                && app_handle_opt.is_some()
                && guard.config == config
                && guard.status.errors.is_empty()
            {
                return guard.status.clone();
            }
        }

        self.persist_config(&config);

        {
            let mut guard = self.state.write();
            guard.config = config.clone();
            guard.shortcut_actions.clear();
        }

        if let Some(ref handle) = app_handle_opt {
            #[cfg(desktop)]
            {
                let _ = handle.global_shortcut().unregister_all();
            }
        }

        let mut registered_actions: Vec<String> = Vec::new();
        let mut errors: BTreeMap<String, String> = BTreeMap::new();
        let mut action_map: HashMap<u32, ShortcutAction> = HashMap::new();

        if config.enabled && !config.paused {
            let mut seen_ids: HashMap<u32, ShortcutAction> = HashMap::new();

            for (action_key, raw_binding) in &config.bindings {
                let Some(action) = ShortcutAction::from_key(action_key) else {
                    continue;
                };
                let trimmed = raw_binding.trim();
                if trimmed.is_empty() {
                    continue;
                }

                let parsed = match parse_global_shortcut_spec(trimmed) {
                    Ok((sc, _)) => sc,
                    Err(err) => {
                        errors.insert(action_key.clone(), err);
                        continue;
                    }
                };

                if let Some(existing_action) = seen_ids.get(&parsed.id()) {
                    errors.insert(
                        action_key.clone(),
                        format!(
                            "Duplicate shortcut with action '{}'",
                            existing_action.as_str()
                        ),
                    );
                    continue;
                }

                if let Some(ref handle) = app_handle_opt {
                    #[cfg(desktop)]
                    {
                        match handle.global_shortcut().register(parsed) {
                            Ok(()) => {
                                seen_ids.insert(parsed.id(), action);
                                action_map.insert(parsed.id(), action);
                                registered_actions.push(action_key.clone());
                            }
                            Err(err) => {
                                let raw = err.to_string();
                                let message = format_registration_error(trimmed, &raw);
                                warn!(
                                    "Failed to register global shortcut '{}' for {}: {}",
                                    trimmed, action_key, message
                                );
                                errors.insert(action_key.clone(), message);
                            }
                        }
                    }
                    #[cfg(not(desktop))]
                    {
                        errors.insert(
                            action_key.clone(),
                            "Shortcuts are only supported on desktop platforms".to_string(),
                        );
                    }
                } else {
                    // no Tauri window handle (e.g. headless tests)
                    seen_ids.insert(parsed.id(), action);
                    action_map.insert(parsed.id(), action);
                    registered_actions.push(action_key.clone());
                }
            }
        }

        let status = GlobalShortcutSyncStatus {
            supported: cfg!(desktop),
            enabled: config.enabled,
            paused: config.paused,
            registered: registered_actions,
            errors,
        };

        let mut guard = self.state.write();
        guard.shortcut_actions = action_map;
        guard.status = status.clone();
        guard.has_synced = true;

        if config.enabled && !config.paused {
            info!(
                "Synced {} global shortcut(s) ({} error(s))",
                status.registered.len(),
                status.errors.len()
            );
        }

        status
    }

    pub fn set_paused(&self, paused: bool) -> GlobalShortcutSyncStatus {
        let _sync_guard = self.sync_lock.lock();
        let mut current = self.state.read().config.clone();
        current.paused = paused;
        self.sync_config_locked(current)
    }

    pub fn handle_shortcut_id(&self, shortcut_id: u32) {
        let action_opt = self
            .state
            .read()
            .shortcut_actions
            .get(&shortcut_id)
            .copied();
        let Some(action) = action_opt else {
            return;
        };

        if action == ShortcutAction::OpenReport {
            if let Some(ref handle) = *self.app_handle.read() {
                if let Some(win) = handle.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
            let _ = self.action_tx.send(GlobalShortcutActionEvent { action });
            return;
        }

        if let Err(err) = apply_scoreboard_shortcut_action(&self.replicants, action) {
            warn!("Failed to apply action '{}': {}", action.as_str(), err);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BundleConfig;
    use crate::util::fs::TestDir;

    fn make_replicants() -> (TestDir, Arc<ReplicantStore>) {
        let dir = TestDir::new("shortcuts");
        let store = ReplicantStore::new(dir.path().to_path_buf(), &BundleConfig::default())
            .expect("create ReplicantStore");
        (dir, Arc::new(store))
    }

    #[test]
    fn parses_modified_and_function_key_global_shortcuts_and_rejects_bare_keys() {
        let (sc, normalized) =
            parse_global_shortcut_spec("shift+alt+q").expect("valid modified shortcut");
        assert_eq!(normalized, "Alt+Shift+Q");
        assert_eq!(
            sc,
            Shortcut::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyQ)
        );

        let (f9, f9_label) = parse_global_shortcut_spec("F9").expect("F9 allowed");
        assert_eq!(f9_label, "F9");
        assert_eq!(f9, Shortcut::new(None, Code::F9));

        assert!(parse_global_shortcut_spec("Q").is_err());
        assert!(parse_global_shortcut_spec("Shift+R").is_err());
        assert!(parse_global_shortcut_spec("Ctrl+A+B").is_err());
        assert!(parse_global_shortcut_spec("Ctrl+F1+F2").is_err());
    }

    #[test]
    fn applies_score_swap_reset_and_clear_on_replicant_store() {
        let (_dir, replicants) = make_replicants();

        replicants
            .set(
                "scoreboard",
                json!({
                    "leftPlayerId": "__custom_left__",
                    "rightPlayerId": "p2",
                    "leftNameOverride": "Alpha",
                    "rightNameOverride": "",
                    "leftTeamOverride": "T1",
                    "rightTeamOverride": "",
                    "leftCountryOverride": "ES",
                    "rightCountryOverride": "",
                    "leftCharacter": "Ryu",
                    "rightCharacter": "Ken",
                    "leftSecondaryCharacters": ["Akuma"],
                    "rightSecondaryCharacters": ["Luke"],
                    "leftAssist": "sub-zero",
                    "rightAssist": "kung-lao",
                    "leftDuoEnabled": true,
                    "rightDuoEnabled": false,
                    "leftPartner": {
                        "playerId": "__custom_left_partner__",
                        "nameOverride": "PartnerA",
                        "teamOverride": "T1",
                        "countryOverride": "ES"
                    },
                    "rightPartner": {
                        "playerId": "",
                        "nameOverride": "",
                        "teamOverride": "",
                        "countryOverride": ""
                    },
                    "leftScore": 1,
                    "rightScore": 2,
                    "round": "Winners Final",
                    "game": "SF6",
                    "leftBracketStatus": "W",
                    "rightBracketStatus": "L"
                }),
            )
            .unwrap();

        apply_scoreboard_shortcut_action(&replicants, ShortcutAction::LeftIncrement).unwrap();
        let sb = replicants.get("scoreboard").unwrap();
        assert_eq!(sb["leftScore"], 2);

        apply_scoreboard_shortcut_action(&replicants, ShortcutAction::RightDecrement).unwrap();
        let sb = replicants.get("scoreboard").unwrap();
        assert_eq!(sb["rightScore"], 1);

        apply_scoreboard_shortcut_action(&replicants, ShortcutAction::SwapSides).unwrap();
        let sb = replicants.get("scoreboard").unwrap();
        assert_eq!(sb["leftPlayerId"], "p2");
        assert_eq!(sb["rightPlayerId"], "__custom_right__");
        assert_eq!(sb["leftScore"], 1);
        assert_eq!(sb["rightScore"], 2);
        assert_eq!(sb["rightNameOverride"], "Alpha");
        assert_eq!(sb["leftCharacter"], "Ken");
        assert_eq!(sb["rightCharacter"], "Ryu");
        assert_eq!(sb["leftSecondaryCharacters"], json!(["Luke"]));
        assert_eq!(sb["rightSecondaryCharacters"], json!(["Akuma"]));
        assert_eq!(sb["leftAssist"], "kung-lao");
        assert_eq!(sb["rightAssist"], "sub-zero");
        assert_eq!(sb["leftDuoEnabled"], false);
        assert_eq!(sb["rightDuoEnabled"], true);
        assert_eq!(sb["rightPartner"]["playerId"], "__custom_right_partner__");
        assert_eq!(sb["rightPartner"]["nameOverride"], "PartnerA");
        assert_eq!(sb["leftBracketStatus"], "L");
        assert_eq!(sb["rightBracketStatus"], "W");

        apply_scoreboard_shortcut_action(&replicants, ShortcutAction::ResetScores).unwrap();
        let sb = replicants.get("scoreboard").unwrap();
        assert_eq!(sb["leftScore"], 0);
        assert_eq!(sb["rightScore"], 0);
        assert_eq!(sb["leftCharacter"], "Ken");

        apply_scoreboard_shortcut_action(&replicants, ShortcutAction::ClearScoreboard).unwrap();
        let sb = replicants.get("scoreboard").unwrap();
        assert_eq!(sb["leftPlayerId"], "");
        assert_eq!(sb["rightPlayerId"], "");
        assert_eq!(sb["leftAssist"], "");
        assert_eq!(sb["rightAssist"], "");
        assert_eq!(sb["leftSecondaryCharacters"], json!([]));
        assert_eq!(sb["rightSecondaryCharacters"], json!([]));
        assert_eq!(sb["rightPartner"]["playerId"], "");
        assert_eq!(sb["rightDuoEnabled"], true);
        assert_eq!(sb["round"], "");
        assert_eq!(sb["game"], "SF6");
    }

    #[test]
    fn sync_config_reports_duplicate_and_invalid_bindings_cleanly() {
        let (dir, replicants) = make_replicants();
        let svc = GlobalShortcutService::new(replicants, dir.path().join("global-shortcuts.json"));

        let mut bindings = BTreeMap::new();
        bindings.insert("leftIncrement".to_string(), "Alt+Shift+Q".to_string());
        bindings.insert("rightIncrement".to_string(), "Alt+Shift+Q".to_string());
        bindings.insert("leftDecrement".to_string(), "A".to_string());

        let status = svc.sync_config(GlobalShortcutsConfig {
            version: CURRENT_SHORTCUTS_CONFIG_VERSION,
            enabled: true,
            paused: false,
            bindings,
        });

        assert!(status.enabled);
        assert_eq!(status.registered, vec!["leftIncrement".to_string()]);
        assert!(status.errors.contains_key("rightIncrement"));
        assert!(status.errors.contains_key("leftDecrement"));
    }

    #[test]
    fn migrates_unversioned_alt_r_reset_scores_and_preserves_v2_explicit_binding() {
        let (dir, replicants) = make_replicants();
        let config_path = dir.path().join("global-shortcuts.json");
        fs::write(
            &config_path,
            r#"{"enabled":true,"paused":false,"bindings":{"resetScores":"Alt+R","swapSides":"Alt+S"}}"#,
        )
        .unwrap();

        let svc = GlobalShortcutService::new(replicants.clone(), config_path.clone());
        let loaded = svc.get_config();
        assert_eq!(loaded.version, CURRENT_SHORTCUTS_CONFIG_VERSION);
        assert_eq!(
            loaded.bindings.get("resetScores").map(String::as_str),
            Some("Alt+0")
        );
        assert_eq!(
            loaded.bindings.get("swapSides").map(String::as_str),
            Some("Alt+S")
        );

        let persisted: GlobalShortcutsConfig =
            serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
        assert_eq!(persisted.version, CURRENT_SHORTCUTS_CONFIG_VERSION);
        assert_eq!(
            persisted.bindings.get("resetScores").map(String::as_str),
            Some("Alt+0")
        );

        let mut explicit_bindings = BTreeMap::new();
        explicit_bindings.insert("resetScores".to_string(), "Alt+R".to_string());
        let (v2_cfg, migrated) = migrate_shortcuts_config(GlobalShortcutsConfig {
            version: CURRENT_SHORTCUTS_CONFIG_VERSION,
            enabled: true,
            paused: false,
            bindings: explicit_bindings,
        });
        assert!(!migrated);
        assert_eq!(
            v2_cfg.bindings.get("resetScores").map(String::as_str),
            Some("Alt+R")
        );
    }

    #[test]
    fn formats_already_registered_error_cleanly() {
        let formatted = format_registration_error(
            "Alt+R",
            "HotKey already registered: HotKey { mods: Modifiers(ALT), key: KeyR, id: 65572 }",
        );
        assert_eq!(
            formatted,
            "Shortcut 'Alt+R' is already in use by another application"
        );
        assert_eq!(
            format_registration_error("Alt+0", "Some other OS error"),
            "Some other OS error"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn rapid_sync_config_persists_latest_bindings_without_stale_overwrites() {
        let (dir, replicants) = make_replicants();
        let config_path = dir.path().join("global-shortcuts.json");
        let svc = GlobalShortcutService::new(replicants, config_path.clone());

        for idx in 1..=12 {
            let mut bindings = BTreeMap::new();
            bindings.insert("leftIncrement".to_string(), format!("F{}", idx));
            svc.sync_config(GlobalShortcutsConfig {
                version: CURRENT_SHORTCUTS_CONFIG_VERSION,
                enabled: true,
                paused: false,
                bindings,
            });
        }

        // wait for any queued blocking writer to drain
        let _guard = svc.persist_lock.lock();
        drop(_guard);
        for _ in 0..50 {
            if svc.pending_persist.lock().is_none() {
                if let Ok(raw) = fs::read_to_string(&config_path) {
                    if let Ok(persisted) = serde_json::from_str::<GlobalShortcutsConfig>(&raw) {
                        if persisted.bindings.get("leftIncrement").map(String::as_str)
                            == Some("F12")
                        {
                            break;
                        }
                    }
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }

        let persisted: GlobalShortcutsConfig =
            serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
        assert_eq!(
            persisted.bindings.get("leftIncrement").map(String::as_str),
            Some("F12")
        );

        let paused_status = svc.set_paused(true);
        assert!(paused_status.paused);
        let resumed_status = svc.set_paused(false);
        assert!(!resumed_status.paused);
        assert_eq!(
            svc.get_config()
                .bindings
                .get("leftIncrement")
                .map(String::as_str),
            Some("F12")
        );
    }
}
