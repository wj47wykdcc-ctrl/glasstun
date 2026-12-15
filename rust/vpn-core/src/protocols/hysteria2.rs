//! Hysteria2 outbound — NOT implemented yet.
//!
//! Hysteria2 runs over QUIC with its own congestion control (Brutal) and a
//! custom auth/salamander obfuscation step before the QUIC handshake. A
//! Rust QUIC stack (`quinn`) exists and is solid, but reimplementing
//! Brutal congestion control and salamander obfuscation compatibly with
//! the reference server is real work. Of the five protocols here, this
//! is the biggest lift — plan it as its own milestone, likely after
//! VMess and Trojan are done.

use super::{BoxedStream, Outbound, OutboundError, Target};
use async_trait::async_trait;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Hysteria2Config {
    pub server: String,
    pub port: u16,
    pub password: String,
}

pub struct Hysteria2Outbound;

#[async_trait]
impl Outbound for Hysteria2Outbound {
    fn name(&self) -> &'static str {
        "hysteria2"
    }
    async fn connect(&self, _target: &Target) -> Result<BoxedStream, OutboundError> {
        Err(OutboundError::NotImplemented("hysteria2"))
    }
}
