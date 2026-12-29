use super::super::Measure;
use super::*;

fn date(year: i32, month: u8, day: u8) -> Date {
    Date::from_calendar_date(year, month.try_into().unwrap(), day).unwrap()
}
fn monday() -> OffsetDateTime {
    date(2026, 10, 12).with_hms(9, 0, 0).unwrap().assume_utc()
}
fn member(revision: i64, peer: u128, bucket: Date) -> Member {
    let value = |n: f64| {
        Some(Measure {
            value: n,
            run: Uuid::from_u128(n as u128),
        })
    };
    Member {
        slot: 0,
        source_slot: 0,
        bucket,
        generation: 4,
        reference: batch::Reference {
            candidate: Candidate {
                revision,
                source: Uuid::from_u128(revision as u128),
                peer: Uuid::from_u128(peer),
                level: "signal-01".into(),
                metrics: 1,
            },
            visibility_epoch: 2,
            incarnation: 7,
            sim: "1.1.0".into(),
            content: "test-a".into(),
            seed: "1".into(),
            accepted: bucket.midnight().assume_utc(),
            source: Metrics([Some(40.0), None, None]),
            previous: Best([value(100.0), None, None]),
            target: Best([value(80.0), None, None]),
        },
    }
}
fn hint_for() -> Hint {
    let week = Window::at(monday()).unwrap().week();
    Hint {
        owner: Uuid::from_u128(90),
        week,
        days: week
            .dates()
            .into_iter()
            .map(|date| Daily {
                date,
                generation: Some(4),
                state: Some("sealed".into()),
                members: vec![],
            })
            .collect(),
    }
}
fn ready(value: Resolved) -> Selection {
    match value {
        Resolved::Ready(value) => value,
        Resolved::Pending => panic!("expected resolved selection"),
    }
}

#[test]
fn utc_slot_has_exact_open_and_closed_edges() {
    let start = monday();
    for instant in [
        start - Duration::days(1),
        start - Duration::nanoseconds(1),
        start + Duration::hours(1),
        start + Duration::days(1),
    ] {
        assert!(Window::at(instant).is_none());
    }
    let slot = Window::at(start).unwrap();
    assert_eq!(slot.week().date(), date(2026, 10, 5));
    assert_eq!(
        Window::at(start + Duration::hours(1) - Duration::nanoseconds(1)),
        Some(slot)
    );
    assert_eq!(
        Window::at(start.to_offset(UtcOffset::from_hms(-11, 0, 0).unwrap())),
        Some(slot)
    );
    assert_eq!(
        Window::at(start.to_offset(UtcOffset::from_hms(14, 0, 0).unwrap())),
        Some(slot)
    );
    assert!(Week::checked(date(2026, 10, 6)).is_err());
}
#[test]
fn year_boundary_and_continuation_never_move_the_closed_week() {
    let start = date(2027, 1, 4).with_hms(9, 0, 0).unwrap().assume_utc();
    let window = Window::at(start).unwrap();
    assert_eq!(window.week().date(), date(2026, 12, 28));
    assert_eq!(window.week().dates()[6], date(2027, 1, 3));
    assert_eq!(window.next(start), Some(start + Duration::seconds(5)));
    assert!(window.next(window.end() - Duration::seconds(5)).is_none());
    assert!(window.next(start + Duration::weeks(1)).is_none());
    assert!(window.next(start - Duration::seconds(1)).is_none());
}
#[test]
fn seven_dates_twenty_one_references_select_whole_first_three() {
    let mut hint = hint_for();
    for (day_index, day) in hint.days.iter_mut().enumerate() {
        for slot in 0..3 {
            let revision = 21 - (day_index as i64 * 3 + slot);
            let mut item = member(revision, revision as u128, day.date);
            item.slot = slot as i16;
            item.source_slot = slot as i16;
            day.members.push(item);
        }
    }
    let selection = ready(select(&hint, 4, &[Decision::Visible; 21]).unwrap());
    assert_eq!(
        selection
            .members
            .iter()
            .map(|m| m.reference.candidate.revision)
            .collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert_eq!(
        selection.members.iter().map(|m| m.slot).collect::<Vec<_>>(),
        [0, 1, 2]
    );
    assert_eq!(hint.accounts().len(), 22);
    let bucket = hint.days[0].date;
    hint.days[0].members.push(member(22, 22, bucket));
    assert!(select(&hint, 4, &[Decision::Visible; 22]).is_err());
}
#[test]
fn duplicate_peer_level_keeps_earliest_complete_reference_without_mask_merge() {
    let mut hint = hint_for();
    let earlier = member(4, 7, hint.days[0].date);
    let mut later = member(8, 7, hint.days[1].date);
    later.reference.visibility_epoch = 9;
    later.reference.source = Metrics([None, Some(2.0), None]);
    later.reference.previous = Best([
        None,
        Some(Measure {
            value: 8.0,
            run: Uuid::from_u128(8),
        }),
        None,
    ]);
    later.reference.target = Best([
        None,
        Some(Measure {
            value: 5.0,
            run: Uuid::from_u128(5),
        }),
        None,
    ]);
    later.reference.candidate.metrics = 2;
    hint.days[0].members.push(earlier.clone());
    hint.days[1].members.push(later);
    let selected = ready(select(&hint, 4, &[Decision::Visible; 2]).unwrap());
    assert_eq!(selected.members.len(), 1);
    assert!(same_reference(
        &selected.members[0].reference,
        &earlier.reference
    ));
}
#[test]
fn exact_source_tie_with_different_evidence_is_invalid() {
    let mut hint = hint_for();
    let first = member(4, 7, hint.days[0].date);
    let mut second = first.clone();
    second.bucket = hint.days[1].date;
    second.reference.visibility_epoch += 1;
    hint.days[0].members.push(first);
    hint.days[1].members.push(second);
    assert!(select(&hint, 4, &[Decision::Visible; 2]).is_err());
}
#[test]
fn pending_keeps_hidden_members_and_open_days_unsealed() {
    let mut hint = hint_for();
    let bucket = hint.days[0].date;
    hint.days[0].members.push(member(4, 7, bucket));
    let bucket = hint.days[1].date;
    hint.days[1].members.push(member(8, 9, bucket));
    assert!(matches!(
        select(&hint, 4, &[Decision::Hidden, Decision::Pending]).unwrap(),
        Resolved::Pending
    ));
    hint.days[3].state = Some("open".into());
    assert!(matches!(
        select(&hint, 4, &[Decision::Visible; 2]).unwrap(),
        Resolved::Pending
    ));
    hint.days[3].generation = Some(3);
    let saved = ready(select(&hint, 4, &[Decision::Visible; 2]).unwrap());
    assert!(matches!(
        retain(&saved, &[Decision::Hidden, Decision::Pending]).unwrap(),
        Resolved::Pending
    ));
    assert_eq!(saved.members.len(), 2);
}
#[test]
fn saved_removal_does_not_compact_slots_or_refill() {
    let mut hint = hint_for();
    for slot in 0..3 {
        let mut value = member(slot + 1, slot as u128 + 1, hint.days[0].date);
        value.slot = slot as i16;
        value.source_slot = slot as i16;
        hint.days[0].members.push(value);
    }
    let saved = ready(select(&hint, 4, &[Decision::Visible; 3]).unwrap());
    let kept = ready(
        retain(
            &saved,
            &[Decision::Hidden, Decision::Visible, Decision::Hidden],
        )
        .unwrap(),
    );
    assert_eq!(kept.members.len(), 1);
    assert_eq!(kept.members[0].slot, 1);
    assert!(
        ready(retain(&kept, &[Decision::Hidden]).unwrap())
            .members
            .is_empty()
    );
    assert!(retain(&kept, &[]).is_err());
}
#[test]
fn hidden_old_generation_and_skipped_batches_cannot_enter_selection() {
    let mut hint = hint_for();
    for day in &mut hint.days[..3] {
        day.members
            .push(member(4, day.date.day() as u128, day.date));
    }
    hint.days[1].state = Some("skipped".into());
    hint.days[2].generation = Some(3);
    let selected = ready(
        select(
            &hint,
            4,
            &[Decision::Hidden, Decision::Visible, Decision::Visible],
        )
        .unwrap(),
    );
    assert!(selected.members.is_empty());
}
#[test]
fn full_hint_comparison_detects_identity_evidence_and_key_changes() {
    let mut hint = hint_for();
    let bucket = hint.days[0].date;
    hint.days[0].members.push(member(4, 7, bucket));
    let mut other = hint.clone();
    assert!(same_hint(&hint, &other));
    other.days[0].members[0].reference.target.0[0]
        .as_mut()
        .unwrap()
        .run = Uuid::nil();
    assert!(!same_hint(&hint, &other));
    let mut other = hint.clone();
    other.days[0].members[0].reference.seed = "2".into();
    assert!(!same_hint(&hint, &other));
    let mut other = hint.clone();
    other.days[2].generation = None;
    assert!(!same_hint(&hint, &other));
    let mut other = hint.clone();
    other.days[0].members[0].source_slot = 2;
    assert!(!same_hint(&hint, &other));
}
#[test]
fn bad_bounds_and_non_crossing_evidence_reject_before_seal() {
    let original = member(4, 7, hint_for().week.date());
    let week = hint_for().week;
    let mut value = original.clone();
    value.reference.seed = "01".into();
    assert!(validate_member(&value, week).is_err());
    let mut value = original.clone();
    value.reference.source.0[0] = Some(f64::NAN);
    assert!(validate_member(&value, week).is_err());
    let mut value = original.clone();
    value.reference.source.0[0] = Some(80.0);
    assert!(validate_member(&value, week).is_err());
    let mut value = original.clone();
    value.bucket += Duration::days(7);
    assert!(validate_member(&value, week).is_err());
    let mut value = original.clone();
    value.slot = 3;
    assert!(validate_member(&value, week).is_err());
    let mut value = original;
    value.reference.previous.0[0] = None;
    assert!(validate_member(&value, week).is_err());
}
