//! Minimal local HTTP forward proxy (CONNECT + plain HTTP), listening only
//! on 127.0.0.1 inside the Network Extension's own sandbox.
//!
//! This replaces an earlier SOCKS5 design: `NEProxySettings` (what a
//! Network/Transparent Proxy Extension uses to tell iOS "send app traffic
//! here") only exposes `httpServer`/`httpsServer` — Apple has no public
//! SOCKS proxy API here, despite SOCKS being the more natural fit for a
//! generic outbound. HTTP CONNECT covers HTTPS (the bulk of traffic) by
//! opening an opaque tunnel exactly like SOCKS5 CONNECT did; plain HTTP
//! requests are forwarded by re-sending the request line/headers we
//! already buffered, then relaying the rest byte-for-byte.
//!
//! Known limitation worth being upfront about: `NEProxySettings` only
//! captures traffic from HTTP-proxy-aware stacks (URLSession, WebKit,
//! most of what apps use). Raw sockets, many UDP flows, and some
//! lower-level networking can bypass it entirely — this is an Apple API
//! constraint, not something fixable from this side. A true per-packet
//! VPN needs `NEPacketTunnelProvider` reading/writing the packet flow
//! directly, which is the heavier, higher-RAM design this project
//! deliberately avoided. If full capture turns out to matter more than
//! RAM footprint, that trade-off should be revisited.

use crate::protocols::{Outbound, Target};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::io::{copy_bidirectional, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

pub struct HttpProxyServer {
    pub local_addr: SocketAddr,
    shutdown: Arc<Notify>,
    pub bytes_up: Arc<AtomicU64>,
    pub bytes_down: Arc<AtomicU64>,
}

impl HttpProxyServer {
    pub async fn start(bind_port: u16, outbound: Arc<dyn Outbound>) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", bind_port)).await?;
        let local_addr = listener.local_addr()?;
        let shutdown = Arc::new(Notify::new());
        let bytes_up = Arc::new(AtomicU64::new(0));
        let bytes_down = Arc::new(AtomicU64::new(0));

        let shutdown2 = shutdown.clone();
        let bu = bytes_up.clone();
        let bd = bytes_down.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = shutdown2.notified() => break,
                    accepted = listener.accept() => {
                        let Ok((client, _)) = accepted else { continue };
                        let outbound = outbound.clone();
                        let bu = bu.clone();
                        let bd = bd.clone();
                        tokio::spawn(async move {
                            let _ = handle_client(client, outbound, bu, bd).await;
                        });
                    }
                }
            }
        });

        Ok(Self {
            local_addr,
            shutdown,
            bytes_up,
            bytes_down,
        })
    }

    pub fn stop(&self) {
        // `notify_one` stores a permit if the accept loop has not reached
        // `select!` yet. `notify_waiters` can lose this shutdown signal.
        self.shutdown.notify_one();
    }
}

/// Reads one HTTP request's start-line + headers (up to the blank line),
/// returning the raw bytes read (so plain-HTTP requests can be replayed
/// verbatim to the upstream) and the parsed (method, target-str, headers).
async fn read_request_head(
    client: &mut BufReader<TcpStream>,
) -> std::io::Result<(Vec<u8>, String, String)> {
    let mut raw = Vec::new();
    let mut line = String::new();
    loop {
        line.clear();
        let n = tokio::io::AsyncBufReadExt::read_line(client, &mut line).await?;
        if n == 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "client closed"));
        }
        raw.extend_from_slice(line.as_bytes());
        if line == "\r\n" || line == "\n" {
            break;
        }
    }
    let request_line = raw
        .split(|&b| b == b'\n')
        .next()
        .map(|l| String::from_utf8_lossy(l).trim().to_string())
        .unwrap_or_default();
    let all = String::from_utf8_lossy(&raw).into_owned();
    Ok((raw, request_line, all))
}

fn host_header(headers: &str) -> Option<String> {
    headers
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("host:"))
        .map(|l| l.splitn(2, ':').nth(1).unwrap_or("").trim().to_string())
}

fn parse_host_port(hostport: &str, default_port: u16) -> Target {
    if let Some((h, p)) = hostport.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            return host_or_ip(h, port);
        }
    }
    host_or_ip(hostport, default_port)
}

fn host_or_ip(host: &str, port: u16) -> Target {
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        Target::Ip(SocketAddr::new(ip, port))
    } else {
        Target::Domain(host.to_string(), port)
    }
}

async fn handle_client(
    client: TcpStream,
    outbound: Arc<dyn Outbound>,
    bytes_up: Arc<AtomicU64>,
    bytes_down: Arc<AtomicU64>,
) -> std::io::Result<()> {
    let mut client = BufReader::new(client);
    let (raw_head, request_line, _all) = read_request_head(&mut client).await?;

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let uri = parts.next().unwrap_or("").to_string();

    let headers = String::from_utf8_lossy(&raw_head).into_owned();

    let target = if method.eq_ignore_ascii_case("CONNECT") {
        parse_host_port(&uri, 443)
    } else if let Some(rest) = uri.strip_prefix("http://") {
        let (hostport, _path) = rest.split_once('/').unwrap_or((rest, ""));
        parse_host_port(hostport, 80)
    } else if let Some(h) = host_header(&headers) {
        parse_host_port(&h, 80)
    } else {
        let inner = client.into_inner();
        let _ = inner.try_write(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
        return Ok(());
    };

    let remote = match outbound.connect(&target).await {
        Ok(s) => s,
        Err(e) => {
            log::warn!("outbound connect to {target} failed: {e}");
            let inner = client.into_inner();
            let _ = inner.try_write(b"HTTP/1.1 502 Bad Gateway\r\nConnection: close\r\n\r\n");
            return Ok(());
        }
    };
    let mut remote = remote;

    if method.eq_ignore_ascii_case("CONNECT") {
        let mut client = client.into_inner();
        client
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await?;
        match copy_bidirectional(&mut client, &mut remote).await {
            Ok((up, down)) => {
                bytes_up.fetch_add(up, Ordering::Relaxed);
                bytes_down.fetch_add(down, Ordering::Relaxed);
            }
            Err(e) => log::debug!("relay for {target} ended: {e}"),
        }
    } else {
        // Plain HTTP: replay the request line + headers we already
        // buffered, then splice the rest of the client<->upstream bytes
        // verbatim (covers any request body and keep-alive follow-ups).
        remote.write_all(&raw_head).await?;
        let mut client = client.into_inner();
        match copy_bidirectional(&mut client, &mut remote).await {
            Ok((up, down)) => {
                bytes_up.fetch_add(up + raw_head.len() as u64, Ordering::Relaxed);
                bytes_down.fetch_add(down, Ordering::Relaxed);
            }
            Err(e) => log::debug!("relay for {target} ended: {e}"),
        }
    }
    Ok(())
}
