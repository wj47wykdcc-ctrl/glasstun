//! Real, working outbound: Shadowsocks AEAD-2017 over TCP.
//!
//! Wire format recap (what this file implements):
//!   client -> server: [client salt, 32B plaintext][seal_chunk(address request)]
//!   server -> client: [server salt, 32B plaintext][seal_chunk(payload)]...
//!   client -> server: [seal_chunk(payload)]...
//! Each direction keeps its own nonce counter, starting at 0, derived from
//! its own salt — that's `AeadSession` below.

use super::{BoxedStream, Outbound, OutboundError, Target};
use crate::crypto::{derive_master_key, AeadSession, Cipher, TAG_LEN};
use async_trait::async_trait;
use rand::RngCore;
use serde::Deserialize;
use tokio::io::{duplex, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const SALT_LEN: usize = 32;

#[derive(Debug, Clone, Deserialize)]
pub struct ShadowsocksConfig {
    pub server: String,
    pub port: u16,
    pub password: String,
    /// e.g. "aes-256-gcm" or "chacha20-ietf-poly1305"
    pub method: String,
}

pub struct ShadowsocksOutbound {
    cfg: ShadowsocksConfig,
    cipher: Cipher,
    master_key: Vec<u8>,
}

impl ShadowsocksOutbound {
    pub fn new(cfg: ShadowsocksConfig) -> Result<Self, OutboundError> {
        let cipher = Cipher::from_method_name(&cfg.method).ok_or_else(|| {
            OutboundError::InvalidConfig(format!("unsupported shadowsocks method '{}'", cfg.method))
        })?;
        let master_key = derive_master_key(&cfg.password, cipher.key_len());
        Ok(Self {
            cfg,
            cipher,
            master_key,
        })
    }
}

fn encode_target(target: &Target) -> Vec<u8> {
    // Shadowsocks SOCKS5-style address encoding.
    let mut out = Vec::new();
    match target {
        Target::Domain(host, port) => {
            out.push(0x03);
            out.push(host.len() as u8);
            out.extend_from_slice(host.as_bytes());
            out.extend_from_slice(&port.to_be_bytes());
        }
        Target::Ip(addr) => match addr {
            std::net::SocketAddr::V4(a) => {
                out.push(0x01);
                out.extend_from_slice(&a.ip().octets());
                out.extend_from_slice(&a.port().to_be_bytes());
            }
            std::net::SocketAddr::V6(a) => {
                out.push(0x04);
                out.extend_from_slice(&a.ip().octets());
                out.extend_from_slice(&a.port().to_be_bytes());
            }
        },
    }
    out
}

#[async_trait]
impl Outbound for ShadowsocksOutbound {
    fn name(&self) -> &'static str {
        "shadowsocks"
    }

    async fn connect(&self, target: &Target) -> Result<BoxedStream, OutboundError> {
        let mut sock = TcpStream::connect((self.cfg.server.as_str(), self.cfg.port)).await?;
        sock.set_nodelay(true).ok();

        // --- handshake ---
        let mut client_salt = vec![0u8; SALT_LEN];
        rand::thread_rng().fill_bytes(&mut client_salt);
        sock.write_all(&client_salt).await?;

        let mut enc = AeadSession::new(self.cipher, &self.master_key, &client_salt);
        let addr_req = encode_target(target);
        let sealed_req = enc.seal_chunk(&addr_req)?;
        sock.write_all(&sealed_req).await?;

        let mut server_salt = vec![0u8; SALT_LEN];
        sock.read_exact(&mut server_salt).await?;
        let dec = AeadSession::new(self.cipher, &self.master_key, &server_salt);

        // --- hand off to a pair of pump tasks over an in-process duplex pipe ---
        let (caller_side, worker_side) = duplex(16 * 1024);
        let (worker_rx, worker_tx) = tokio::io::split(worker_side);
        let (tcp_rx, tcp_tx) = sock.into_split();

        tokio::spawn(pump_upload(worker_rx, enc, tcp_tx));
        tokio::spawn(pump_download(worker_tx, dec, tcp_rx));

        Ok(Box::new(caller_side) as BoxedStream)
    }
}

async fn pump_upload(
    mut plain_rx: impl tokio::io::AsyncRead + Unpin,
    mut enc: AeadSession,
    mut tcp_tx: tokio::net::tcp::OwnedWriteHalf,
) {
    let mut buf = vec![0u8; crate::crypto::MAX_CHUNK];
    loop {
        let n = match plain_rx.read(&mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        let sealed = match enc.seal_chunk(&buf[..n]) {
            Ok(s) => s,
            Err(_) => break,
        };
        if tcp_tx.write_all(&sealed).await.is_err() {
            break;
        }
    }
    let _ = tcp_tx.shutdown().await;
}

async fn pump_download(
    mut plain_tx: impl tokio::io::AsyncWrite + Unpin,
    mut dec: AeadSession,
    mut tcp_rx: tokio::net::tcp::OwnedReadHalf,
) {
    loop {
        let mut len_ct = [0u8; 2 + TAG_LEN];
        if tcp_rx.read_exact(&mut len_ct).await.is_err() {
            break;
        }
        let len_bytes = match dec.open(&len_ct) {
            Ok(b) => b,
            Err(_) => break,
        };
        let len = u16::from_be_bytes([len_bytes[0], len_bytes[1]]) as usize;

        let mut payload_ct = vec![0u8; len + TAG_LEN];
        if tcp_rx.read_exact(&mut payload_ct).await.is_err() {
            break;
        }
        let payload = match dec.open(&payload_ct) {
            Ok(p) => p,
            Err(_) => break,
        };
        if plain_tx.write_all(&payload).await.is_err() {
            break;
        }
    }
}
