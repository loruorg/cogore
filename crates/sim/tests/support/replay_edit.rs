//! Typed test spans keep invalid-field checks exact under either scalar codec.
#![allow(dead_code)]
use crate::replay_codec::{Identity, Reader, StateBuffer, StateView};
use crate::replay_fields::Value;
use std::ops::Range;

pub struct Edit<'a> {
    payload: &'a [u8],
    pub reader: Reader<'a>,
}
impl<'a> Edit<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        let run = bytes[8..40].try_into().unwrap();
        let view = StateView::open(bytes, &run, bytes.len()).unwrap();
        Self {
            payload: &bytes[88..],
            reader: view.reader(),
        }
    }
    pub fn value<T: Value>(&mut self) -> (T, Range<usize>) {
        let start = self.payload.len() - self.reader.remaining();
        let value = T::read(&mut self.reader).unwrap();
        (value, start..self.payload.len() - self.reader.remaining())
    }
    pub fn floats(&mut self, count: usize) {
        for _ in 0..count {
            self.value::<f64>();
        }
    }
    pub fn optional_float(&mut self) {
        if self.value::<bool>().0 {
            self.value::<f64>();
        }
    }
    pub fn float_vec(&mut self) {
        let count = self.value::<u32>().0;
        self.floats(count as usize);
    }
    pub fn replace<T: Value>(&self, span: Range<usize>, value: T) -> Vec<u8> {
        let mut bytes = StateBuffer::new(128).unwrap();
        bytes
            .encode(
                Identity {
                    run: [0; 32],
                    board_state: 0,
                    tick: 0,
                },
                |out| value.write(out),
            )
            .unwrap();
        let mut changed = self.payload[..span.start].to_vec();
        changed.extend_from_slice(&bytes.bytes()[88..]);
        changed.extend_from_slice(&self.payload[span.end..]);
        changed
    }
    pub fn replace_tail<T: Value>(&self, expected: T, bad: T) -> Vec<u8> {
        let mut bytes = StateBuffer::new(128).unwrap();
        bytes
            .encode(
                Identity {
                    run: [0; 32],
                    board_state: 0,
                    tick: 0,
                },
                |out| expected.write(out),
            )
            .unwrap();
        let suffix = &bytes.bytes()[88..];
        let start = self.payload.len() - suffix.len();
        assert_eq!(
            &self.payload[start..],
            suffix,
            "the expected last typed field changed"
        );
        self.replace(start..self.payload.len(), bad)
    }
}
