//! Bounded UTF-8 transfer. No complete reply is kept in WASM linear memory.
use std::io::{self, Write};

const CHUNK_BYTES: usize = 16 * 1024;

pub(super) struct Utf8Chunks<F> {
    bytes: Vec<u8>,
    push: F,
}
impl<F: FnMut(&str) -> io::Result<()>> Utf8Chunks<F> {
    pub fn new(push: F) -> io::Result<Self> {
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(CHUNK_BYTES)
            .map_err(io::Error::other)?;
        Ok(Self { bytes, push })
    }
    fn emit(&mut self, final_chunk: bool) -> io::Result<()> {
        let valid = match std::str::from_utf8(&self.bytes) {
            Ok(_) => self.bytes.len(),
            Err(error) if !final_chunk && error.error_len().is_none() => error.valid_up_to(),
            Err(error) => return Err(io::Error::new(io::ErrorKind::InvalidData, error)),
        };
        if valid != 0 {
            // The prefix was checked above. Keep at most three incomplete bytes.
            let text = std::str::from_utf8(&self.bytes[..valid]).map_err(io::Error::other)?;
            (self.push)(text)?;
            let remaining = self.bytes.len() - valid;
            self.bytes.copy_within(valid.., 0);
            self.bytes.truncate(remaining);
        }
        Ok(())
    }
    pub fn finish(mut self) -> io::Result<()> {
        self.emit(true)
    }
}
impl<F: FnMut(&str) -> io::Result<()>> Write for Utf8Chunks<F> {
    fn write(&mut self, mut value: &[u8]) -> io::Result<usize> {
        let length = value.len();
        while !value.is_empty() {
            let take = value.len().min(CHUNK_BYTES - self.bytes.len());
            self.bytes.extend_from_slice(&value[..take]);
            value = &value[take..];
            if self.bytes.len() == CHUNK_BYTES {
                self.emit(false)?;
            }
        }
        Ok(length)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.emit(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_point_split_and_chunk_edge_preserves_exact_utf8() {
        for prefix in [
            0,
            1,
            CHUNK_BYTES - 3,
            CHUNK_BYTES - 2,
            CHUNK_BYTES - 1,
            CHUNK_BYTES,
        ] {
            let text = format!("{}é€𐐀{}", "x".repeat(prefix), "尾".repeat(CHUNK_BYTES));
            for width in [1, 2, 3, 7, CHUNK_BYTES - 1, CHUNK_BYTES + 1] {
                let mut rows = Vec::new();
                let mut writer = Utf8Chunks::new(|row: &str| {
                    rows.push(row.to_owned());
                    Ok(())
                })
                .unwrap();
                for chunk in text.as_bytes().chunks(width) {
                    writer.write_all(chunk).unwrap();
                }
                writer.finish().unwrap();
                assert_eq!(rows.concat(), text);
                assert!(
                    rows.iter()
                        .all(|row| !row.is_empty() && row.len() <= CHUNK_BYTES)
                );
            }
        }
    }

    #[test]
    fn invalid_or_incomplete_utf8_and_first_or_later_sink_errors_fail() {
        for input in [&[0xff][..], &[0xe2, 0x82][..]] {
            let mut writer = Utf8Chunks::new(|_: &str| Ok(())).unwrap();
            writer.write_all(input).unwrap();
            assert!(writer.finish().is_err());
        }
        for fail_at in [0, 1, 3] {
            let mut calls = 0;
            let mut writer = Utf8Chunks::new(|_: &str| {
                let call = calls;
                calls += 1;
                if call == fail_at {
                    Err(io::Error::other("Injected sink failure."))
                } else {
                    Ok(())
                }
            })
            .unwrap();
            assert!(writer.write_all(&vec![b'x'; CHUNK_BYTES * 4]).is_err());
            assert_eq!(calls, fail_at + 1);
        }
    }
}
