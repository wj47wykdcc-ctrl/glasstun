//! Minimal SOCKS5 server (CONNECT only, no auth — it only ever listens on
//! 127.0.0.1 inside the Network Extension's own sandbox, so there is no
//! one else on the box to authenticate against). This is what
//! `NEProxySettings` on the iOS side points the whole device at; it's the
//! only "tunnel" plumbing this core needs, which is exactly why RAM use
//! stays low — no user-space TCP/IP stack to run.

use crate::protocols::{Outbound, Target};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::io::{copy_bidirectional, AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

pub struct Socks5Server {
    pub local_addr: SocketAddr,
    shutdown: Arc<Notify>,
    pub bytes_up: Arc<AtomicU64>,
    pub bytes_down: Arc<AtomicU64>,
}

impl Socks5Server {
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

async fn handle_client(
    mut client: TcpStream,
    outbound: Arc<dyn Outbound>,
    bytes_up: Arc<AtomicU64>,
    bytes_down: Arc<AtomicU64>,
) -> std::io::Result<()> {
    // --- greeting: version + methods, we only ever offer "no auth" ---
    let mut hdr = [0u8; 2];
    client.read_exact(&mut hdr).await?;
    if hdr[0] != 0x05 || hdr[1] == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "invalid SOCKS5 greeting",
        ));
    }
    let nmethods = hdr[1] as usize;
    let mut methods = vec![0u8; nmethods];
    client.read_exact(&mut methods).await?;
    if !methods.contains(&0x00) {
        client.write_all(&[0x05, 0xff]).await?;
        return Ok(());
    }
    client.write_all(&[0x05, 0x00]).await?; // SOCKS5, no-auth

    // --- request: CONNECT only ---
    let mut req = [0u8; 4];
    client.read_exact(&mut req).await?;
    let (version, cmd, reserved, atyp) = (req[0], req[1], req[2], req[3]);
    if version != 0x05 || reserved != 0x00 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "invalid SOCKS5 request header",
        ));
    }

    let target = match atyp {
        0x01 => {
            let mut a = [0u8; 4];
            client.read_exact(&mut a).await?;
            let mut p = [0u8; 2];
            client.read_exact(&mut p).await?;
            Target::Ip(SocketAddr::from((a, u16::from_be_bytes(p))))
        }
        0x03 => {
            let mut l = [0u8; 1];
            client.read_exact(&mut l).await?;
            let mut host = vec![0u8; l[0] as usize];
            client.read_exact(&mut host).await?;
            let mut p = [0u8; 2];
            client.read_exact(&mut p).await?;
            Target::Domain(String::from_utf8_lossy(&host).into_owned(), u16::from_be_bytes(p))
        }
        0x04 => {
            let mut a = [0u8; 16];
            client.read_exact(&mut a).await?;
            let mut p = [0u8; 2];
            client.read_exact(&mut p).await?;
            Target::Ip(SocketAddr::from((a, u16::from_be_bytes(p))))
        }
        _ => {
            reply(&mut client, 0x08).await?; // address type not supported
            return Ok(());
        }
    };

    if cmd != 0x01 {
        reply(&mut client, 0x07).await?; // command not supported (we only do CONNECT)
        return Ok(());
    }

    let remote = match outbound.connect(&target).await {
        Ok(s) => s,
        Err(e) => {
            log::warn!("outbound connect to {target} failed: {e}");
            reply(&mut client, 0x05).await?; // connection refused
            return Ok(());
        }
    };

    reply(&mut client, 0x00).await?; // success

    let mut remote = remote;
    match copy_bidirectional(&mut client, &mut remote).await {
        Ok((up, down)) => {
            bytes_up.fetch_add(up, Ordering::Relaxed);
            bytes_down.fetch_add(down, Ordering::Relaxed);
        }
        Err(e) => log::debug!("relay for {target} ended: {e}"),
    }
    Ok(())
}

async fn reply(client: &mut TcpStream, code: u8) -> std::io::Result<()> {
    // BND.ADDR/BND.PORT are unused by SOCKS5 clients that only do CONNECT
    // (which is all we expose this to), so we always report 0.0.0.0:0.
    client
        .write_all(&[0x05, code, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
        .await
}
