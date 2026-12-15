//! VMess outbound — NOT implemented yet.
//!
//! VMess is fully specified and implementable in pure Rust (AES-128-CFB or
//! AEAD body encryption, keyed from an MD5'd UUID + timestamp); it's more
//! self-contained than VLESS+Reality. This is the most realistic protocol
//! to add next after Shadowsocks — budget it as its own focused pass
//! rather than bolting it on here.

use super::{BoxedStream, Outbound, OutboundError, Target};
use async_trait::async_trait;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct VmessConfig {
    pub server: String,
    pub port: u16,
    pub uuid: String,
    pub alter_id: u16,
    pub security: String,
}

pub struct VmessOutbound;

#[async_trait]
impl Outbound for VmessOutbound {
    fn name(&self) -> &'static str {
        "vmess"
    }
    async fn connect(&self, _target: &Target) -> Result<BoxedStream, OutboundError> {
        Err(OutboundError::NotImplemented("vmess"))
    }
}
