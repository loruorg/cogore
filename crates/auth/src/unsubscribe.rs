//! Signed opaque notice links. The SQL record is the authority for purpose,
//! account, generation, and expiry. No identity is put in the URL.
use crate::{AuthError, crypto};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use cogore_common::config::{NoticeKeys, notice_key_id};

const DOMAIN: &[u8] = b"cogore.unsubscribe.v1\0";
pub const MAX_TOKEN_BYTES: usize = 160;

pub struct IssuedToken {
    pub token: String,
    pub nonce_hash: Vec<u8>,
}

pub struct CheckedToken {
    pub key_id: String,
    pub nonce_hash: Vec<u8>,
}

fn fixed(value: &str) -> Result<[u8; 32], AuthError> {
    let bytes = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| AuthError::Invalid)?;
    if URL_SAFE_NO_PAD.encode(&bytes) != value {
        return Err(AuthError::Invalid);
    }
    bytes.try_into().map_err(|_| AuthError::Invalid)
}

fn parts(token: &str) -> Result<(&str, [u8; 32], [u8; 32]), AuthError> {
    if token.len() > MAX_TOKEN_BYTES || !token.is_ascii() {
        return Err(AuthError::Invalid);
    }
    let mut fields = token.split('.');
    let version = fields.next().ok_or(AuthError::Invalid)?;
    let id = fields.next().ok_or(AuthError::Invalid)?;
    let nonce = fields.next().ok_or(AuthError::Invalid)?;
    let mac = fields.next().ok_or(AuthError::Invalid)?;
    if version != "v1" || !notice_key_id(id) || fields.next().is_some() {
        return Err(AuthError::Invalid);
    }
    Ok((id, fixed(nonce)?, fixed(mac)?))
}

pub fn syntax(token: &str) -> Result<(), AuthError> {
    parts(token).map(|_| ())
}

pub fn issue(keys: &NoticeKeys) -> Result<IssuedToken, AuthError> {
    let id = &keys.current_id;
    let entry = keys.entries.get(id).ok_or(AuthError::NotConfigured)?;
    let nonce = crypto::random_bytes::<32>()?;
    let body = format!("v1.{id}.{}", URL_SAFE_NO_PAD.encode(nonce));
    let key = crypto::key(entry.key.expose())?;
    let mac = crypto::mac(&key, DOMAIN, body.as_bytes());
    Ok(IssuedToken {
        token: format!("{body}.{}", URL_SAFE_NO_PAD.encode(mac)),
        nonce_hash: crypto::digest(&nonce),
    })
}

pub fn check(keys: &NoticeKeys, token: &str) -> Result<CheckedToken, AuthError> {
    let (id, nonce, mac) = parts(token)?;
    let entry = keys.entries.get(id).ok_or(AuthError::Invalid)?;
    let body = token.rsplit_once('.').ok_or(AuthError::Invalid)?.0;
    let key = crypto::key(entry.key.expose())?;
    if !crypto::verify_mac(&key, DOMAIN, body.as_bytes(), &mac) {
        return Err(AuthError::Invalid);
    }
    Ok(CheckedToken {
        key_id: id.into(),
        nonce_hash: crypto::digest(&nonce),
    })
}

pub fn fingerprint(key: &str) -> Result<Vec<u8>, AuthError> {
    let mut bytes = b"cogore.unsubscribe.key.v1\0".to_vec();
    bytes.extend(crypto::key(key)?);
    Ok(crypto::digest(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cogore_common::config::Config;

    fn ring(current: &str, ids: &[u8]) -> NoticeKeys {
        Config::from_values([
            ("APP_ENV".into(),"dev".into()),
            ("UNSUBSCRIBE_CURRENT_KEY_ID".into(),current.into()),
            ("UNSUBSCRIBE_KEYRING".into(), serde_json::to_string(&ids.iter().map(|n| serde_json::json!({"id":format!("k{n}"),"key":URL_SAFE_NO_PAD.encode([*n;32]),"verifyUntil":"2035-01-01T00:00:00Z"})).collect::<Vec<_>>()).unwrap()),
        ]).unwrap().unsubscribe_keys.unwrap()
    }

    #[test]
    fn rapid_rotation_keeps_every_prior_link() {
        let first = issue(&ring("k1", &[1])).unwrap();
        let second = issue(&ring("k2", &[1, 2])).unwrap();
        let third = issue(&ring("k3", &[1, 2, 3])).unwrap();
        let final_ring = ring("k3", &[1, 2, 3]);
        for issued in [first, second, third] {
            assert_eq!(
                check(&final_ring, &issued.token).unwrap().nonce_hash,
                issued.nonce_hash
            );
            assert!(issued.token.len() <= MAX_TOKEN_BYTES);
        }
    }

    #[test]
    fn token_rejects_noncanonical_fields_and_changed_mac() {
        let keys = ring("k1", &[1]);
        let issued = issue(&keys).unwrap();
        for token in [
            format!("{}=", issued.token),
            format!("{}\r\n", issued.token),
            issued.token.replace("v1.", "v2."),
            issued.token.replace(".k1.", ".k2."),
            format!("{}.x", issued.token),
            "x".repeat(161),
        ] {
            assert!(check(&keys, &token).is_err());
        }
        let mut changed = issued.token.into_bytes();
        changed[8] = if changed[8] == b'A' { b'B' } else { b'A' };
        assert!(check(&keys, std::str::from_utf8(&changed).unwrap()).is_err());
    }
}
