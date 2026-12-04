//! `.ngal` 打包格式与加密。
//!
//! 文件布局：`NGAL` + 版本号(u32 LE) + 加密后的 zip 数据。
//! 打包模式只用于防止普通用户直接解压，不是强安全方案。

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};

pub const MAGIC: &[u8; 4] = b"NGAL";
#[cfg(not(target_os = "android"))]
pub const FORMAT_VERSION: u32 = 3;
const KEY_BYTES: [u8; 32] = *b"ngal_2026_secret_key_change_me!!";
const NONCE_LEN: usize = 12;

#[cfg(any(test, not(target_os = "android")))]
pub fn encrypt(plain: &[u8]) -> Result<Vec<u8>, String> {
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&KEY_BYTES));
    use chacha20poly1305::aead::{AeadCore, OsRng};
    let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
    let ciphertext = cipher
        .encrypt(&nonce, plain)
        .map_err(|err| format!("加密失败: {err}"))?;
    let mut out = Vec::with_capacity(NONCE_LEN + ciphertext.len());
    out.extend_from_slice(nonce.as_slice());
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn decrypt(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < NONCE_LEN {
        return Err("加密数据长度不足".to_string());
    }
    let (nonce_bytes, ciphertext) = data.split_at(NONCE_LEN);
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&KEY_BYTES));
    let nonce = Nonce::from_slice(nonce_bytes);
    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| "解密失败（数据被篡改或格式不匹配）".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_decrypt_roundtrip() {
        let data = b"ngal-gui packed payload".repeat(64);
        let encrypted = encrypt(&data).expect("encrypt");
        assert_ne!(encrypted, data);
        let decrypted = decrypt(&encrypted).expect("decrypt");
        assert_eq!(decrypted, data);
    }

    #[test]
    fn tampered_payload_is_rejected() {
        let data = b"hello".to_vec();
        let mut encrypted = encrypt(&data).expect("encrypt");
        let last = encrypted.len() - 1;
        encrypted[last] ^= 0xff;
        assert!(decrypt(&encrypted).is_err());
    }
}
