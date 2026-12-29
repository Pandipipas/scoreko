pub use crate::brand::OAUTH_PROXY_BASE_URL;
use crate::config::BundleConfig;
use crate::startgg::OAuthMode;
use crate::util::http_client::HttpClient;
pub use crate::util::oauth::parse_oauth_token_payload;
use crate::util::oauth::{
    exchange_oauth_code_for_token as exchange_provider_token, resolve_oauth_mode,
};

pub const STARTGG_OAUTH_TOKEN_ENDPOINTS: &[&str] = &[
    "https://www.start.gg/api/-/rest/oauth/access_token",
    "https://api.start.gg/oauth/access_token",
];

pub fn get_oauth_mode_with_proxy(bundle_config: &BundleConfig, proxy_base_url: &str) -> OAuthMode {
    resolve_oauth_mode(
        bundle_config.startgg_client_id.as_deref(),
        bundle_config.startgg_client_secret.as_deref(),
        proxy_base_url,
    )
}

pub async fn exchange_oauth_code_for_token(
    http_client: &HttpClient,
    mode: &OAuthMode,
    token_endpoints: &[String],
    code: &str,
    redirect_uri: &str,
) -> Result<String, String> {
    exchange_provider_token(
        http_client,
        "startgg",
        mode,
        token_endpoints,
        code,
        redirect_uri,
    )
    .await
}
