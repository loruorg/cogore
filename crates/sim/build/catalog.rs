use std::collections::BTreeMap;

use cogore_content::{NetworkDefaults, PartCatalog, PropertySpec, ProtocolTable};

#[path = "../src/resources/catalog_codes.rs"]
#[allow(clippy::duplicate_mod)] // The unit test compiles both ends of this private format.
mod codes;

#[derive(Default)]
struct Writer {
    bytes: Vec<u8>,
    strings: Vec<String>,
    string_ids: BTreeMap<String, u16>,
}

impl Writer {
    fn byte(&mut self, value: u8) {
        self.bytes.push(value);
    }
    fn count(&mut self, value: usize) {
        self.bytes
            .extend(u16::try_from(value).expect("catalog count").to_le_bytes());
    }
    fn number(&mut self, value: f64) {
        assert!(value.is_finite(), "catalog number must be finite");
        self.bytes.extend(value.to_le_bytes());
    }
    fn text(&mut self, value: &str) {
        let id = *self.string_ids.entry(value.into()).or_insert_with(|| {
            let id = u16::try_from(self.strings.len()).expect("catalog string count");
            assert_ne!(id, u16::MAX, "reserved optional string tag");
            self.strings.push(value.into());
            id
        });
        self.bytes.extend(id.to_le_bytes());
    }
    fn list(&mut self, values: &[String]) {
        self.count(values.len());
        for value in values {
            self.text(value);
        }
    }
    fn tag<T: PartialEq>(&mut self, values: &[T], value: &T) {
        self.byte(
            u8::try_from(
                values
                    .iter()
                    .position(|item| item == value)
                    .expect("catalog enum"),
            )
            .unwrap(),
        );
    }
    fn property(&mut self, property: &PropertySpec) {
        match property {
            PropertySpec::Number {
                default,
                min,
                max,
                integer,
                editable,
                unit,
            } => {
                self.byte(0);
                self.byte(u8::from(*editable));
                self.number(*default);
                self.number(*min);
                self.number(*max);
                self.byte(u8::from(*integer));
                if let Some(unit) = unit {
                    self.text(unit);
                } else {
                    self.bytes.extend(u16::MAX.to_le_bytes());
                }
            }
            PropertySpec::Boolean { default, editable } => {
                self.byte(1);
                self.byte(u8::from(*editable));
                self.byte(u8::from(*default));
            }
            PropertySpec::String {
                default,
                values,
                editable,
            } => {
                self.byte(2);
                self.byte(u8::from(*editable));
                self.text(default);
                self.list(values);
            }
            PropertySpec::List { default, editable } => {
                self.byte(3);
                self.byte(u8::from(*editable));
                self.list(default);
            }
        }
    }
}

pub fn encode(
    catalog: &PartCatalog,
    protocols: &ProtocolTable,
    network: &NetworkDefaults,
) -> Vec<u8> {
    let mut writer = Writer::default();
    let mut property_ids = BTreeMap::<String, usize>::new();
    let mut properties = Vec::new();
    for part in catalog.parts.values() {
        for property in part.props.values() {
            let key = serde_json::to_string(property).expect("property encoding");
            property_ids.entry(key).or_insert_with(|| {
                let index = properties.len();
                properties.push(property);
                index
            });
        }
    }
    writer.count(properties.len());
    for property in properties {
        writer.property(property);
    }
    writer.text(&catalog.version);
    writer.count(catalog.parts.len());
    for (key, part) in &catalog.parts {
        writer.text(key);
        writer.text(&part.id);
        writer.text(&part.family);
        writer.tag(codes::BEHAVIOURS, &part.behaviour);
        writer.byte(part.tier);
        writer.text(&part.glyph);
        writer.count(part.ports.len());
        for port in &part.ports {
            writer.text(&port.id);
            writer.tag(codes::DIRECTIONS, &port.dir);
            writer.count(port.protocols.len());
            for protocol in &port.protocols {
                writer.tag(codes::PROTOCOLS, protocol);
            }
            writer.bytes.extend(port.max_links.to_le_bytes());
            writer.tag(codes::SIDES, &port.default_side);
        }
        writer.count(part.props.len());
        for (name, property) in &part.props {
            writer.text(name);
            let key = serde_json::to_string(property).expect("property encoding");
            writer.count(property_ids[&key]);
        }
        for number in [
            part.capacity.vcpu,
            part.capacity.ram_gb,
            part.capacity.disk_gb,
            part.capacity.nic_mbps,
            part.capacity.disk_iops,
            part.capacity.disk_mb_s,
            part.capacity.ops_per_second,
            part.latency.median,
            part.latency.p99,
            part.memory.base_mb,
            part.memory.per_request_kb,
            part.memory.per_connection_kb,
            part.failure.mtbf_hours,
            part.failure.recovery_s,
        ] {
            writer.number(number);
        }
        writer.text(&part.price_item);
        writer.text(&part.unlock_world);
    }
    writer.text(&protocols.version);
    writer.count(protocols.protocols.len());
    for protocol in &protocols.protocols {
        writer.tag(codes::PROTOCOLS, &protocol.id);
        writer.tag(codes::TRANSPORTS, &protocol.transport);
        writer.number(protocol.handshake_rtt);
        writer.number(protocol.resumed_rtt);
        writer.bytes.extend(protocol.header_bytes.to_le_bytes());
        writer.number(protocol.payload_factor);
        writer.number(protocol.cpu_factor);
        writer.byte(u8::from(protocol.multiplexed));
        writer.byte(u8::from(protocol.connections_per_origin.is_some()));
        if let Some(connections) = protocol.connections_per_origin {
            writer.bytes.extend(connections.to_le_bytes());
        }
        writer.byte(u8::from(protocol.head_of_line));
        writer.tag(codes::PUSH, &protocol.push);
        writer.byte(protocol.ack_round_trips);
        writer.number(protocol.ram_per_connection_kb);
    }
    writer.text(&network.version);
    for number in [
        network.same_host_ms,
        network.same_az_ms,
        network.cross_az_ms,
        network.same_continent_ms.min,
        network.same_continent_ms.max,
        network.cross_continent_ms.min,
        network.cross_continent_ms.max,
    ] {
        writer.number(number);
    }
    writer.count(network.client_rtt_ms.len());
    for (name, range) in &network.client_rtt_ms {
        writer.text(name);
        writer.number(range.min);
        writer.number(range.max);
    }
    writer.number(network.default_nic_mbps);
    writer.bytes.extend(network.max_segment_bytes.to_le_bytes());
    writer.count(network.regions.len());
    for region in &network.regions {
        writer.text(region.id.as_str());
        writer.text(&region.continent);
        writer.number(region.latitude);
        writer.number(region.longitude);
    }
    let mut output = b"CGC2".to_vec();
    output.extend(u16::try_from(writer.strings.len()).unwrap().to_le_bytes());
    for value in writer.strings {
        output.extend(
            u16::try_from(value.len())
                .expect("catalog string length")
                .to_le_bytes(),
        );
        output.extend(value.as_bytes());
    }
    output.extend(writer.bytes);
    output
}
