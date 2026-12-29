use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, Payload},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

use crate::AuthError;

pub fn random_bytes<const N: usize>() -> Result<[u8; N], AuthError> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| AuthError::Internal)?;
    Ok(bytes)
}

pub fn token() -> Result<String, AuthError> {
    Ok(URL_SAFE_NO_PAD.encode(random_bytes::<32>()?))
}

pub fn token_hash(token: &str, pepper: &[u8]) -> Result<Vec<u8>, AuthError> {
    let raw = URL_SAFE_NO_PAD
        .decode(token)
        .map_err(|_| AuthError::Invalid)?;
    if raw.len() != 32 {
        return Err(AuthError::Invalid);
    }
    let mut hasher = Sha256::new();
    hasher.update(raw);
    hasher.update(pepper);
    Ok(hasher.finalize().to_vec())
}

pub fn digest(value: &[u8]) -> Vec<u8> {
    Sha256::digest(value).to_vec()
}

pub fn encode(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn key(value: &str) -> Result<[u8; 32], AuthError> {
    URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| AuthError::NotConfigured)?
        .try_into()
        .map_err(|_| AuthError::NotConfigured)
}

pub fn seal(key: &[u8; 32], purpose: &[u8], data: &[u8]) -> Result<Vec<u8>, AuthError> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| AuthError::Internal)?;
    let nonce_bytes = random_bytes::<12>()?;
    let nonce = Nonce::from(nonce_bytes);
    let encrypted = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: data,
                aad: purpose,
            },
        )
        .map_err(|_| AuthError::Internal)?;
    let mut out = nonce_bytes.to_vec();
    out.extend(encrypted);
    Ok(out)
}

pub fn open(key: &[u8; 32], purpose: &[u8], data: &[u8]) -> Result<Vec<u8>, AuthError> {
    if data.len() < 28 {
        return Err(AuthError::Invalid);
    }
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| AuthError::Internal)?;
    let nonce = Nonce::from(<[u8; 12]>::try_from(&data[..12]).map_err(|_| AuthError::Invalid)?);
    cipher
        .decrypt(
            &nonce,
            Payload {
                msg: &data[12..],
                aad: purpose,
            },
        )
        .map_err(|_| AuthError::Invalid)
}

pub fn mac(pepper: &[u8], subject: &[u8], proof: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(pepper).expect("HMAC accepts any key length");
    mac.update(subject);
    mac.update(proof);
    mac.finalize().into_bytes().to_vec()
}

pub fn verify_mac(pepper: &[u8], subject: &[u8], proof: &[u8], expected: &[u8]) -> bool {
    let mut mac = Hmac::<Sha256>::new_from_slice(pepper).expect("HMAC accepts any key length");
    mac.update(subject);
    mac.update(proof);
    mac.verify_slice(expected).is_ok()
}

pub fn six_digit_code() -> Result<String, AuthError> {
    loop {
        let value = u32::from_le_bytes(random_bytes()?);
        let ceiling = u32::MAX - u32::MAX % 1_000_000;
        if value < ceiling {
            return Ok(format!("{:06}", value % 1_000_000));
        }
    }
}

pub fn public_id() -> Result<String, AuthError> {
    const ALPHABET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let mut value = String::with_capacity(12);
    while value.len() < 12 {
        for byte in random_bytes::<16>()? {
            if byte < 248 && value.len() < 12 {
                value.push(ALPHABET[(byte % 62) as usize] as char);
            }
        }
    }
    Ok(value)
}
