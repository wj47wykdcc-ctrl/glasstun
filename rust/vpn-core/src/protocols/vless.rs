//! VLESS (+ Reality) outbound — NOT implemented yet.
//!
//! There is no mature, maintained standalone Rust crate for VLESS+Reality
//! today; the protocol and TLS fingerprint-mimicking (uTLS/Reality) live
//! almost entirely in Xray-core (Go). Two realistic paths to real parity
//! with Happ/Incy here:
//!   1. Implement the VLESS wire protocol directly (it's simple: a 16-byte
//!      UUID + command + address, no encryption of its own — it rides on
//!      TLS) and pair it with a Rust TLS stack that supports uTLS-style
//!      ClientHello fingerprinting for Reality (non-trivial: Reality needs
//!      control over the raw TLS handshake bytes).
//!   2. Cross-compile Xray-core's Go library for iOS (`gomobile bind`) and
//!      call it through this same `Outbound` trait via cgo/FFI, keeping
//!      Rust for the tunnel plumbing and UI-facing glue. This is what gets
//!      you full protocol parity fastest.
//! This stub exists so the config schema and UI can already offer VLESS
//! as an option; `connect()` fails loudly instead of silently misbehaving.

use super::{BoxedStream, Outbound, OutboundError, Target};
use async_trait::async_trait;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct VlessConfig {
    pub server: String,
    pub port: u16,
    pub uuid: String,
    pub flow: Option<String>,
    pub reality: Option<RealityConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RealityConfig {
    pub public_key: String,
    pub short_id: String,
    pub server_name: String,
}

pub struct VlessOutbound;

#[async_trait]
impl Outbound for VlessOutbound {
    fn name(&self) -> &'static str {
        "vless"
    }
    async fn connect(&self, _target: &Target) -> Result<BoxedStream, OutboundError> {
        Err(OutboundError::NotImplemented("vless"))
    }
}
