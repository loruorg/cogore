//! One canonical byte boundary for new Path identities. No legacy hash changes.
use super::output::{PathPendingIdentity, PathResultIdentity};
use cogore_content::path::{PathError, PhysicsHash};
use serde::Serialize;
use std::io::{self, Write};

pub(super) const MAX_OUTPUT_BYTES: usize = 32 * 1024 * 1024;

/// Input and comparison factories will use these same exact domains.
#[derive(Clone, Copy)]
pub(super) enum Domain {
    Input,
    Result,
    Pending,
    Grade,
    // Public comparison integration is pending. Keep its exact domain active.
    #[allow(dead_code)]
    Comparison,
}
impl Domain {
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Input => b"cogore/path/input/v1\0",
            Self::Result => b"cogore/path/result/v1\0",
            Self::Grade => b"cogore/path/grade/v1\0",
            Self::Pending => b"cogore/path/pending/v1\0",
            Self::Comparison => b"cogore/path/comparison/v1\0",
        }
    }
}

struct BoundedBytes {
    bytes: Vec<u8>,
    limit: usize,
}
impl Write for BoundedBytes {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > self.limit.saturating_sub(self.bytes.len()) {
            return Err(io::Error::other("Path output exceeds its byte limit."));
        }
        self.bytes
            .try_reserve(bytes.len())
            .map_err(io::Error::other)?;
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Serialize with the existing native writer. The caller supplies checked types.
/// This limits the returned bytes, not the writer's temporary memory.
pub(super) fn canonical_bytes<T: Serialize + ?Sized>(
    value: &T,
    limit: usize,
) -> Result<Vec<u8>, PathError> {
    if limit > MAX_OUTPUT_BYTES {
        return Err(PathError::at("output", "The output limit is too large."));
    }
    let mut output = BoundedBytes {
        bytes: Vec::new(),
        limit,
    };
    crate::canonical_hash::canonical(&mut output, value)
        .map_err(|error| PathError::at("output", error.to_string()))?;
    Ok(output.bytes)
}

pub(super) fn digest<T: Serialize + ?Sized>(
    domain: Domain,
    value: &T,
) -> Result<PhysicsHash, PathError> {
    canonical_digest(domain, value, MAX_OUTPUT_BYTES).map(|(_, hash)| hash)
}

/// Keep the checked canonical input bytes and their hash from one encoding.
pub(super) fn canonical_digest<T: Serialize + ?Sized>(
    domain: Domain,
    value: &T,
    limit: usize,
) -> Result<(Vec<u8>, PhysicsHash), PathError> {
    let bytes = canonical_bytes(value, limit)?;
    let hash = hash_canonical_bytes(domain, &bytes)?;
    Ok((bytes, hash))
}

/// The split engine returns canonical identity bytes. Hash all of them, including
/// fields which the grade projection does not need to decode.
pub(super) fn hash_canonical_bytes(domain: Domain, bytes: &[u8]) -> Result<PhysicsHash, PathError> {
    if bytes.len() > MAX_OUTPUT_BYTES {
        return Err(PathError::at(
            "hash",
            "The identity exceeds its byte limit.",
        ));
    }
    let mut hasher = blake3::Hasher::new();
    hasher.update(domain.bytes());
    hasher.update(bytes);
    let hash = PhysicsHash::new(hasher.finalize().to_hex().to_string())
        .map_err(|error| PathError::at("hash", error))?;
    Ok(hash)
}

pub(super) fn pending_hash(value: &PathPendingIdentity) -> Result<PhysicsHash, PathError> {
    stream::digest(Domain::Pending, |output| {
        let mut object = stream::Object::new(output)?;
        stream::pending_fields(value, &mut object)?;
        object.finish()
    })
}
pub(super) fn result_hash(value: &PathResultIdentity) -> Result<PhysicsHash, PathError> {
    digest(Domain::Result, value)
}

/// Private ordered Path envelopes. Each scalar or row still uses the unchanged
/// canonical writer. Large arrays do not become temporary object field buffers.
pub(super) mod stream {
    use super::{Domain, MAX_OUTPUT_BYTES};
    use cogore_content::path::{PathError, PhysicsHash};
    use serde::Serialize;
    use std::io::{self, Write};

    fn error(message: impl ToString) -> PathError {
        PathError::at("output", message.to_string())
    }
    fn bound(limit: usize) -> Result<(), PathError> {
        if limit > MAX_OUTPUT_BYTES {
            Err(error("The output limit is too large."))
        } else {
            Ok(())
        }
    }
    struct Count {
        bytes: usize,
        limit: usize,
    }
    impl Write for Count {
        fn write(&mut self, value: &[u8]) -> io::Result<usize> {
            if value.len() > self.limit.saturating_sub(self.bytes) {
                return Err(io::Error::other("Path output exceeds its byte limit."));
            }
            self.bytes += value.len();
            Ok(value.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    struct Exact {
        bytes: Vec<u8>,
        limit: usize,
    }
    impl Write for Exact {
        fn write(&mut self, value: &[u8]) -> io::Result<usize> {
            if value.len() > self.limit.saturating_sub(self.bytes.len()) {
                return Err(io::Error::other(
                    "The output differs from its checked size.",
                ));
            }
            self.bytes.extend_from_slice(value);
            Ok(value.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    /// The two passes read the same sealed state. Count first so the returned
    /// buffer has exact capacity and cannot grow while rows are encoded.
    pub fn bytes(
        limit: usize,
        emit: impl Fn(&mut dyn Write) -> Result<(), PathError>,
    ) -> Result<Vec<u8>, PathError> {
        bound(limit)?;
        let mut count = Count { bytes: 0, limit };
        emit(&mut count)?;
        let mut output = Exact {
            bytes: Vec::new(),
            limit: count.bytes,
        };
        output.bytes.try_reserve_exact(count.bytes).map_err(error)?;
        emit(&mut output)?;
        if output.bytes.len() != count.bytes {
            return Err(error("The output differs from its checked size."));
        }
        Ok(output.bytes)
    }
    /// Check the full size before the first external write. The caller keeps
    /// output private until this function succeeds; a sink can fail partway.
    pub fn write(
        limit: usize,
        output: &mut dyn Write,
        emit: impl Fn(&mut dyn Write) -> Result<(), PathError>,
    ) -> Result<(), PathError> {
        bound(limit)?;
        let mut count = Count { bytes: 0, limit };
        emit(&mut count)?;
        struct Checked<'a> {
            output: &'a mut dyn Write,
            remaining: usize,
        }
        impl Write for Checked<'_> {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                if bytes.len() > self.remaining {
                    return Err(io::Error::other(
                        "The output differs from its checked size.",
                    ));
                }
                self.output.write_all(bytes)?;
                self.remaining -= bytes.len();
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                self.output.flush()
            }
        }
        let mut checked = Checked {
            output,
            remaining: count.bytes,
        };
        emit(&mut checked)?;
        if checked.remaining != 0 {
            return Err(error("The output differs from its checked size."));
        }
        Ok(())
    }
    struct Hash {
        hasher: blake3::Hasher,
        count: Count,
    }
    impl Write for Hash {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.count.write_all(bytes)?;
            self.hasher.update(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    pub fn digest(
        domain: Domain,
        emit: impl FnOnce(&mut dyn Write) -> Result<(), PathError>,
    ) -> Result<PhysicsHash, PathError> {
        let mut output = Hash {
            hasher: blake3::Hasher::new(),
            count: Count {
                bytes: 0,
                limit: MAX_OUTPUT_BYTES,
            },
        };
        output.hasher.update(domain.bytes());
        emit(&mut output)?;
        PhysicsHash::new(output.hasher.finalize().to_hex().to_string()).map_err(error)
    }
    pub struct Object<'a> {
        output: &'a mut dyn Write,
        last: Option<&'static str>,
    }
    impl<'a> Object<'a> {
        pub fn new(output: &'a mut dyn Write) -> Result<Self, PathError> {
            output.write_all(b"{").map_err(error)?;
            Ok(Self { output, last: None })
        }
        fn begin(&mut self, key: &'static str) -> Result<(), PathError> {
            if self.last.is_some_and(|last| last >= key) {
                return Err(error("Path output fields are not in canonical order."));
            }
            if self.last.is_some() {
                self.output.write_all(b",").map_err(error)?;
            }
            serde_json::to_writer(&mut self.output, key).map_err(error)?;
            self.output.write_all(b":").map_err(error)?;
            self.last = Some(key);
            Ok(())
        }
        pub fn field<T: Serialize + ?Sized>(
            &mut self,
            key: &'static str,
            value: &T,
        ) -> Result<(), PathError> {
            self.begin(key)?;
            crate::canonical_hash::canonical(&mut self.output, value).map_err(error)
        }
        pub fn array<T: Serialize>(
            &mut self,
            key: &'static str,
            rows: impl IntoIterator<Item = Result<T, PathError>>,
        ) -> Result<(), PathError> {
            self.begin(key)?;
            self.output.write_all(b"[").map_err(error)?;
            for (index, row) in rows.into_iter().enumerate() {
                if index != 0 {
                    self.output.write_all(b",").map_err(error)?;
                }
                crate::canonical_hash::canonical(&mut self.output, &row?).map_err(error)?;
            }
            self.output.write_all(b"]").map_err(error)
        }
        pub fn nested(
            &mut self,
            key: &'static str,
            emit: impl FnOnce(&mut Object<'_>) -> Result<(), PathError>,
        ) -> Result<(), PathError> {
            self.begin(key)?;
            let mut object = Object::new(&mut *self.output)?;
            emit(&mut object)?;
            object.finish()
        }
        pub fn finish(self) -> Result<(), PathError> {
            self.output.write_all(b"}").map_err(error)
        }
    }
    pub fn pending_fields(
        value: &super::PathPendingIdentity,
        object: &mut Object<'_>,
    ) -> Result<(), PathError> {
        use super::super::output::{
            AlphaPendingIdentity, FramePendingIdentity, PathPendingIdentity,
        };
        match value {
            PathPendingIdentity::FrameEvents(FramePendingIdentity {
                input_hash,
                path_set_id,
                time_ps,
                next_serial,
                messages,
                frames,
                queues,
                resources,
                visits,
                events,
            }) => {
                object.array("events", events.iter().map(Ok))?;
                object.array("frames", frames.iter().map(Ok))?;
                object.field("inputHash", input_hash)?;
                object.field("kind", "frameEvents")?;
                object.array("messages", messages.iter().map(Ok))?;
                object.field("nextSerial", next_serial)?;
                object.field("pathSetId", path_set_id)?;
                object.array("queues", queues.iter().map(Ok))?;
                object.array("resources", resources.iter().map(Ok))?;
                object.field("timePs", time_ps)?;
                object.array("visits", visits.iter().map(Ok))
            }
            PathPendingIdentity::AlphaBeta(AlphaPendingIdentity {
                input_hash,
                path_set_id,
                time_ps,
                next_serial,
                messages,
                resources,
                tasks,
                events,
            }) => {
                object.field("events", events)?;
                object.field("inputHash", input_hash)?;
                object.field("kind", "alphaBeta")?;
                object.field("messages", messages)?;
                object.field("nextSerial", next_serial)?;
                object.field("pathSetId", path_set_id)?;
                object.field("resources", resources)?;
                object.field("tasks", tasks)?;
                object.field("timePs", time_ps)
            }
        }
    }
}
