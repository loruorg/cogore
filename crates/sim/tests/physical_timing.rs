use cogore_content::{Medium, Ps};
use cogore_sim::physical_timing::*;

fn physics() -> PhysicsScalars {
    // Test projection reads the same file in both feature modes. It does not
    // define a second set of physical defaults in the production core.
    let value: serde_json::Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    let e = &value["ethernet"];
    let mut indices = [0; 6];
    for (i, medium) in Medium::ALL.iter().enumerate() {
        indices[i] = value["media"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["medium"] == medium.as_str())
            .unwrap()["groupIndexPpm"]
            .as_u64()
            .unwrap() as u32;
    }
    PhysicsScalars::from_compiled(
        value["lightSpeedMps"].as_u64().unwrap() as u32,
        value["sphereRadiusM"].as_u64().unwrap() as u32,
        indices,
        EthernetLayout {
            preamble_sfd_bytes: e["preambleSfdBytes"].as_u64().unwrap() as u8,
            inter_frame_gap_bytes: e["interFrameGapBytes"].as_u64().unwrap() as u8,
            mac_header_bytes: e["macHeaderBytes"].as_u64().unwrap() as u8,
            fcs_bytes: e["fcsBytes"].as_u64().unwrap() as u8,
            minimum_frame_bytes: e["minimumFrameBytes"].as_u64().unwrap() as u8,
            default_mtu_payload_bytes: e["defaultMtuPayloadBytes"].as_u64().unwrap() as u16,
        },
    )
    .unwrap()
}
fn ps(value: u64) -> RatioPs {
    RatioPs::integer(Ps::new(value))
}

#[cfg(feature = "labs")]
#[test]
fn trusted_catalog_projection_validates_then_copies_scalars_without_profile_data() {
    let mut catalog = cogore_content::PhysicsCatalog::parse_json(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    assert_eq!(PhysicsScalars::from_catalog(&catalog).unwrap(), physics());
    catalog.media.reverse();
    assert_eq!(PhysicsScalars::from_catalog(&catalog).unwrap(), physics());
    catalog.media[0].group_index_ppm += 1;
    assert_eq!(
        PhysicsScalars::from_catalog(&catalog),
        Err(TimingError::Constants)
    );
}

#[test]
fn scalar_units_and_compiled_constants_reject_invalid_values() {
    assert!(LengthUm::new(1_000_000_000_000_000).is_ok());
    assert!(LengthUm::new(1_000_000_000_000_001).is_err());
    assert!(Ppm::new(999_999).is_err());
    assert!(Ppm::new(4_000_001).is_err());
    assert!(BitRate::new(0).is_err());
    assert!(ByteRate::new(1_000_000_000_000_001).is_err());
    let p = physics();
    let indices = std::array::from_fn(|i| p.group_index_ppm(Medium::ALL[i]));
    assert_eq!(
        PhysicsScalars::from_compiled(0, p.sphere_radius_m(), indices, p.ethernet()),
        Err(TimingError::Constants)
    );
    assert_eq!(
        PhysicsScalars::from_compiled(p.light_speed_mps(), 0, indices, p.ethernet()),
        Err(TimingError::Constants)
    );
    let mut bad = p.ethernet();
    bad.minimum_frame_bytes = 1;
    assert_eq!(
        PhysicsScalars::from_compiled(p.light_speed_mps(), p.sphere_radius_m(), indices, bad),
        Err(TimingError::Constants)
    );
}

#[test]
fn exact_propagation_uses_catalog_indices_and_full_space_lengths() {
    // Independent integer divisions of lengthUm * indexPpm by 299792458.
    let p = physics();
    for (medium, expected) in [
        (Medium::Dac, 500_347),
        (Medium::Smf, 489_739),
        (Medium::Mmf, 493_675),
        (Medium::Hcf, 334_565),
        (Medium::Air, 333_665),
        (Medium::Vacuum, 333_565),
    ] {
        assert_eq!(
            p.propagation(LengthUm::new(100_000_000).unwrap(), medium)
                .unwrap(),
            Ps::new(expected)
        );
        assert_eq!(p.propagation(LengthUm::ZERO, medium).unwrap(), Ps::new(0));
    }
    assert_eq!(
        p.propagation(LengthUm::new(384_400_000_000_000).unwrap(), Medium::Vacuum)
            .unwrap(),
        Ps::new(1_282_220_381_942)
    );
    // A chain is one action. Two separate causal wires have two ceilings.
    let one = LengthUm::new(1).unwrap();
    assert_eq!(
        p.propagation_legs(&[one, one], Medium::Vacuum).unwrap(),
        Ps::new(1)
    );
    assert_eq!(2 * p.propagation(one, Medium::Vacuum).unwrap().get(), 2);
}

#[test]
fn surface_factor_rounds_once_in_integer_micrometers() {
    for (length, factor, expected) in [
        (1, 1_500_000, 2),
        (1, 1_499_999, 1),
        (3, 1_500_000, 5),
        (0, 4_000_000, 0),
    ] {
        assert_eq!(
            surface_length(LengthUm::new(length).unwrap(), Ppm::new(factor).unwrap())
                .unwrap()
                .get(),
            expected
        );
    }
    assert!(
        surface_length(
            LengthUm::new(1_000_000_000_000_000).unwrap(),
            Ppm::new(4_000_000).unwrap()
        )
        .is_err()
    );
}

#[test]
fn raw_and_ethernet_frame_units_keep_tail_separate_from_gap() {
    let p = physics();
    let rate = BitRate::new(400_000_000_000).unwrap();
    let payload = p.ethernet_payload(1500, 1500, false).unwrap();
    let frame = p.ethernet_frame(1500, 1500).unwrap();
    let minimum = p.ethernet_frame(64, 1500).unwrap();
    assert_eq!(
        (
            payload.reservation_bytes(),
            payload.tail_bytes(),
            payload.occupancy_bytes()
        ),
        (1518, 1526, 1538)
    );
    assert_eq!(
        payload.service(rate, 64).unwrap().occupancy.ceil().unwrap(),
        Ps::new(30_760)
    );
    assert_eq!(
        frame.service(rate, 64).unwrap().occupancy.ceil().unwrap(),
        Ps::new(30_400)
    );
    assert_eq!(
        frame.service(rate, 64).unwrap().tail.ceil().unwrap(),
        Ps::new(30_160)
    );
    assert_eq!(
        minimum.service(rate, 64).unwrap().occupancy.ceil().unwrap(),
        Ps::new(1_680)
    );
    assert_eq!(
        raw_service(1500, rate).unwrap().ceil().unwrap(),
        Ps::new(30_000)
    );
    assert_eq!(
        byte_service(1500, ByteRate::new(50_000_000_000).unwrap()).unwrap(),
        raw_service(1500, rate).unwrap()
    );
    assert_eq!(p.ethernet_payload(0, 1500, true).unwrap(), minimum);
    assert!(p.ethernet_payload(0, 1500, false).is_err());
    assert!(p.ethernet_payload(1501, 1500, false).is_err());
    assert!(p.ethernet_frame(63, 1500).is_err());
    assert!(p.ethernet_frame(1519, 1500).is_err());
    assert!(p.ethernet_frame(64, 45).is_err());
    assert!(minimum.service(rate, 13).is_err());
    assert!(raw_service(0, rate).is_err());
}

#[test]
fn store_and_cut_through_use_exact_ready_times_without_double_service() {
    let p = physics();
    let rate = BitRate::new(400_000_000_000).unwrap();
    let frame = p.ethernet_frame(1500, 1500).unwrap();
    let first = frame.service(rate, 64).unwrap();
    let store = store_eligible(first.tail, Ps::new(0)).unwrap();
    let cut = cut_through_eligible(first.header, first.tail, first.tail, Ps::new(0)).unwrap();
    assert_eq!(
        store.checked_add(first.tail).unwrap().ceil().unwrap(),
        Ps::new(60_320)
    );
    assert_eq!(
        cut.checked_add(first.tail).unwrap().ceil().unwrap(),
        Ps::new(31_600)
    );
    // Faster output must wait until it can send the tail without overtaking input.
    let fast = frame
        .service(BitRate::new(800_000_000_000).unwrap(), 64)
        .unwrap();
    let eligible = cut_through_eligible(first.header, first.tail, fast.tail, Ps::new(0)).unwrap();
    assert_eq!(eligible.ceil().unwrap(), Ps::new(15_080));
    assert_eq!(eligible.checked_add(fast.tail).unwrap(), first.tail);
    let slow = frame
        .service(BitRate::new(200_000_000_000).unwrap(), 64)
        .unwrap();
    assert_eq!(
        cut_through_eligible(first.header, first.tail, slow.tail, Ps::new(0)).unwrap(),
        first.header
    );
    // Fractions stay exact across the max gate; neither term rounds early.
    let header = RatioPs::new(1, 3).unwrap();
    let input = RatioPs::new(10, 3).unwrap();
    let output = RatioPs::new(8, 3).unwrap();
    let start = cut_through_eligible(header, input, output, Ps::new(0)).unwrap();
    assert_eq!(start, RatioPs::new(2, 3).unwrap());
    assert_eq!(
        start.checked_add(output).unwrap().ceil().unwrap(),
        Ps::new(4)
    );
    assert_eq!(
        cut_through_eligible(header, input, output, Ps::new(1)).unwrap(),
        RatioPs::new(4, 3).unwrap()
    );
    assert_eq!(
        cut_through_eligible(header, ps(10), output, Ps::new(1)).unwrap(),
        RatioPs::new(22, 3).unwrap()
    );
}

#[test]
fn rational_arithmetic_and_service_overflow_are_explicit() {
    assert!(RatioPs::new(1, 0).is_err());
    assert_eq!(RatioPs::new(0, 99).unwrap(), ps(0));
    assert_eq!(RatioPs::new(2, 6).unwrap(), RatioPs::new(1, 3).unwrap());
    assert_eq!(
        RatioPs::new(1, 3)
            .unwrap()
            .checked_add(RatioPs::new(2, 3).unwrap())
            .unwrap(),
        ps(1)
    );
    assert_eq!(ps(0).checked_sub(ps(1)), Err(TimingError::Underflow));
    assert_eq!(
        RatioPs::new(u128::MAX, 1).unwrap().ceil(),
        Err(TimingError::Overflow)
    );
    assert_eq!(
        RatioPs::new(u128::MAX, 1).unwrap().checked_add(ps(1)),
        Err(TimingError::Overflow)
    );
    assert_eq!(
        RatioPs::new(u128::MAX, 1).unwrap().checked_mul(2),
        Err(TimingError::Overflow)
    );
    assert_eq!(
        RatioPs::new(u128::MAX, 2)
            .unwrap()
            .checked_cmp(RatioPs::new(1, 3).unwrap()),
        Err(TimingError::Overflow)
    );
    let huge = raw_service(1_048_576, BitRate::new(1).unwrap()).unwrap();
    assert_eq!(huge.ceil().unwrap(), Ps::new(8_388_608_000_000_000_000));
    assert_eq!(
        raw_service(u64::MAX, BitRate::new(1).unwrap())
            .unwrap()
            .ceil(),
        Err(TimingError::Overflow)
    );
    assert_eq!(
        RatioPs::new(u128::MAX, u128::MAX).unwrap().ceil().unwrap(),
        Ps::new(1)
    );
}

#[test]
fn fixed_stack_and_device_terms_remain_separate_from_service_and_queue() {
    let kernel = ps(6_250_000).checked_mul(4).unwrap();
    let bypass = ps(2_500_000).checked_mul(4).unwrap();
    assert_eq!(
        kernel.checked_sub(bypass).unwrap().ceil().unwrap(),
        Ps::new(15_000_000)
    );
    let dependent = ps(100_000)
        .checked_mul(40)
        .unwrap()
        .checked_add(ps(100_000_000).checked_mul(10).unwrap())
        .unwrap();
    assert_eq!(dependent.ceil().unwrap(), Ps::new(1_004_000_000));
    let terms = TimingTerms {
        stack_ps: kernel.ceil().unwrap(),
        device_ps: dependent.ceil().unwrap(),
        ..TimingTerms::ZERO
    };
    assert_eq!(terms.queue_ps, Ps::new(0));
    assert_eq!(terms.serialization_ps, Ps::new(0));
    assert_eq!(terms.total().unwrap(), Ps::new(1_029_000_000));
    assert_eq!(source_eligible(ps(10), Ps::new(3)).unwrap(), ps(13));
    assert_eq!(
        TimingTerms {
            device_ps: Ps::new(u64::MAX),
            stack_ps: Ps::new(1),
            ..TimingTerms::ZERO
        }
        .total(),
        Err(TimingError::Overflow)
    );
}
