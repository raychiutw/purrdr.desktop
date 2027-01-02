use std::sync::Arc;

use reqwest::{Client, ClientBuilder, redirect};
use rustls::crypto::aws_lc_rs;
use rustls::{ClientConfig, Error, RootCertStore};

/// 連公開網站(GitHub、Cloudflare)用的設定:只走 HTTPS、不跟著轉址，經過系統代理。
///
/// 憑證用系統信任的根憑證驗證。自己組是因為 reqwest 預設交給各系統驗證，三種系統的規則會不一樣。
/// 加密用 aws-lc-rs:rustls 已棄用取得 ring 的公開方法。
pub(crate) fn client_builder() -> Result<ClientBuilder, Error> {
    let mut trusted = RootCertStore::empty();
    trusted.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    let encryption = ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()));
    let mut encryption = encryption
        .with_safe_default_protocol_versions()?
        .with_root_certificates(trusted)
        .with_no_client_auth();
    encryption.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Client::builder()
        .tls_backend_preconfigured(encryption)
        .https_only(true)
        .redirect(redirect::Policy::none())
        .user_agent("Purrdr"))
}
