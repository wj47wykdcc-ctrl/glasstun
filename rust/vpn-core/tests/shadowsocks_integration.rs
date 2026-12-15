//! Spins up a tiny fake Shadowsocks server (same wire format, no real
//! upstream) and drives the real `ShadowsocksOutbound` against it, to
//! prove the handshake + chunk framing actually round-trip end to end —
//! not just the crypto primitives in isolation.

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use vpn_core::crypto::{derive_master_key, AeadSession, Cipher, TAG_LEN};
use vpn_core::protocols::shadowsocks::{ShadowsocksConfig, ShadowsocksOutbound};
use vpn_core::protocols::{Outbound, Target};

const SALT_LEN: usize = 32;

#[tokio::test]
async fn echoes_through_fake_server() {
    let password = "integration-test-password";
    let method = "chacha20-ietf-poly1305";
    let cipher = Cipher::from_method_name(method).unwrap();
    let master_key = derive_master_key(password, cipher.key_len());

    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let server_addr = listener.local_addr().unwrap();

    // Fake server: read client salt + one address-request chunk (discard
    // its contents, we don't need real routing for this test), send our
    // own salt, then echo every chunk we're sent afterwards.
    let server_master_key = master_key.clone();
    tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();

        let mut client_salt = vec![0u8; SALT_LEN];
        sock.read_exact(&mut client_salt).await.unwrap();
        let mut dec = AeadSession::new(cipher, &server_master_key, &client_salt);

        // address-request chunk
        read_chunk(&mut sock, &mut dec).await;

        let mut server_salt = vec![0u8; SALT_LEN];
        rand_fill(&mut server_salt);
        sock.write_all(&server_salt).await.unwrap();
        let mut enc = AeadSession::new(cipher, &server_master_key, &server_salt);

        loop {
            let Some(payload) = try_read_chunk(&mut sock, &mut dec).await else {
                break;
            };
            let sealed = enc.seal_chunk(&payload).unwrap();
            if sock.write_all(&sealed).await.is_err() {
                break;
            }
        }
    });

    let cfg = ShadowsocksConfig {
        server: server_addr.ip().to_string(),
        port: server_addr.port(),
        password: password.to_string(),
        method: method.to_string(),
    };
    let outbound = ShadowsocksOutbound::new(cfg).unwrap();
    let target = Target::Domain("example.com".to_string(), 443);
    let mut stream = outbound.connect(&target).await.unwrap();

    stream.write_all(b"hello through the tunnel").await.unwrap();
    let mut buf = [0u8; 64];
    let n = stream.read(&mut buf).await.unwrap();
    assert_eq!(&buf[..n], b"hello through the tunnel");
}

async fn read_chunk(sock: &mut tokio::net::TcpStream, dec: &mut AeadSession) -> Vec<u8> {
    try_read_chunk(sock, dec).await.expect("expected a chunk")
}

async fn try_read_chunk(sock: &mut tokio::net::TcpStream, dec: &mut AeadSession) -> Option<Vec<u8>> {
    let mut len_ct = [0u8; 2 + TAG_LEN];
    sock.read_exact(&mut len_ct).await.ok()?;
    let len_bytes = dec.open(&len_ct).ok()?;
    let len = u16::from_be_bytes([len_bytes[0], len_bytes[1]]) as usize;
    let mut payload_ct = vec![0u8; len + TAG_LEN];
    sock.read_exact(&mut payload_ct).await.ok()?;
    dec.open(&payload_ct).ok()
}

fn rand_fill(buf: &mut [u8]) {
    use rand::RngCore;
    rand::thread_rng().fill_bytes(buf);
}
