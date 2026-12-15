use crate::protocols::hysteria2::{Hysteria2Config, Hysteria2Outbound};
use crate::protocols::shadowsocks::{ShadowsocksConfig, ShadowsocksOutbound};
use crate::protocols::trojan::{TrojanConfig, TrojanOutbound};
use crate::protocols::vless::{VlessConfig, VlessOutbound};
use crate::protocols::vmess::{VmessConfig, VmessOutbound};
use crate::protocols::{Outbound, OutboundError};
use serde::Deserialize;
use std::sync::Arc;

/// Top-level config handed in from Swift as JSON. One of these per
/// configured server/subscription entry.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "protocol", rename_all = "lowercase")]
pub enum ProtocolConfig {
    Shadowsocks(ShadowsocksConfig),
    Vless(VlessConfig),
    Vmess(VmessConfig),
    Trojan(TrojanConfig),
    Hysteria2(Hysteria2Config),
}

/// What `vpn_core_start` actually takes: the chosen server plus the local
/// port our SOCKS5 front-end should listen on (0 = pick any free port).
#[derive(Debug, Clone, Deserialize)]
pub struct StartConfig {
    pub outbound: ProtocolConfig,
    #[serde(default)]
    pub local_port: u16,
}

pub fn build_outbound(cfg: &ProtocolConfig) -> Result<Arc<dyn Outbound>, OutboundError> {
    Ok(match cfg.clone() {
        ProtocolConfig::Shadowsocks(c) => Arc::new(ShadowsocksOutbound::new(c)?) as Arc<dyn Outbound>,
        ProtocolConfig::Vless(_) => Arc::new(VlessOutbound) as Arc<dyn Outbound>,
        ProtocolConfig::Vmess(_) => Arc::new(VmessOutbound) as Arc<dyn Outbound>,
        ProtocolConfig::Trojan(_) => Arc::new(TrojanOutbound) as Arc<dyn Outbound>,
        ProtocolConfig::Hysteria2(_) => Arc::new(Hysteria2Outbound) as Arc<dyn Outbound>,
    })
}
