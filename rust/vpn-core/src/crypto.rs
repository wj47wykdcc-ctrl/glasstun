//! Shadowsocks AEAD (2017 "AEAD-2017" spec) crypto primitives.
//!
//! This is a from-scratch, dependency-light implementation of the pieces
//! Shadowsocks needs: EVP_BytesToKey (OpenSSL-style MD5 key stretching),
//! HKDF-SHA1 subkey derivation, and the length-prefixed AEAD chunk framing
//! used on the wire. Supports aes-256-gcm and chacha20-ietf-poly1305,
//! which covers what Happ/Incy-style clients offer under "Shadowsocks".

use aes_gcm::aead::{generic_array::GenericArray, Aead, KeyInit, Payload};
use aes_gcm::Aes256Gcm;
use chacha20poly1305::ChaCha20Poly1305;
use hkdf::Hkdf;
use md5::{Digest, Md5};
use sha1::Sha1;
use thiserror::Error;

pub const TAG_LEN: usize = 16;
pub const MAX_CHUNK: usize = 0x3FFF; // 16KB-ish, per spec

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cipher {
    Aes256Gcm,
    Chacha20IetfPoly1305,
}

impl Cipher {
    pub fn key_len(self) -> usize {
        32
    }
    pub fn salt_len(self) -> usize {
        32
    }
    pub fn nonce_len(self) -> usize {
        12
    }

    pub fn from_method_name(name: &str) -> Option<Self> {
        match name {
            "aes-256-gcm" => Some(Cipher::Aes256Gcm),
            "chacha20-ietf-poly1305" | "chacha20-poly1305" => Some(Cipher::Chacha20IetfPoly1305),
            _ => None,
        }
    }
}

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("AEAD open/seal failed (bad key, corrupted stream, or wrong server)")]
    AeadFailure,
    #[error("chunk too large")]
    ChunkTooLarge,
}

/// OpenSSL EVP_BytesToKey with MD5, as Shadowsocks uses to turn a
/// human password into a master key.
pub fn derive_master_key(password: &str, key_len: usize) -> Vec<u8> {
    let mut key = Vec::with_capacity(key_len);
    let mut prev: Vec<u8> = Vec::new();
    while key.len() < key_len {
        let mut hasher = Md5::new();
        hasher.update(&prev);
        hasher.update(password.as_bytes());
        let digest = hasher.finalize();
        prev = digest.to_vec();
        key.extend_from_slice(&digest);
    }
    key.truncate(key_len);
    key
}

/// HKDF-SHA1 "ss-subkey" expansion: per-session subkey from master key + salt.
pub fn derive_subkey(master_key: &[u8], salt: &[u8], key_len: usize) -> Vec<u8> {
    let hk = Hkdf::<Sha1>::new(Some(salt), master_key);
    let mut okm = vec![0u8; key_len];
    hk.expand(b"ss-subkey", &mut okm)
        .expect("key_len is a valid HKDF output length");
    okm
}

/// One direction (encrypt XOR decrypt) of an AEAD-framed Shadowsocks stream.
/// Nonce is a little-endian counter that increments after every chunk,
/// per the spec (never reused, never transmitted).
pub struct AeadSession {
    cipher: Cipher,
    subkey: Vec<u8>,
    nonce_counter: u64,
}

enum Aead2 {
    Aes(Aes256Gcm),
    Chacha(ChaCha20Poly1305),
}

impl AeadSession {
    pub fn new(cipher: Cipher, master_key: &[u8], salt: &[u8]) -> Self {
        let subkey = derive_subkey(master_key, salt, cipher.key_len());
        Self {
            cipher,
            subkey,
            nonce_counter: 0,
        }
    }

    fn build(&self) -> Aead2 {
        match self.cipher {
            Cipher::Aes256Gcm => {
                Aead2::Aes(Aes256Gcm::new(GenericArray::from_slice(&self.subkey)))
            }
            Cipher::Chacha20IetfPoly1305 => {
                Aead2::Chacha(ChaCha20Poly1305::new(GenericArray::from_slice(&self.subkey)))
            }
        }
    }

    fn next_nonce(&mut self) -> [u8; 12] {
        let mut nonce = [0u8; 12];
        nonce[..8].copy_from_slice(&self.nonce_counter.to_le_bytes());
        self.nonce_counter = self.nonce_counter.wrapping_add(1);
        nonce
    }

    pub fn seal(&mut self, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let nonce = self.next_nonce();
        let aead = self.build();
        let payload = Payload {
            msg: plaintext,
            aad: &[],
        };
        match aead {
            Aead2::Aes(a) => a
                .encrypt(GenericArray::from_slice(&nonce), payload)
                .map_err(|_| CryptoError::AeadFailure),
            Aead2::Chacha(a) => a
                .encrypt(GenericArray::from_slice(&nonce), payload)
                .map_err(|_| CryptoError::AeadFailure),
        }
    }

    pub fn open(&mut self, ciphertext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let nonce = self.next_nonce();
        let aead = self.build();
        let payload = Payload {
            msg: ciphertext,
            aad: &[],
        };
        match aead {
            Aead2::Aes(a) => a
                .decrypt(GenericArray::from_slice(&nonce), payload)
                .map_err(|_| CryptoError::AeadFailure),
            Aead2::Chacha(a) => a
                .decrypt(GenericArray::from_slice(&nonce), payload)
                .map_err(|_| CryptoError::AeadFailure),
        }
    }

    /// Encrypt one chunk as `[len+tag][payload+tag]`, per AEAD-2017 framing.
    pub fn seal_chunk(&mut self, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if plaintext.len() > MAX_CHUNK {
            return Err(CryptoError::ChunkTooLarge);
        }
        let len_bytes = (plaintext.len() as u16).to_be_bytes();
        let mut out = self.seal(&len_bytes)?;
        out.extend(self.seal(plaintext)?);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_chacha() {
        let master = derive_master_key("correct horse battery staple", 32);
        let salt = [7u8; 32];
        let mut enc = AeadSession::new(Cipher::Chacha20IetfPoly1305, &master, &salt);
        let mut dec = AeadSession::new(Cipher::Chacha20IetfPoly1305, &master, &salt);
        let msg = b"hello over the wire";
        let sealed = enc.seal(msg).unwrap();
        let opened = dec.open(&sealed).unwrap();
        assert_eq!(opened, msg);
    }

    #[test]
    fn roundtrip_aes_gcm() {
        let master = derive_master_key("another-password", 32);
        let salt = [3u8; 32];
        let mut enc = AeadSession::new(Cipher::Aes256Gcm, &master, &salt);
        let mut dec = AeadSession::new(Cipher::Aes256Gcm, &master, &salt);
        let msg = b"x";
        let sealed = enc.seal(msg).unwrap();
        let opened = dec.open(&sealed).unwrap();
        assert_eq!(opened, msg);
    }
}
