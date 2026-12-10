pub use crate::brand::OAUTH_PROXY_BASE_URL;
use crate::config::BundleConfig;
use crate::startgg::OAuthMode;
use crate::util::http_client::HttpClient;
pub use crate::util::oauth::parse_oauth_token_payload;
use crate::util::oauth::{
    exchange_code_directly_endpoints, exchange_code_via_proxy as exchange_via_proxy,
    resolve_oauth_mode,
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

pub async fn exchange_code_directly(
    http_client: &HttpClient,
    token_endpoints: &[String],
    code: &str,
    redirect_uri: &str,
    client_id: &str,
    client_secret: &str,
) -> Result<String, String> {
    exchange_code_directly_endpoints(
        http_client,
        token_endpoints,
        code,
        redirect_uri,
        client_id,
        client_secret,
    )
    .await
}

pub async fn exchange_code_via_proxy(
    http_client: &HttpClient,
    code: &str,
    redirect_uri: &str,
    proxy_base_url: &str,
) -> Result<String, String> {
    exchange_via_proxy(http_client, "startgg", code, redirect_uri, proxy_base_url).await
}

pub async fn exchange_oauth_code_for_token(
    http_client: &HttpClient,
    mode: &OAuthMode,
    token_endpoints: &[String],
    code: &str,
    redirect_uri: &str,
) -> Result<String, String> {
    match mode {
        OAuthMode::Dev {
            client_id,
            client_secret,
        } => {
            exchange_code_directly(
                http_client,
                token_endpoints,
                code,
                redirect_uri,
                client_id,
                client_secret,
            )
            .await
        }
        OAuthMode::Proxy { proxy_base_url } => {
            exchange_code_via_proxy(http_client, code, redirect_uri, proxy_base_url).await
        }
    }
}
