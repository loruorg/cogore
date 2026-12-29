use super::{ConfigError, Secret};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/// Separate notice keys. This type and its entries must not implement Debug or
/// Serialize. A deployment retains every verifier until its last link expires.
#[derive(Clone)]
pub struct NoticeKeys {
    pub current_id: String,
    pub entries: BTreeMap<String, NoticeKey>,
}

#[derive(Clone)]
pub struct NoticeKey {
    pub key: Secret,
    pub verify_until: OffsetDateTime,
}

pub const NOTICE_KEY_LIMIT: usize = 256;

pub fn notice_key_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 16
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    id: String,
    key: String,
    verify_until: String,
}

pub(super) fn parse(
    current: Option<String>,
    ring: Option<String>,
) -> Result<Option<NoticeKeys>, ConfigError> {
    let bad = || {
        ConfigError("UNSUBSCRIBE_CURRENT_KEY_ID and UNSUBSCRIBE_KEYRING require a distinct ID, canonical 32-byte key, and UTC verifier expiry for each entry".into())
    };
    let (current, ring) = match (current, ring) {
        (None, None) => return Ok(None),
        (Some(current), Some(ring)) => (current, ring),
        _ => return Err(bad()),
    };
    // Bound both parse bytes and entry count. Reject the whole configuration;
    // never remove a verifier to make a new rotation fit.
    if !notice_key_id(&current) || ring.len() > 65_536 {
        return Err(bad());
    }
    let rows: Vec<Entry> = serde_json::from_str(&ring).map_err(|_| bad())?;
    if rows.len() > NOTICE_KEY_LIMIT {
        return Err(bad());
    }
    let mut entries = BTreeMap::new();
    let mut distinct_keys = BTreeSet::new();
    for row in rows {
        let bytes = URL_SAFE_NO_PAD.decode(&row.key).map_err(|_| bad())?;
        let verify_until = OffsetDateTime::parse(&row.verify_until, &Rfc3339).map_err(|_| bad())?;
        if !notice_key_id(&row.id)
            || bytes.len() != 32
            || bytes.iter().all(|byte| *byte == 0)
            || URL_SAFE_NO_PAD.encode(&bytes) != row.key
            || !distinct_keys.insert(row.key.clone())
            || !verify_until.offset().is_utc()
            || verify_until.unix_timestamp() < 0
            || entries
                .insert(
                    row.id,
                    NoticeKey {
                        key: Secret(row.key),
                        verify_until,
                    },
                )
                .is_some()
        {
            return Err(bad());
        }
    }
    if !entries.contains_key(&current) {
        return Err(bad());
    }
    Ok(Some(NoticeKeys {
        current_id: current,
        entries,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notice_config_keeps_all_rotation_keys_and_never_echoes_a_secret() {
        let rows: Vec<_> = (1u8..=32).map(|n| serde_json::json!({
            "id": format!("k{n}"), "key": URL_SAFE_NO_PAD.encode([n;32]), "verifyUntil": "2035-01-01T00:00:00Z"
        })).collect();
        let keys = parse(
            Some("k32".into()),
            Some(serde_json::to_string(&rows).unwrap()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(keys.entries.len(), 32);
        assert_eq!(
            keys.entries["k1"].key.expose(),
            URL_SAFE_NO_PAD.encode([1; 32])
        );
        for invalid in ["secret\r\nvalue", "PRIVATE_KEY_MUST_NOT_APPEAR"] {
            let error = parse(Some("k1".into()), Some(invalid.into()))
                .err()
                .unwrap();
            assert!(!error.to_string().contains(invalid));
        }
    }

    #[test]
    fn key_limit_rejects_the_new_ring_without_dropping_any_old_key() {
        let mut rows: Vec<_> = (1u32..=256).map(|n| {
            let mut key = [0u8;32];
            key[..4].copy_from_slice(&n.to_be_bytes());
            serde_json::json!({"id":format!("r{n}"),"key":URL_SAFE_NO_PAD.encode(key),"verifyUntil":"2035-01-01T00:00:00Z"})
        }).collect();
        let accepted = parse(
            Some("r256".into()),
            Some(serde_json::to_string(&rows).unwrap()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(accepted.entries.len(), NOTICE_KEY_LIMIT);
        assert!(accepted.entries.contains_key("r1"));
        rows.push(serde_json::json!({"id":"next","key":URL_SAFE_NO_PAD.encode([9;32]),"verifyUntil":"2035-01-01T00:00:00Z"}));
        assert!(
            parse(
                Some("next".into()),
                Some(serde_json::to_string(&rows).unwrap())
            )
            .is_err()
        );
        assert_eq!(accepted.entries.len(), NOTICE_KEY_LIMIT);
        assert!(accepted.entries.contains_key("r1"));
    }

    #[test]
    fn notice_config_rejects_ambiguous_or_partial_values() {
        let row = serde_json::json!({"id":"k1","key":URL_SAFE_NO_PAD.encode([1;32]),"verifyUntil":"2035-01-01T00:00:00Z"});
        for rows in [serde_json::json!([]), serde_json::json!([row.clone(), row])] {
            assert!(parse(Some("k1".into()), Some(rows.to_string())).is_err());
        }
        assert!(parse(Some("k1".into()), None).is_err());
        assert!(parse(None, Some("[]".into())).is_err());
        assert!(parse(Some("bad.id".into()), Some("[]".into())).is_err());
        assert!(parse(None, None).unwrap().is_none());
    }
}
