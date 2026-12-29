//! Private versioned cursor. The fixed binary body is canonical base64url and
//! binds the page boundary to its owner. It carries no peer data or offset.
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use time::OffsetDateTime;
use uuid::Uuid;

const VERSION: u8 = 1;
const BODY_BYTES: usize = 49;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Cursor {
    pub created_at: OffsetDateTime,
    pub id: Uuid,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct InvalidCursor;

impl Cursor {
    pub fn encode(self, owner: Uuid) -> String {
        let mut bytes = [0; BODY_BYTES];
        bytes[0] = VERSION;
        bytes[1..17].copy_from_slice(owner.as_bytes());
        bytes[17..33].copy_from_slice(self.id.as_bytes());
        bytes[33..].copy_from_slice(&self.created_at.unix_timestamp_nanos().to_be_bytes());
        URL_SAFE_NO_PAD.encode(bytes)
    }
    pub fn parse(raw: &str, owner: Uuid) -> Result<Self, InvalidCursor> {
        if raw.is_empty() || raw.len() > 256 || !raw.is_ascii() {
            return Err(InvalidCursor);
        }
        let bytes = URL_SAFE_NO_PAD.decode(raw).map_err(|_| InvalidCursor)?;
        if bytes.len() != BODY_BYTES
            || bytes[0] != VERSION
            || bytes[1..17] != *owner.as_bytes()
            || URL_SAFE_NO_PAD.encode(&bytes) != raw
        {
            return Err(InvalidCursor);
        }
        let id = Uuid::from_slice(&bytes[17..33]).map_err(|_| InvalidCursor)?;
        let instant = i128::from_be_bytes(bytes[33..].try_into().map_err(|_| InvalidCursor)?);
        let created_at =
            OffsetDateTime::from_unix_timestamp_nanos(instant).map_err(|_| InvalidCursor)?;
        Ok(Self { created_at, id })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_keeps_full_time_id_and_owner() {
        let owner = Uuid::from_u128(123);
        for nanos in [-1_234_567_000, 0, 1_791_000_000_123_456_000] {
            let cursor = Cursor {
                created_at: OffsetDateTime::from_unix_timestamp_nanos(nanos).unwrap(),
                id: Uuid::from_u128(456),
            };
            let encoded = cursor.encode(owner);
            assert_eq!(encoded.len(), 66);
            assert_eq!(Cursor::parse(&encoded, owner), Ok(cursor));
            assert_eq!(
                Cursor::parse(&encoded, Uuid::from_u128(124)),
                Err(InvalidCursor)
            );
        }
    }

    #[test]
    fn cursor_rejects_noncanonical_size_version_and_time() {
        let owner = Uuid::from_u128(123);
        let encoded = Cursor {
            created_at: OffsetDateTime::UNIX_EPOCH,
            id: Uuid::from_u128(456),
        }
        .encode(owner);
        for raw in [
            String::new(),
            "é".into(),
            "A".repeat(257),
            format!("{encoded}="),
            format!(" {encoded}"),
            encoded[..65].into(),
        ] {
            assert_eq!(Cursor::parse(&raw, owner), Err(InvalidCursor));
        }
        let good = URL_SAFE_NO_PAD.decode(&encoded).unwrap();
        let mut bad = good.clone();
        bad[0] = 2;
        assert_eq!(
            Cursor::parse(&URL_SAFE_NO_PAD.encode(&bad), owner),
            Err(InvalidCursor)
        );
        bad = good.clone();
        bad.push(0);
        assert_eq!(
            Cursor::parse(&URL_SAFE_NO_PAD.encode(&bad), owner),
            Err(InvalidCursor)
        );
        bad = good;
        bad[33..].copy_from_slice(&i128::MAX.to_be_bytes());
        assert_eq!(
            Cursor::parse(&URL_SAFE_NO_PAD.encode(&bad), owner),
            Err(InvalidCursor)
        );
    }
}
