//! The place of one device in the change list of one account.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use uuid::Uuid;

/// Deleted items stay 90 days (`privacy.retention`). A cursor ends one day earlier, so a
/// device cannot miss a deletion.
const MAX_AGE_MS: i64 = 89 * 86_400_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub owner: Uuid,
    /// The device has every change up to this revision.
    pub rev: i64,
    /// Every change that the device does not have is later than this time (Unix ms).
    pub since: i64,
}

impl Cursor {
    pub fn encode(self) -> String {
        let mut bytes = [0; 32];
        bytes[..16].copy_from_slice(self.owner.as_bytes());
        bytes[16..24].copy_from_slice(&self.rev.to_be_bytes());
        bytes[24..].copy_from_slice(&self.since.to_be_bytes());
        URL_SAFE_NO_PAD.encode(bytes)
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let bytes: [u8; 32] = URL_SAFE_NO_PAD.decode(raw).ok()?.try_into().ok()?;
        let number = |at: usize| i64::from_be_bytes(bytes[at..at + 8].try_into().unwrap());
        Some(Self {
            owner: Uuid::from_slice(&bytes[..16]).ok()?,
            rev: number(16),
            since: number(24),
        })
        .filter(|cursor| cursor.rev >= 0 && cursor.since >= 0)
    }

    pub fn is_old(self, now: i64) -> bool {
        now - self.since > MAX_AGE_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_survives_the_trip_and_other_text_does_not() {
        let cursor = Cursor {
            owner: Uuid::from_u128(7),
            rev: 1234,
            since: 1_791_000_000_123,
        };
        assert_eq!(Cursor::parse(&cursor.encode()), Some(cursor));
        let negative = Cursor { rev: -1, ..cursor }.encode();
        for raw in ["", "0", "x".repeat(43).as_str(), &negative] {
            assert_eq!(Cursor::parse(raw), None, "{raw}");
        }
        assert!(!cursor.is_old(cursor.since + MAX_AGE_MS));
        assert!(cursor.is_old(cursor.since + MAX_AGE_MS + 1));
    }
}
