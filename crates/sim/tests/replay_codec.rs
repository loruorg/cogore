#[path = "../src/replay_codec.rs"]
mod codec;
use codec as replay_codec;
#[path = "../src/replay_fields.rs"]
#[allow(dead_code, unused_macros, unused_imports)]
mod fields;
use fields as replay_fields;

use codec::{CodecError, Identity, StateBuffer, StateView};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

struct Measured;
thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}
unsafe impl GlobalAlloc for Measured {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.try_with(Cell::get).unwrap_or(false) {
            ALLOCATIONS.with(|value| value.set(value.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) };
    }
}
#[global_allocator]
static ALLOCATOR: Measured = Measured;

fn identity() -> Identity {
    Identity {
        run: [17; 32],
        board_state: 7,
        tick: 550,
    }
}

#[test]
fn byte_count_uses_the_exact_encoder_without_allocating() {
    let encode = |out: &mut codec::Writer<'_>| {
        out.u64(17)?;
        out.f64(-0.0)?;
        out.boolean(true)?;
        out.raw(&[27; 1024])
    };
    let mut buffer = StateBuffer::new(2048).unwrap();
    buffer.encode(identity(), encode).unwrap();
    ALLOCATIONS.set(0);
    COUNTING.set(true);
    let measured = codec::encoded_size(encode).unwrap();
    COUNTING.set(false);
    assert_eq!(measured, buffer.bytes().len());
    assert_eq!(ALLOCATIONS.get(), 0);
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn scalar_profile_uses_no_state_buffer_and_preserves_the_exact_bytes() {
    let encode = |out: &mut codec::Writer<'_>| {
        out.u8(7)?;
        out.u16(9)?;
        out.boolean(true)?;
        out.i64(i64::MIN)?;
        out.raw(&[1, 2, 3])?;
        out.u64(0)?;
        out.u64(u64::MAX)?;
        for value in [
            0,
            127,
            128,
            16_383,
            16_384,
            2_097_151,
            2_097_152,
            268_435_455,
            268_435_456,
            u32::MAX,
        ] {
            out.u32(value)?;
        }
        out.length(0, 128)?;
        out.length(128, 128)?;
        out.length(u32::MAX as usize, u32::MAX as usize)?;
        out.f64(0.0)?;
        out.f64(-0.0)?;
        out.f64(1.0)?;
        out.f64(1.5)
    };
    let mut state = StateBuffer::new(512).unwrap();
    state.encode(identity(), encode).unwrap();
    let before = state.bytes().to_vec();
    ALLOCATIONS.set(0);
    COUNTING.set(true);
    let result = codec::profile(encode).unwrap();
    COUNTING.set(false);
    assert_eq!(ALLOCATIONS.get(), 0);
    let actual = if cfg!(feature = "replay-compact") {
        result.estimated_combined_bytes
    } else {
        result.original_bytes
    };
    assert_eq!(actual, state.bytes().len());
    assert_eq!(actual, codec::encoded_size(encode).unwrap());
    assert_eq!(result.original_bytes, 88 + 15 + 16 + 13 * 4 + 4 * 8);
    assert_eq!(result.u32_values, 13);
    assert_eq!(result.u32_varint_bytes, 38);
    assert_eq!(result.length_values, 3);
    assert_eq!(result.length_varint_bytes, 8);
    assert_eq!(result.raw_u64_values, 2);
    assert_eq!(result.f64_values, 4);
    assert_eq!(result.positive_zero, 1);
    assert_eq!(result.negative_zero, 1);
    assert_eq!(result.safe_integer, 1);
    assert_eq!(result.raw_f64, 1);
    assert_eq!(result.f64_tagged_bytes, 13);
    assert_eq!(
        result.estimated_u32_varint_bytes,
        result.original_bytes - 52 + 38
    );
    assert_eq!(
        result.estimated_combined_bytes,
        result.original_bytes - 52 + 38 - 32 + 13
    );
    state.encode(identity(), encode).unwrap();
    assert_eq!(state.bytes(), before);
    // Compare the typed output with the old fixed-width byte form as an oracle.
    let mut legacy = StateBuffer::new(512).unwrap();
    legacy
        .encode(identity(), |out| out.raw(&before[88..]))
        .unwrap();
    assert_eq!(state.bytes(), legacy.bytes());
    let json = serde_json::to_value(result).unwrap();
    assert_eq!(json["original_bytes"], result.original_bytes);
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn scalar_profile_keeps_signed_zero_nan_payloads_and_integer_edges_distinct() {
    let integers = [
        1.0,
        -1.0,
        63.0,
        -64.0,
        64.0,
        -65.0,
        9_007_199_254_740_991.0,
        -9_007_199_254_740_991.0,
    ];
    let raw = [
        9_007_199_254_740_992.0,
        -9_007_199_254_740_992.0,
        1.5,
        f64::from_bits(1),
        f64::from_bits(0x8000_0000_0000_0001),
        f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::from_bits(0x7ff8_0000_0000_0017),
        f64::from_bits(0xfff8_0000_0000_0042),
    ];
    let result = codec::profile(|out| {
        out.f64(0.0)?;
        out.f64(-0.0)?;
        for value in integers.into_iter().chain(raw) {
            out.f64(value)?;
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(result.f64_values, 20);
    assert_eq!(result.positive_zero, 1);
    assert_eq!(result.negative_zero, 1);
    assert_eq!(result.safe_integer, 8);
    assert_eq!(result.raw_f64, 10);
    assert_eq!(result.raw_u64_values, 0);
    // Four two-byte integers, two three-byte integers, two nine-byte integers.
    assert_eq!(result.f64_tagged_bytes, 2 + 4 * 2 + 2 * 3 + 2 * 9 + 10 * 9);
    assert_eq!(
        result.estimated_combined_bytes,
        88 + result.f64_tagged_bytes
    );
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn scalar_profile_reports_growth_and_propagates_the_encoder_error() {
    let empty = codec::profile(|_| Ok(())).unwrap();
    assert_eq!(empty.original_bytes, 88);
    assert_eq!(empty.estimated_combined_bytes, 88);
    let growth = codec::profile(|out| {
        out.u32(u32::MAX)?;
        out.f64(1.5)
    })
    .unwrap();
    assert_eq!(growth.original_bytes, 100);
    assert_eq!(growth.estimated_u32_varint_bytes, 101);
    assert_eq!(growth.estimated_combined_bytes, 102);
    assert_eq!(
        codec::profile(|out| out.length(129, 128)),
        Err(CodecError::InvalidValue)
    );
    assert_eq!(
        codec::profile(|out| {
            out.f64(1.0)?;
            Err(CodecError::Capacity)
        }),
        Err(CodecError::Capacity)
    );
    if usize::BITS > 32 {
        assert_eq!(
            codec::profile(|out| out.length(usize::MAX, usize::MAX)),
            Err(CodecError::Capacity)
        );
    }
}

#[test]
fn host_input_is_initialized_bounded_and_keeps_storage_on_rejection() {
    let mut state = StateBuffer::new(512).unwrap();
    ALLOCATIONS.set(0);
    COUNTING.set(true);
    state.input(256).unwrap().fill(37);
    assert_eq!(state.input(513), Err(CodecError::Capacity));
    assert_eq!(state.bytes(), &[37; 256]);
    assert_eq!(state.input(87), Err(CodecError::Capacity));
    assert_eq!(state.bytes(), &[37; 256]);
    state.input(128).unwrap();
    assert_eq!(&state.input(256).unwrap()[128..], &[0; 128]);
    COUNTING.set(false);
    assert_eq!(ALLOCATIONS.get(), 0);
}

#[test]
fn queue_pool_validation_requires_full_ownership_and_checks_incoming_capacity() {
    let mut state = StateBuffer::new(100).unwrap();
    state.encode(identity(), |_| Ok(())).unwrap();
    let view = StateView::open(state.bytes(), &[17; 32], 100).unwrap();
    let mut reader = view.reader();
    reader
        .reserve_queue(7, [10, 4], [9, 3], [8, 2], [4, 1])
        .unwrap();
    assert_eq!(reader.clone().finish(), Err(CodecError::InvalidValue));
    assert_eq!(
        reader.reserve_queue(7, [10, 4], [9, 3], [3, 0], [5, 2]),
        Err(CodecError::Capacity)
    );
    // A rejected reservation leaves the prior exact sum intact.
    reader
        .reserve_queue(7, [10, 4], [9, 3], [2, 2], [5, 2])
        .unwrap();
    reader.finish().unwrap();
    let mut reader = view.reader();
    reader
        .reserve_queue(7, [10, 4], [9, 3], [0, 0], [4, 1])
        .unwrap();
    assert_eq!(
        reader.reserve_queue(8, [10, 4], [9, 3], [0, 0], [5, 2]),
        Err(CodecError::InvalidValue)
    );
    assert_eq!(
        reader.reserve_queue(7, [10, 4], [9, 3], [0, 0], [6, 2]),
        Err(CodecError::Capacity)
    );
    assert_eq!(reader.finish(), Err(CodecError::InvalidValue));
}

#[test]
fn numbers_round_trip_by_bits_and_bounds_are_checked_before_restore() {
    let patterns = [
        0,
        1,
        (-0.0_f64).to_bits(),
        1.1_f64.to_bits(),
        f64::INFINITY.to_bits(),
        f64::NEG_INFINITY.to_bits(),
        f64::MAX.to_bits(),
        0x7ff8_0000_0000_0017, // Preserve even a diagnostic NaN payload.
        u64::MAX,
    ];
    let mut state = StateBuffer::new(1024).unwrap();
    state
        .encode(identity(), |out| {
            out.length(patterns.len(), 16)?;
            for value in patterns {
                out.f64(f64::from_bits(value))?;
            }
            out.u64(u64::MAX)?;
            out.u32(u32::MAX)?;
            out.boolean(true)?;
            out.boolean(false)
        })
        .unwrap();
    let view = StateView::open(state.bytes(), &[17; 32], 1024).unwrap();
    assert_eq!(view.identity, identity());
    assert_eq!(view.reader().remaining(), state.bytes().len() - 88);
    let mut reader = view.reader();
    assert_eq!(reader.length(8), Err(CodecError::InvalidValue));
    let mut reader = view.reader();
    assert_eq!(reader.length(16).unwrap(), patterns.len());
    for expected in patterns {
        assert_eq!(reader.f64().unwrap().to_bits(), expected);
    }
    assert_eq!(reader.u64().unwrap(), u64::MAX);
    assert_eq!(reader.u32().unwrap(), u32::MAX);
    assert!(reader.boolean().unwrap());
    assert!(!reader.boolean().unwrap());
    reader.finish().unwrap();
    assert_eq!(view.reader().finish(), Err(CodecError::TrailingBytes));
}

#[test]
fn every_header_and_payload_byte_is_covered_by_validation() {
    let mut state = StateBuffer::new(1024).unwrap();
    state.encode(identity(), |out| out.raw(&[9; 256])).unwrap();
    for index in 0..state.bytes().len() {
        let mut corrupt = state.bytes().to_vec();
        corrupt[index] ^= 1;
        assert!(
            StateView::open(&corrupt, &[17; 32], 1024).is_err(),
            "byte {index}"
        );
    }
    for len in 0..state.bytes().len() {
        assert!(StateView::open(&state.bytes()[..len], &[17; 32], 1024).is_err());
    }
    assert!(matches!(
        StateView::open(state.bytes(), &[18; 32], 1024),
        Err(CodecError::WrongRun)
    ));
    assert!(StateView::open(state.bytes(), &[17; 32], 100).is_err());
}

#[test]
fn capacity_errors_leave_no_partial_valid_snapshot() {
    assert!(matches!(StateBuffer::new(0), Err(CodecError::Capacity)));
    assert!(matches!(
        StateBuffer::new(usize::MAX),
        Err(CodecError::Capacity)
    ));
    let mut state = StateBuffer::new(100).unwrap();
    state.encode(identity(), |out| out.u64(1)).unwrap();
    let allocation = state.capacity();
    assert_eq!(
        state.encode(identity(), |out| {
            out.u64(1)?;
            out.u64(2)
        }),
        Err(CodecError::Capacity)
    );
    assert!(state.bytes().is_empty());
    assert_eq!(state.capacity(), allocation);
    assert_eq!(
        state.encode(identity(), |out| out.length(100, 99)),
        Err(CodecError::InvalidValue)
    );
    state.encode(identity(), |out| out.u64(3)).unwrap();
    let view = StateView::open(state.bytes(), &[17; 32], 100).unwrap();
    assert_eq!(view.reader().u64().unwrap(), 3);
}

#[test]
fn invalid_typed_values_and_incomplete_payloads_are_errors() {
    let mut state = StateBuffer::new(100).unwrap();
    state.encode(identity(), |out| out.raw(&[2])).unwrap();
    let view = StateView::open(state.bytes(), &[17; 32], 100).unwrap();
    assert_eq!(view.reader().boolean(), Err(CodecError::InvalidValue));
    assert_eq!(view.reader().u64(), Err(CodecError::Corrupt));
}

#[test]
fn repeated_encode_validation_and_reads_do_not_allocate() {
    let mut state = StateBuffer::new(4096).unwrap();
    ALLOCATIONS.set(0);
    COUNTING.set(true);
    for tick in 0..1000 {
        let id = Identity { tick, ..identity() };
        state
            .encode(id, |out| {
                out.length(100, 100)?;
                for index in 0..100 {
                    out.u64(index * 17 + u64::from(tick))?;
                    out.f64(f64::from(tick) + index as f64 / 7.0)?;
                }
                Ok(())
            })
            .unwrap();
        let view = StateView::open(state.bytes(), &[17; 32], 4096).unwrap();
        assert_eq!(view.identity, id);
        for _ in 0..2 {
            // Validate, then restore from a fresh reader.
            let mut reader = view.reader();
            assert_eq!(reader.length(100).unwrap(), 100);
            for index in 0..100 {
                assert_eq!(reader.u64().unwrap(), index * 17 + u64::from(tick));
                assert_eq!(reader.f64().unwrap(), f64::from(tick) + index as f64 / 7.0);
            }
            reader.finish().unwrap();
        }
    }
    COUNTING.set(false);
    assert_eq!(ALLOCATIONS.get(), 0);
}

#[test]
fn typed_sequences_restore_exact_records_without_capacity_growth() {
    use fields::Value;
    let records = [Some((u64::MAX, -0.0)), None, Some((17, 1.1))];
    let mut state = StateBuffer::new(1024).unwrap();
    state
        .encode(identity(), |out| {
            7u8.write(out)?;
            u16::MAX.write(out)?;
            i64::MIN.write(out)?;
            fields::write_values(&records, 3, out)?;
            fields::write_index(499, 500, out)
        })
        .unwrap();
    let view = StateView::open(state.bytes(), &[17; 32], 1024).unwrap();
    let mut reader = view.reader();
    assert_eq!(u8::read(&mut reader).unwrap(), 7);
    assert_eq!(u16::read(&mut reader).unwrap(), u16::MAX);
    assert_eq!(i64::read(&mut reader).unwrap(), i64::MIN);
    let mut values = Vec::<Option<(u64, f64)>>::with_capacity(3);
    let capacity = values.capacity();
    fields::restore_values(&mut values, 3, &mut reader).unwrap();
    assert_eq!(values, records);
    assert_eq!(values[0].unwrap().1.to_bits(), (-0.0_f64).to_bits());
    assert_eq!(values.capacity(), capacity);
    assert_eq!(fields::read_index(&mut reader, 500).unwrap(), 499);
    reader.finish().unwrap();
}

#[test]
fn corrupt_collection_values_and_capacity_errors_do_not_change_live_state() {
    let mut state = StateBuffer::new(1024).unwrap();
    let mut live = vec![false, false, true];
    state
        .encode(identity(), |out| {
            out.length(3, 3)?;
            out.raw(&[1, 0, 2])
        })
        .unwrap();
    let view = StateView::open(state.bytes(), &[17; 32], 1024).unwrap();
    let mut reader = view.reader();
    assert_eq!(
        fields::restore_values(&mut live, 3, &mut reader),
        Err(CodecError::InvalidValue)
    );
    assert_eq!(live, [false, false, true]);
    assert_eq!(reader.length(3).unwrap(), 3);

    state
        .encode(identity(), |out| fields::write_values(&[true; 4], 4, out))
        .unwrap();
    let view = StateView::open(state.bytes(), &[17; 32], 1024).unwrap();
    let mut reader = view.reader();
    assert_eq!(
        fields::restore_values(&mut live, 4, &mut reader),
        Err(CodecError::Capacity)
    );
    assert_eq!(live, [false, false, true]);
    assert_eq!(reader.length(4).unwrap(), 4);
}

#[test]
fn fixed_layout_and_pool_indices_cannot_change_from_stored_data() {
    let mut state = StateBuffer::new(1024).unwrap();
    state
        .encode(identity(), |out| fields::write_values(&[1.0, 2.0], 4, out))
        .unwrap();
    let view = StateView::open(state.bytes(), &[17; 32], 1024).unwrap();
    let mut fixed = [7.0; 4];
    let mut reader = view.reader();
    assert_eq!(
        fields::restore_fixed(&mut fixed, &mut reader),
        Err(CodecError::InvalidValue)
    );
    assert_eq!(fixed, [7.0; 4]);
    assert_eq!(reader.length(4).unwrap(), 2);
    assert_eq!(
        state.encode(identity(), |out| fields::write_index(500, 500, out)),
        Err(CodecError::InvalidValue)
    );
    state.encode(identity(), |out| out.u32(500)).unwrap();
    let view = StateView::open(state.bytes(), &[17; 32], 1024).unwrap();
    assert_eq!(
        fields::read_index(&mut view.reader(), 500),
        Err(CodecError::InvalidValue)
    );
}

#[test]
fn dynamic_and_fixed_restore_have_no_allocation_including_the_first_restore() {
    let mut state = StateBuffer::new(16384).unwrap();
    let mut dynamic = Vec::<Option<(u64, f64)>>::with_capacity(256);
    let mut fixed = [0.0; 256];
    ALLOCATIONS.set(0);
    COUNTING.set(true);
    for tick in 0..1000u32 {
        let count = tick as usize % 257;
        state
            .encode(Identity { tick, ..identity() }, |out| {
                out.length(count, 256)?;
                for index in 0..count {
                    use fields::Value;
                    Some((index as u64, f64::from(tick) / 3.0)).write(out)?;
                }
                fields::write_values(&[f64::from(tick); 256], 256, out)
            })
            .unwrap();
        let view = StateView::open(state.bytes(), &[17; 32], 16384).unwrap();
        let mut reader = view.reader();
        fields::restore_values(&mut dynamic, 256, &mut reader).unwrap();
        fields::restore_fixed(&mut fixed, &mut reader).unwrap();
        reader.finish().unwrap();
        assert_eq!(dynamic.len(), count);
        assert_eq!(fixed[255], f64::from(tick));
    }
    COUNTING.set(false);
    assert_eq!(ALLOCATIONS.get(), 0);
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ExactRecord {
    first: f64,
    last: f64,
    count: u64,
    pending: Option<f64>,
}
fields::record_fields!(ExactRecord {
    first,
    last,
    count,
    pending,
});

struct FixedModel {
    values: Vec<[f64; 4]>,
    cursor: usize,
    record: ExactRecord,
    label: &'static str,
}
fields::state_fields!(FixedModel {
    state: [values, cursor, record],
    fixed: [label],
});

#[test]
fn complete_payload_validation_precedes_every_live_field_change() {
    use fields::State;
    let source = FixedModel {
        values: vec![[1.1, -0.0, f64::NEG_INFINITY, 7.0]],
        cursor: 42,
        record: ExactRecord {
            first: -1.0,
            last: 3.0,
            count: u64::MAX,
            pending: Some(1.1),
        },
        label: "source",
    };
    let mut target = FixedModel {
        values: vec![[0.0; 4]],
        cursor: 0,
        record: ExactRecord {
            first: 0.0,
            last: 0.0,
            count: 0,
            pending: None,
        },
        label: "compiled",
    };
    let mut state = StateBuffer::new(1024).unwrap();
    state
        .encode(identity(), |out| {
            source.save(out)?;
            out.u8(99)
        })
        .unwrap();
    let view = StateView::open(state.bytes(), &[17; 32], 1024).unwrap();
    assert_eq!(
        fields::restore(&mut target, view.reader()),
        Err(CodecError::TrailingBytes)
    );
    assert_eq!(target.values, [[0.0; 4]]);
    assert_eq!(target.cursor, 0);
    assert_eq!(target.record.pending, None);
    state.encode(identity(), |out| source.save(out)).unwrap();
    let view = StateView::open(state.bytes(), &[17; 32], 1024).unwrap();
    fields::restore(&mut target, view.reader()).unwrap();
    assert_eq!(target.values[0][1].to_bits(), (-0.0_f64).to_bits());
    assert_eq!(target.record, source.record);
    assert_eq!(target.cursor, source.cursor);
    assert_eq!(target.label, "compiled");
}

#[test]
fn wrapped_record_history_preserves_order_and_constructor_capacity() {
    use std::collections::VecDeque;
    let mut source = VecDeque::with_capacity(8);
    for index in 0..20u64 {
        if source.len() == 8 {
            source.pop_front();
        }
        source.push_back(ExactRecord {
            first: index as f64 / 7.0,
            last: index as f64 / 3.0,
            count: index,
            pending: (index % 2 == 0).then_some(-0.0),
        });
    }
    assert!(!source.as_slices().1.is_empty());
    let mut state = StateBuffer::new(4096).unwrap();
    let mut target = VecDeque::with_capacity(32);
    let capacity = target.capacity();
    ALLOCATIONS.set(0);
    COUNTING.set(true);
    state
        .encode(identity(), |out| fields::write_deque(&source, 8, out))
        .unwrap();
    let view = StateView::open(state.bytes(), &[17; 32], 4096).unwrap();
    let mut reader = view.reader();
    fields::restore_deque(&mut target, 8, &mut reader).unwrap();
    reader.finish().unwrap();
    COUNTING.set(false);
    assert_eq!(ALLOCATIONS.get(), 0);
    assert_eq!(target, source);
    assert_eq!(target.capacity(), capacity);
}

#[test]
fn sparse_and_dense_wheels_keep_every_bit_without_tick_allocation() {
    let mut source = vec![0.0; 10000];
    let mut target = vec![17.0; 10000];
    let mut state = StateBuffer::new(100000).unwrap();
    for index in [0, 7, 9999] {
        source[index] = -0.0;
    }
    source[44] = f64::from_bits(0x7ff8_0000_0000_0017);
    ALLOCATIONS.set(0);
    COUNTING.set(true);
    for dense in [false, true] {
        if dense {
            for (index, value) in source.iter_mut().enumerate() {
                *value = index as f64 / 3.0;
            }
        }
        state
            .encode(identity(), |out| fields::save_sparse_f64(&source, out))
            .unwrap();
        if !dense {
            assert!(state.bytes().len() < 200);
        }
        let view = StateView::open(state.bytes(), &[17; 32], 100000).unwrap();
        let mut input = view.reader();
        fields::restore_sparse_f64(&mut target, &mut input).unwrap();
        input.finish().unwrap();
        for (a, b) in source.iter().zip(&target) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
    }
    COUNTING.set(false);
    assert_eq!(ALLOCATIONS.get(), 0);
}

#[test]
fn duplicate_and_out_of_range_sparse_indices_leave_the_wheel_unchanged() {
    let mut target = [17.0; 8];
    let mut state = StateBuffer::new(1024).unwrap();
    for indices in [[2, 2], [7, 1], [1, 8]] {
        state
            .encode(identity(), |out| {
                out.length(8, 8)?;
                out.boolean(true)?;
                out.length(2, 8)?;
                for index in indices {
                    out.u32(index)?;
                    out.f64(1.0)?;
                }
                Ok(())
            })
            .unwrap();
        let view = StateView::open(state.bytes(), &[17; 32], 1024).unwrap();
        let mut reader = view.reader();
        assert_eq!(
            fields::restore_sparse_f64(&mut target, &mut reader),
            Err(CodecError::InvalidValue)
        );
        assert_eq!(target, [17.0; 8]);
        assert_eq!(reader.length(8).unwrap(), 8);
    }
}

#[test]
fn envelope_version_is_build_bound_and_default_payload_bytes_stay_fixed() {
    let mut state = StateBuffer::new(512).unwrap();
    state
        .encode(identity(), |out| {
            out.u32(128)?;
            out.length(7, 7)?;
            out.f64(-0.0)?;
            out.f64(1.5)?;
            out.u64(u64::MAX)
        })
        .unwrap();
    let version = if cfg!(feature = "replay-compact") {
        4u16
    } else {
        3u16
    };
    assert_eq!(&state.bytes()[4..6], &version.to_le_bytes());
    #[cfg(not(feature = "replay-compact"))]
    {
        let mut expected = vec![0u8; 88];
        expected[..4].copy_from_slice(b"CGRS");
        expected[4..6].copy_from_slice(&3u16.to_le_bytes());
        expected[8..40].copy_from_slice(&identity().run);
        expected[40..44].copy_from_slice(&identity().board_state.to_le_bytes());
        expected[44..48].copy_from_slice(&identity().tick.to_le_bytes());
        expected.extend_from_slice(&128u32.to_le_bytes());
        expected.extend_from_slice(&7u32.to_le_bytes());
        expected.extend_from_slice(&(-0.0f64).to_bits().to_le_bytes());
        expected.extend_from_slice(&1.5f64.to_bits().to_le_bytes());
        expected.extend_from_slice(&u64::MAX.to_le_bytes());
        expected[48..52].copy_from_slice(&32u32.to_le_bytes());
        let mut digest = blake3::Hasher::new();
        digest.update(&expected[..56]);
        digest.update(&expected[88..]);
        expected[56..88].copy_from_slice(digest.finalize().as_bytes());
        assert_eq!(state.bytes(), expected);
    }
    for rejected in [0u16, 1, 2, 7 - version, u16::MAX] {
        let mut wrong_version = state.bytes().to_vec();
        wrong_version[4..6].copy_from_slice(&rejected.to_le_bytes());
        assert!(matches!(
            StateView::open(&wrong_version, &[17; 32], 512),
            Err(CodecError::Version)
        ));
    }
}

#[cfg(feature = "replay-compact")]
mod compact {
    use super::*;

    fn payload(bytes: &[u8]) -> StateBuffer {
        let mut state = StateBuffer::new(1024).unwrap();
        state.encode(identity(), |out| out.raw(bytes)).unwrap();
        state
    }

    #[test]
    fn exact_scalar_tags_and_unsigned_boundaries_have_one_canonical_form() {
        let mut state = StateBuffer::new(512).unwrap();
        let unsigned = [
            0,
            1,
            127,
            128,
            16_383,
            16_384,
            2_097_151,
            2_097_152,
            268_435_455,
            268_435_456,
            u32::MAX,
        ];
        state
            .encode(identity(), |out| {
                for value in unsigned {
                    out.u32(value)?;
                }
                Ok(())
            })
            .unwrap();
        let expected = [
            0, 1, 127, 128, 1, 255, 127, 128, 128, 1, 255, 255, 127, 128, 128, 128, 1, 255, 255,
            255, 127, 128, 128, 128, 128, 1, 255, 255, 255, 255, 15,
        ];
        assert_eq!(&state.bytes()[88..], &expected);
        let view = StateView::open(state.bytes(), &[17; 32], 512).unwrap();
        let mut reader = view.reader();
        for value in unsigned {
            assert_eq!(reader.u32().unwrap(), value);
        }
        reader.finish().unwrap();

        let floats = [0.0, -0.0, 1.0, -1.0, 64.0, -65.0, 1.5];
        state
            .encode(identity(), |out| {
                for value in floats {
                    out.f64(value)?;
                }
                Ok(())
            })
            .unwrap();
        let mut expected = vec![0, 1, 2, 2, 2, 1, 2, 128, 1, 2, 129, 1, 3];
        expected.extend_from_slice(&1.5f64.to_bits().to_le_bytes());
        assert_eq!(&state.bytes()[88..], expected);
        let view = StateView::open(state.bytes(), &[17; 32], 512).unwrap();
        let mut reader = view.reader();
        for value in floats {
            assert_eq!(reader.f64().unwrap().to_bits(), value.to_bits());
        }
        reader.finish().unwrap();
    }

    #[test]
    fn raw_bits_and_safe_integer_edges_round_trip_without_allocation() {
        let edges = [
            0,
            1,
            u64::MAX,
            (-0.0f64).to_bits(),
            f64::MAX.to_bits(),
            f64::INFINITY.to_bits(),
            f64::NEG_INFINITY.to_bits(),
            9_007_199_254_740_991.0f64.to_bits(),
            (-9_007_199_254_740_991.0f64).to_bits(),
            9_007_199_254_740_992.0f64.to_bits(),
            (-9_007_199_254_740_992.0f64).to_bits(),
            0x7ff0_0000_0000_0001,
            0xfff0_0000_0000_0001,
            0x7ff8_0000_0000_0042,
            0xfff8_0000_0000_0042,
        ];
        let mut first = StateBuffer::new(512).unwrap();
        let mut again = StateBuffer::new(512).unwrap();
        let mut rng = 0xa472_91ed_c620_b533u64;
        ALLOCATIONS.set(0);
        COUNTING.set(true);
        for index in 0..50_000 {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let bits = edges.get(index).copied().unwrap_or(rng);
            let value = f64::from_bits(bits);
            first
                .encode(identity(), |out| {
                    out.f64(value)?;
                    out.u32(rng as u32)?;
                    out.u64(bits)
                })
                .unwrap();
            let view = StateView::open(first.bytes(), &[17; 32], 512).unwrap();
            let mut reader = view.reader();
            let decoded = reader.f64().unwrap();
            assert_eq!(decoded.to_bits(), bits);
            assert_eq!(reader.u32().unwrap(), rng as u32);
            assert_eq!(reader.u64().unwrap(), bits);
            reader.finish().unwrap();
            again
                .encode(identity(), |out| {
                    out.f64(decoded)?;
                    out.u32(rng as u32)?;
                    out.u64(bits)
                })
                .unwrap();
            assert_eq!(again.bytes(), first.bytes());
        }
        COUNTING.set(false);
        assert_eq!(ALLOCATIONS.get(), 0);
    }

    #[test]
    fn invalid_unsigned_encodings_are_rejected_without_accepting_prefixes() {
        for bytes in [
            vec![],
            vec![128],
            vec![128, 0],
            vec![129, 0],
            vec![255, 255, 255, 255, 16],
            vec![128, 128, 128, 128, 128, 1],
            vec![255; 10],
            vec![128; 11],
        ] {
            let state = payload(&bytes);
            let view = StateView::open(state.bytes(), &[17; 32], 1024).unwrap();
            assert!(view.reader().u32().is_err(), "{bytes:?}");
        }
    }

    #[test]
    fn float_alternatives_overflow_and_truncation_are_rejected() {
        let mut bad = vec![
            vec![],
            vec![4],
            vec![255],
            vec![2],
            vec![3],
            vec![2, 0],
            vec![2, 129, 0],
            vec![2, 128],
            vec![2, 255, 255, 255, 255, 255, 255, 255, 31],
            vec![2, 128, 128, 128, 128, 128, 128, 128, 32],
        ];
        for value in [0.0f64, -0.0, 1.0, -1.0, 9_007_199_254_740_991.0] {
            let mut raw = vec![3];
            raw.extend_from_slice(&value.to_bits().to_le_bytes());
            bad.push(raw);
        }
        for bytes in bad {
            let state = payload(&bytes);
            let view = StateView::open(state.bytes(), &[17; 32], 1024).unwrap();
            assert!(view.reader().f64().is_err(), "{bytes:?}");
        }
        let mut complete = vec![3];
        complete.extend_from_slice(&1.5f64.to_bits().to_le_bytes());
        for end in 0..complete.len() {
            let state = payload(&complete[..end]);
            let view = StateView::open(state.bytes(), &[17; 32], 1024).unwrap();
            assert!(view.reader().f64().is_err(), "prefix {end}");
        }
    }

    #[test]
    fn noncanonical_late_value_does_not_change_an_earlier_live_value() {
        // Two f64 values: a valid 1, then an invalid integer form for positive zero.
        let state = payload(&[2, 2, 2, 2, 0]);
        let view = StateView::open(state.bytes(), &[17; 32], 1024).unwrap();
        let mut reader = view.reader();
        let mut live = vec![17.0, -0.0];
        let address = live.as_ptr();
        let capacity = live.capacity();
        ALLOCATIONS.set(0);
        COUNTING.set(true);
        let result = fields::restore_values(&mut live, 2, &mut reader);
        COUNTING.set(false);
        assert_eq!(result, Err(CodecError::InvalidValue));
        assert_eq!(live[0].to_bits(), 17.0f64.to_bits());
        assert_eq!(live[1].to_bits(), (-0.0f64).to_bits());
        assert_eq!(live.as_ptr(), address);
        assert_eq!(live.capacity(), capacity);
        assert_eq!(reader.length(2).unwrap(), 2);
        assert_eq!(ALLOCATIONS.get(), 0);
    }
}
