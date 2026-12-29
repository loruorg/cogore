//! Compact build-time data. External catalogs still use the shared JSON schema.
use std::collections::BTreeMap;

use cogore_content::{
    Capacity, FailureModel, Latency, LatencyRange, Memory, NetworkDefaults, PartCatalog, PartSpec,
    PortSpec, PropertySpec, ProtocolSpec, ProtocolTable, Region,
};

#[path = "catalog_codes.rs"]
mod codes;

struct Reader<'a> {
    bytes: &'a [u8],
    strings: Vec<&'a str>,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> &'a [u8] {
        let (head, tail) = self.bytes.split_at(count);
        self.bytes = tail;
        head
    }
    fn byte(&mut self) -> u8 {
        self.take(1)[0]
    }
    fn flag(&mut self) -> bool {
        match self.byte() {
            0 => false,
            1 => true,
            _ => panic!("invalid built-in flag"),
        }
    }
    fn count(&mut self) -> usize {
        usize::from(u16::from_le_bytes(self.take(2).try_into().unwrap()))
    }
    fn number(&mut self) -> f64 {
        f64::from_le_bytes(self.take(8).try_into().unwrap())
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn text(&mut self) -> String {
        let index = self.count();
        self.strings[index].into()
    }
    fn list(&mut self) -> Vec<String> {
        (0..self.count()).map(|_| self.text()).collect()
    }
    fn tag<T: Copy>(&mut self, values: &[T]) -> T {
        values[usize::from(self.byte())]
    }
    fn property(&mut self) -> PropertySpec {
        let kind = self.byte();
        let editable = self.flag();
        match kind {
            0 => {
                let default = self.number();
                let min = self.number();
                let max = self.number();
                let integer = self.flag();
                let unit = self.count();
                PropertySpec::Number {
                    default,
                    min,
                    max,
                    integer,
                    editable,
                    unit: (unit != usize::from(u16::MAX)).then(|| self.strings[unit].into()),
                }
            }
            1 => PropertySpec::Boolean {
                default: self.flag(),
                editable,
            },
            2 => PropertySpec::String {
                default: self.text(),
                values: self.list(),
                editable,
            },
            3 => PropertySpec::List {
                default: self.list(),
                editable,
            },
            _ => panic!("invalid built-in property"),
        }
    }
}

pub(super) fn decode(bytes: &[u8]) -> (PartCatalog, ProtocolTable, NetworkDefaults) {
    let mut reader = Reader {
        bytes,
        strings: Vec::new(),
    };
    assert_eq!(reader.take(4), b"CGC2", "built-in catalog version");
    for _ in 0..reader.count() {
        let length = reader.count();
        let value = std::str::from_utf8(reader.take(length)).expect("built-in catalog text");
        reader.strings.push(value);
    }
    let properties: Vec<_> = (0..reader.count()).map(|_| reader.property()).collect();
    let version = reader.text();
    let mut parts = BTreeMap::new();
    for _ in 0..reader.count() {
        let key = reader.text();
        let id = reader.text();
        let family = reader.text();
        let behaviour = reader.tag(codes::BEHAVIOURS);
        let tier = reader.byte();
        let glyph = reader.text();
        let mut ports = Vec::new();
        for _ in 0..reader.count() {
            ports.push(PortSpec {
                id: reader.text(),
                dir: reader.tag(codes::DIRECTIONS),
                protocols: (0..reader.count())
                    .map(|_| reader.tag(codes::PROTOCOLS))
                    .collect(),
                max_links: reader.u32(),
                default_side: reader.tag(codes::SIDES),
            });
        }
        let props = (0..reader.count())
            .map(|_| (reader.text(), properties[reader.count()].clone()))
            .collect();
        let capacity = Capacity {
            vcpu: reader.number(),
            ram_gb: reader.number(),
            disk_gb: reader.number(),
            nic_mbps: reader.number(),
            disk_iops: reader.number(),
            disk_mb_s: reader.number(),
            ops_per_second: reader.number(),
        };
        let latency = Latency {
            median: reader.number(),
            p99: reader.number(),
        };
        let memory = Memory {
            base_mb: reader.number(),
            per_request_kb: reader.number(),
            per_connection_kb: reader.number(),
        };
        let failure = FailureModel {
            mtbf_hours: reader.number(),
            recovery_s: reader.number(),
        };
        let price_item = reader.text();
        let unlock_world = reader.text();
        parts.insert(
            key,
            PartSpec {
                id,
                family,
                behaviour,
                tier,
                glyph,
                ports,
                props,
                capacity,
                latency,
                memory,
                price_item,
                failure,
                unlock_world,
            },
        );
    }
    let catalog = PartCatalog { version, parts };
    let protocols = ProtocolTable {
        version: reader.text(),
        protocols: (0..reader.count())
            .map(|_| ProtocolSpec {
                id: reader.tag(codes::PROTOCOLS),
                transport: reader.tag(codes::TRANSPORTS),
                handshake_rtt: reader.number(),
                resumed_rtt: reader.number(),
                header_bytes: reader.u32(),
                payload_factor: reader.number(),
                cpu_factor: reader.number(),
                multiplexed: reader.flag(),
                connections_per_origin: reader.flag().then(|| reader.u32()),
                head_of_line: reader.flag(),
                push: reader.tag(codes::PUSH),
                ack_round_trips: reader.byte(),
                ram_per_connection_kb: reader.number(),
            })
            .collect(),
    };
    let network = NetworkDefaults {
        version: reader.text(),
        same_host_ms: reader.number(),
        same_az_ms: reader.number(),
        cross_az_ms: reader.number(),
        same_continent_ms: LatencyRange {
            min: reader.number(),
            max: reader.number(),
        },
        cross_continent_ms: LatencyRange {
            min: reader.number(),
            max: reader.number(),
        },
        client_rtt_ms: (0..reader.count())
            .map(|_| {
                (
                    reader.text(),
                    LatencyRange {
                        min: reader.number(),
                        max: reader.number(),
                    },
                )
            })
            .collect(),
        default_nic_mbps: reader.number(),
        max_segment_bytes: reader.u32(),
        regions: (0..reader.count())
            .map(|_| Region {
                id: cogore_content::RegionId::from_wire(&reader.text())
                    .expect("validated built-in region"),
                continent: reader.text(),
                latitude: reader.number(),
                longitude: reader.number(),
            })
            .collect(),
    };
    assert!(reader.bytes.is_empty(), "unused built-in catalog bytes");
    (catalog, protocols, network)
}

#[cfg(test)]
#[path = "../../build/catalog.rs"]
mod encoder;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_field_matches_the_typed_source() {
        let expected: PartCatalog =
            serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/catalog.json"))).unwrap();
        let actual = decode(include_bytes!(concat!(env!("OUT_DIR"), "/catalog.bin")));
        let protocols: ProtocolTable = serde_json::from_str(include_str!(
            "../../../../packages/content/catalog/protocols.json"
        ))
        .unwrap();
        let network: NetworkDefaults = serde_json::from_str(include_str!(
            "../../../../packages/content/catalog/network.json"
        ))
        .unwrap();
        assert_eq!(
            serde_json::to_value(actual).unwrap(),
            serde_json::to_value((expected, protocols, network)).unwrap()
        );
    }

    #[test]
    fn packing_keeps_empty_options_unicode_lists_and_float_bits() {
        let (mut catalog, protocols, network) =
            decode(include_bytes!(concat!(env!("OUT_DIR"), "/catalog.bin")));
        let part = catalog.parts.values_mut().next().unwrap();
        part.glyph = "π→雪".into();
        part.props.clear();
        for (name, unit) in [("none", None), ("empty", Some(String::new()))] {
            part.props.insert(
                name.into(),
                PropertySpec::Number {
                    default: -0.0,
                    min: -f64::MAX,
                    max: f64::MAX,
                    integer: false,
                    editable: true,
                    unit,
                },
            );
        }
        part.props.insert(
            "list".into(),
            PropertySpec::List {
                default: vec!["雪".into(), String::new(), "雪".into()],
                editable: false,
            },
        );
        part.props.insert(
            "text".into(),
            PropertySpec::String {
                default: "雪".into(),
                values: vec![],
                editable: true,
            },
        );
        let bytes = encoder::encode(&catalog, &protocols, &network);
        assert_eq!(bytes, encoder::encode(&catalog, &protocols, &network));
        let actual = decode(&bytes);
        let PropertySpec::Number { default, .. } =
            &actual.0.parts.values().next().unwrap().props["none"]
        else {
            panic!("number");
        };
        assert_eq!(default.to_bits(), (-0.0_f64).to_bits());
        assert_eq!(
            serde_json::to_value(actual).unwrap(),
            serde_json::to_value((catalog, protocols, network)).unwrap()
        );
    }
}
