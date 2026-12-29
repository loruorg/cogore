use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use cogore_auth::crypto;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::Error;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Editor,
    Viewer,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Claims {
    pub doc_id: String,
    pub user_id: Uuid,
    pub session_id: Uuid,
    pub role: Role,
    pub exp: i64,
}

pub fn issue(claims: &Claims, key: &[u8]) -> Result<String, Error> {
    if key.len() < 32 {
        return Err(Error::Permission);
    }
    let body = URL_SAFE_NO_PAD.encode(serde_json::to_vec(claims).map_err(|_| Error::Invalid)?);
    let signature = crypto::mac(key, b"cogore.document.v1:", body.as_bytes());
    Ok(format!("{body}.{}", URL_SAFE_NO_PAD.encode(signature)))
}

pub fn verify(token: &str, key: &[u8], now: i64) -> Result<Claims, Error> {
    if token.len() > 2048 || key.len() < 32 {
        return Err(Error::Permission);
    }
    let (body, signature) = token.split_once('.').ok_or(Error::Permission)?;
    let signature = URL_SAFE_NO_PAD
        .decode(signature)
        .map_err(|_| Error::Permission)?;
    if !crypto::verify_mac(key, b"cogore.document.v1:", body.as_bytes(), &signature) {
        return Err(Error::Permission);
    }
    let claims: Claims = serde_json::from_slice(
        &URL_SAFE_NO_PAD
            .decode(body)
            .map_err(|_| Error::Permission)?,
    )
    .map_err(|_| Error::Permission)?;
    if claims.exp <= now || claims.exp > now + 600 || !valid_id(&claims.doc_id) {
        return Err(Error::Permission);
    }
    Ok(claims)
}

pub fn valid_id(id: &str) -> bool {
    id.len() == 12 && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tokens_bind_document_session_role_and_expiry() {
        let claims = Claims {
            doc_id: "Abcdef123456".into(),
            user_id: Uuid::now_v7(),
            session_id: Uuid::now_v7(),
            role: Role::Viewer,
            exp: 1600,
        };
        let token = issue(&claims, &[1; 32]).unwrap();
        assert_eq!(verify(&token, &[1; 32], 1000).unwrap().role, Role::Viewer);
        assert!(verify(&token, &[2; 32], 1000).is_err());
        assert!(verify(&token, &[1; 32], 1600).is_err());
        assert!(verify(&format!("x{token}"), &[1; 32], 1000).is_err());
        assert!(verify(&token, &[1; 32], 999).is_err());
    }
}
