//! Trojan outbound — NOT implemented yet, but the simplest of the lot.
//!
//! Trojan is: SHA-224(password) hex, "\r\n", SOCKS5-style target address,
//! "\r\n", then raw payload — all carried inside a normal TLS connection
//! (so it needs a TLS stack, e.g. `tokio-rustls`, but no custom crypto of
//! its own). Good second candidate after VMess.

use super::{BoxedStream, Outbound, OutboundError, Target};
use async_trait::async_trait;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct TrojanConfig {
    pub server: String,
    pub port: u16,
    pub password: String,
    pub sni: Option<String>,
}

pub struct TrojanOutbound;

#[async_trait]
impl Outbound for TrojanOutbound {
    fn name(&self) -> &'static str {
        "trojan"
    }
    async fn connect(&self, _target: &Target) -> Result<BoxedStream, OutboundError> {
        Err(OutboundError::NotImplemented("trojan"))
    }
}
