pub use crate::brand::OAUTH_PROXY_BASE_URL;
use crate::challonge::OAuthMode;
use crate::config::BundleConfig;
use crate::util::http_client::HttpClient;
use crate::util::oauth::{
    exchange_oauth_code_for_token as exchange_provider_token, resolve_oauth_mode,
};

pub const CHALLONGE_OAUTH_TOKEN_ENDPOINT: &str = "https://api.challonge.com/oauth/token";

pub fn get_oauth_mode_with_proxy(bundle_config: &BundleConfig, proxy_base_url: &str) -> OAuthMode {
    resolve_oauth_mode(
        bundle_config.challonge_client_id.as_deref(),
        bundle_config.challonge_client_secret.as_deref(),
        proxy_base_url,
    )
}

pub async fn exchange_oauth_code_for_token(
    http_client: &HttpClient,
    mode: &OAuthMode,
    token_endpoint: &str,
    code: &str,
    redirect_uri: &str,
) -> Result<String, String> {
    exchange_provider_token(
        http_client,
        "challonge",
        mode,
        &[token_endpoint.to_string()],
        code,
        redirect_uri,
    )
    .await
}
