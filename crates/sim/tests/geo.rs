use cogore_content::{Medium, Ps};
use cogore_sim::{geo::*, physical_timing::*};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

struct CountAlloc;
thread_local! { static COUNT:Cell<Option<usize>>=const { Cell::new(None) }; }
unsafe impl GlobalAlloc for CountAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = COUNT.try_with(|count| {
            if let Some(n) = count.get() {
                count.set(Some(n + 1));
            }
        });
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe {
            System.dealloc(ptr, layout);
        }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = COUNT.try_with(|count| {
            if let Some(n) = count.get() {
                count.set(Some(n + 1));
            }
        });
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}
#[global_allocator]
static ALLOCATOR: CountAlloc = CountAlloc;

fn physics() -> PhysicsScalars {
    let value: serde_json::Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    let e = &value["ethernet"];
    let indices = std::array::from_fn(|i| {
        value["media"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["medium"] == Medium::ALL[i].as_str())
            .unwrap()["groupIndexPpm"]
            .as_u64()
            .unwrap() as u32
    });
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
fn pos(lat: i32, lon: i32, alt: u64) -> Position {
    Position::new(lat, lon, alt).unwrap()
}
fn length(um: u64) -> LengthUm {
    LengthUm::new(um).unwrap()
}

#[test]
fn board_coordinates_use_c11_before_microdegrees_and_preserve_poles() {
    for (raw, expected) in [
        (0.0000005, 1),
        (-0.0000005, 0),
        (-0.0000015, -1),
        (0.0000015, 2),
    ] {
        let p = Position::from_board_coordinates(raw, raw, 0).unwrap();
        assert_eq!(p.latitude_microdegrees(), expected);
        assert_eq!(p.longitude_microdegrees(), expected);
    }
    assert_eq!(pos(0, 180_000_000, 0), pos(0, -180_000_000, 0));
    assert_eq!(
        Position::from_board_coordinates(90.0, 180.0, 0).unwrap(),
        pos(90_000_000, -180_000_000, 0)
    );
    for (lat, lon) in [
        (f64::NAN, 0.0),
        (0.0, f64::INFINITY),
        (90.1, 0.0),
        (0.0, -180.1),
    ] {
        assert!(Position::from_board_coordinates(lat, lon, 0).is_err());
    }
    assert!(Position::new(90_000_001, 0, 0).is_err());
    assert!(Position::new(0, 0, 1_000_000_000_001).is_err());
}

#[test]
fn haversine_matches_independent_decimal_geometry_fixtures() {
    let p = physics();
    // Independent 80-digit Decimal formulas: Machin pi, Taylor sin/atan,
    // Decimal sqrt, then floor(meters*1e6+0.5). No simulator output oracle.
    for (a, b, expected) in [
        (pos(0, 0, 0), pos(0, 90_000_000, 0), 10_007_543_398_010),
        (pos(0, 0, 0), pos(0, 180_000_000, 0), 20_015_086_796_021),
        (pos(0, 0, 0), pos(0, 179_999_999, 0), 20_015_086_684_826),
        (
            pos(51_507_400, -127_800, 0),
            pos(40_712_800, -74_006_000, 0),
            5_570_222_179_738,
        ),
    ] {
        assert_eq!(great_circle(p, a, b).unwrap().get(), expected);
        assert_eq!(great_circle(p, b, a).unwrap().get(), expected);
    }
    assert_eq!(
        great_circle(p, pos(90_000_000, 0, 0), pos(90_000_000, 123_456_789, 0))
            .unwrap()
            .get(),
        0
    );
    assert_eq!(
        great_circle(p, pos(0, 180_000_000, 0), pos(0, -180_000_000, 0))
            .unwrap()
            .get(),
        0
    );
}

#[test]
fn slant_keeps_elevation_assumptions_and_accepts_geostationary_height() {
    let p = physics();
    let ground = pos(0, 0, 0);
    for (elevation, expected) in [
        (90_000_000, 550_000_000_000),
        (25_000_000, 1_123_277_001_578),
        (1, 2_703_812_012_456),
    ] {
        assert_eq!(
            slant(p, ground, 550_000_000, elevation).unwrap().get(),
            expected
        );
    }
    assert_eq!(
        slant(p, ground, 35_786_000_000, 90_000_000).unwrap().get(),
        35_786_000_000_000
    );
    assert_eq!(
        slant(p, ground, 1_000_000_000_000, 90_000_000)
            .unwrap()
            .get(),
        1_000_000_000_000_000
    );
    assert!(slant(p, pos(0, 0, 1), 550_000_000, 25_000_000).is_err());
    for e in [0, 90_000_001] {
        assert!(slant(p, ground, 550_000_000, e).is_err());
    }
    assert!(slant(p, ground, 0, 90_000_000).is_err());
}

#[test]
fn cartesian_chords_require_earth_clearance_without_an_epsilon() {
    let p = physics();
    assert_eq!(
        chord(p, pos(0, 0, 0), pos(0, 0, 550_000_000))
            .unwrap()
            .get(),
        550_000_000_000
    );
    assert_eq!(
        chord(
            p,
            pos(90_000_000, 45_000_000, 0),
            pos(90_000_000, -90_000_000, 35_786_000_000)
        )
        .unwrap()
        .get(),
        35_786_000_000_000
    );
    assert_eq!(
        chord(p, pos(0, 0, 200_000), pos(0, 250_000, 200_000))
            .unwrap()
            .get(),
        27_799_582_273
    );
    assert_eq!(
        chord(p, pos(0, 0, 0), pos(0, 1, 0)),
        Err(TimingError::Obstructed)
    );
    assert_eq!(
        chord(p, pos(0, 0, 200_000), pos(0, 2_000_000, 200_000)),
        Err(TimingError::Obstructed)
    );
    assert_eq!(
        chord(
            p,
            pos(0, 0, 35_786_000_000),
            pos(0, 180_000_000, 35_786_000_000)
        ),
        Err(TimingError::Obstructed)
    );
}

#[test]
fn equal_chord_short_and_long_routes_keep_leg_rounding_and_forward_ownership() {
    let p = physics();
    let short = satellite_chain(
        p,
        length(500_000_000_000),
        550_000_000,
        5,
        Ppm::new(1_000_000).unwrap(),
        Ps::new(0),
    )
    .unwrap();
    assert_eq!(short.legs().len(), 7);
    assert_eq!(short.legs()[0].get(), 550_000_000_000);
    assert!(
        short.legs()[1..6]
            .iter()
            .all(|leg| leg.get() == 108_631_752_531)
    );
    assert_eq!(
        short.timing(p).unwrap().propagation_ps,
        Ps::new(5_480_987_660)
    );
    let fiber = p
        .propagation(
            surface_length(length(500_000_000_000), Ppm::new(1_200_000).unwrap()).unwrap(),
            Medium::Smf,
        )
        .unwrap();
    assert_eq!(fiber, Ps::new(2_938_432_828));
    assert!(short.timing(p).unwrap().total().unwrap() > fiber);
    let long = satellite_chain(
        p,
        length(5_570_000_000_000),
        550_000_000,
        5,
        Ppm::new(1_100_000).unwrap(),
        Ps::new(50_000_000),
    )
    .unwrap();
    assert!(
        long.legs()[1..6]
            .iter()
            .all(|leg| leg.get() == 1_329_136_151_481)
    );
    let terms = long.timing(p).unwrap();
    assert_eq!(terms.propagation_ps, Ps::new(25_836_809_936));
    assert_eq!(terms.switching_ps, Ps::new(300_000_000));
    assert_eq!(terms.total().unwrap(), Ps::new(26_136_809_936));
    assert_eq!(terms.queue_ps, Ps::new(0));
    assert_eq!(terms.serialization_ps, Ps::new(0));
    // Causal wires round separately. One homogeneous chain action rounds once.
    let separate: u64 = short
        .legs()
        .iter()
        .map(|leg| p.propagation(*leg, Medium::Vacuum).unwrap().get())
        .sum();
    assert_eq!(separate, 5_480_987_663);
    let separate: u64 = long
        .legs()
        .iter()
        .map(|leg| p.propagation(*leg, Medium::Vacuum).unwrap().get())
        .sum();
    assert_eq!(separate, 25_836_809_938);
}

#[test]
fn antipodal_bin_is_discrete_and_chain_bounds_remain_checked() {
    let p = physics();
    let max = great_circle(p, pos(0, 0, 0), pos(0, 180_000_000, 0)).unwrap();
    let factor = Ppm::new(1_000_000).unwrap();
    assert!(satellite_chain(p, max, 550_000_000, 64, factor, Ps::new(0)).is_ok());
    assert_eq!(
        satellite_chain(
            p,
            length(max.get() + 1),
            550_000_000,
            64,
            factor,
            Ps::new(0)
        ),
        Err(TimingError::Range("central angle"))
    );
    let near = great_circle(p, pos(0, 0, 0), pos(0, 179_999_999, 0)).unwrap();
    let a = satellite_chain(p, near, 550_000_000, 64, factor, Ps::new(0)).unwrap();
    let b = satellite_chain(p, length(near.get()), 550_000_000, 64, factor, Ps::new(0)).unwrap();
    assert_eq!(a, b);
    assert!(
        a.legs()[1]
            < satellite_chain(p, max, 550_000_000, 64, factor, Ps::new(0))
                .unwrap()
                .legs()[1]
    );
    for links in [0, 65] {
        assert!(satellite_chain(p, length(1), 550_000_000, links, factor, Ps::new(0)).is_err());
    }
    assert_eq!(
        satellite_chain(p, max, 550_000_000, 1, factor, Ps::new(0)),
        Err(TimingError::Obstructed)
    );
    assert!(satellite_chain(p, length(1), 550_000_000, 1, factor, Ps::new(u64::MAX)).is_err());
}

#[test]
fn towers_keep_each_leg_and_only_intermediate_forwarding_costs() {
    let p = physics();
    let towers = [
        TowerPoint {
            id: "a",
            position: pos(0, 0, 200_000),
        },
        TowerPoint {
            id: "b",
            position: pos(0, 250_000, 200_000),
        },
        TowerPoint {
            id: "c",
            position: pos(0, 500_000, 200_000),
        },
    ];
    let chain = tower_chain(p, &towers, Ps::new(3_000)).unwrap();
    assert_eq!(
        chain.legs(),
        &[length(27_799_582_273), length(27_799_582_273)]
    );
    assert_eq!(chain.medium(), Medium::Air);
    assert_eq!(chain.forwarding_ps(), Ps::new(3_000));
    assert_eq!(
        chain.timing(p).unwrap().total().unwrap(),
        Ps::new(185_517_488)
    );
    assert_eq!(
        tower_chain(p, &towers[..2], Ps::new(3_000))
            .unwrap()
            .forwarding_ps(),
        Ps::new(0)
    );
    assert!(tower_chain(p, &towers[..1], Ps::new(3_000)).is_err());
    assert_eq!(
        tower_chain(p, &[towers[0], towers[0]], Ps::new(0)),
        Err(TimingError::TowerId)
    );
    assert_eq!(
        tower_chain(
            p,
            &[
                towers[0],
                TowerPoint {
                    id: "bad id",
                    ..towers[1]
                }
            ],
            Ps::new(0)
        ),
        Err(TimingError::TowerId)
    );
}

#[test]
fn tower_storage_has_a_fixed_limit_and_keeps_all_127_legs() {
    let p = physics();
    let names: Vec<_> = (0..129).map(|index| format!("tower-{index}")).collect();
    let towers: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(index, id)| TowerPoint {
            id,
            position: pos(0, index as i32 * 1_000, 200_000),
        })
        .collect();
    let chain = tower_chain(p, &towers[..128], Ps::new(1)).unwrap();
    assert_eq!(chain.legs().len(), 127);
    assert_eq!(chain.forwarding_ps(), Ps::new(126));
    for (leg, pair) in chain.legs().iter().zip(towers[..128].windows(2)) {
        assert_eq!(*leg, chord(p, pair[0].position, pair[1].position).unwrap());
    }
    assert_eq!(
        tower_chain(p, &towers, Ps::new(1)),
        Err(TimingError::Range("tower count"))
    );
    COUNT.with(|count| count.set(Some(0)));
    let repeated = tower_chain(p, &towers[..128], Ps::new(1)).unwrap();
    let count = COUNT.with(|count| count.replace(None)).unwrap();
    assert_eq!(repeated, chain);
    assert_eq!(count, 0);
}

#[test]
fn shell_reference_and_continuous_crossover_are_not_finite_chord_results() {
    let p = physics();
    // This analytic test model has two 550 km overhead legs and one shell arc.
    // It has no forwarding, queue, or service cost. It is not a Path geometry.
    let shell = |distance_m: u64| {
        let r = u128::from(p.sphere_radius_m());
        let arc = (u128::from(distance_m) * 1_000_000 * (r + 550_000) + r / 2) / r;
        p.propagation_legs(
            &[
                length(550_000_000_000),
                length(arc as u64),
                length(550_000_000_000),
            ],
            Medium::Vacuum,
        )
        .unwrap()
    };
    assert_eq!(shell(5_570_000), Ps::new(23_852_670_537));
    for (factor, below) in [
        (1_000_000, 2_880_551),
        (1_200_000, 1_628_396),
        (1_320_000, 1_291_541),
    ] {
        let fiber = |d: u64| {
            p.propagation(
                surface_length(length(d * 1_000_000), Ppm::new(factor).unwrap()).unwrap(),
                Medium::Smf,
            )
            .unwrap()
        };
        assert!(fiber(below) < shell(below));
        assert!(fiber(below + 1) > shell(below + 1));
    }
    let finite = satellite_chain(
        p,
        length(5_570_000_000_000),
        550_000_000,
        5,
        Ppm::new(1_000_000).unwrap(),
        Ps::new(0),
    )
    .unwrap()
    .timing(p)
    .unwrap()
    .total()
    .unwrap();
    assert_eq!(finite, Ps::new(23_826_968_136));
    assert_ne!(finite, shell(5_570_000));
}

#[test]
fn pure_geometry_and_service_calls_allocate_no_memory() {
    let p = physics();
    let a = pos(0, 0, 200_000);
    let b = pos(0, 250_000, 200_000);
    let towers = [
        TowerPoint {
            id: "a",
            position: a,
        },
        TowerPoint {
            id: "b",
            position: b,
        },
    ];
    let rate = BitRate::new(400_000_000_000).unwrap();
    let factor = Ppm::new(1_100_000).unwrap();
    COUNT.with(|count| count.set(Some(0)));
    let mut checksum = 0;
    for _ in 0..100 {
        checksum ^= great_circle(p, a, b).unwrap().get();
        checksum ^= chord(p, a, b).unwrap().get();
        checksum ^= slant(p, pos(0, 0, 0), 550_000_000, 25_000_000)
            .unwrap()
            .get();
        checksum ^= tower_chain(p, &towers, Ps::new(1))
            .unwrap()
            .timing(p)
            .unwrap()
            .total()
            .unwrap()
            .get();
        checksum ^= satellite_chain(
            p,
            length(5_570_000_000_000),
            550_000_000,
            5,
            factor,
            Ps::new(50_000_000),
        )
        .unwrap()
        .timing(p)
        .unwrap()
        .total()
        .unwrap()
        .get();
        checksum ^= p
            .ethernet_payload(1500, 1500, false)
            .unwrap()
            .service(rate, 64)
            .unwrap()
            .tail
            .ceil()
            .unwrap()
            .get();
    }
    std::hint::black_box(checksum);
    let count = COUNT.with(|count| count.replace(None)).unwrap();
    assert_eq!(count, 0);
}
