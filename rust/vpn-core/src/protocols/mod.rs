pub mod hysteria2;
pub mod shadowsocks;
pub mod trojan;
pub mod vless;
pub mod vmess;

use async_trait::async_trait;
use std::fmt;
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncWrite};

/// Where the proxied connection should ultimately go, as given to us by the
/// local SOCKS5 request from the OS. Carries the original hostname when
/// present, so SNI/domain-based routing on the server side keeps working.
#[derive(Debug, Clone)]
pub enum Target {
    Domain(String, u16),
    Ip(std::net::SocketAddr),
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Target::Domain(h, p) => write!(f, "{h}:{p}"),
            Target::Ip(a) => write!(f, "{a}"),
        }
    }
}

#[derive(Debug, Error)]
pub enum OutboundError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("crypto error: {0}")]
    Crypto(#[from] crate::crypto::CryptoError),
    #[error("protocol '{0}' is not implemented yet in this core — see README for where to plug it in")]
    NotImplemented(&'static str),
    #[error("invalid config: {0}")]
    InvalidConfig(String),
}

pub type BoxedStream = Box<dyn AsyncReadWrite + Send + Unpin>;

pub trait AsyncReadWrite: AsyncRead + AsyncWrite {}
impl<T: AsyncRead + AsyncWrite> AsyncReadWrite for T {}

/// Every protocol backend (Shadowsocks, VLESS, VMess, Trojan, Hysteria2, ...)
/// implements this. The SOCKS5 front-end only ever talks to this trait, so
/// adding a protocol never touches the tunnel plumbing.
#[async_trait]
pub trait Outbound: Send + Sync {
    /// Open a logical connection to `target` through the remote proxy and
    /// return something that reads/writes the plaintext bytes of that
    /// connection (encryption happens inside the returned stream).
    async fn connect(&self, target: &Target) -> Result<BoxedStream, OutboundError>;

    fn name(&self) -> &'static str;
}
