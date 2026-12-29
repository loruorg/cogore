use cogore_content::Metric;
use serde::{
    Deserialize, Serialize,
    ser::{self, Impossible},
};
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum DerivedMetric {
    P50,
    P99,
    ErrorRate,
    Throughput,
    Availability,
    Durability,
    Freshness,
    Cost,
    Parts,
    Edits,
    LostWrites,
    StaleReads,
    ReadYourWritesViolations,
    Duplicates,
    DoubleSpends,
    DoubleBookings,
    OutOfOrder,
    LateEventsDropped,
    SplitBrainWrites,
    DirtyReads,
    NonRepeatableReads,
    LostUpdates,
    WriteSkew,
    Phantoms,
    CpuUtilization,
    RamGb,
    DiskGb,
    BandwidthMbps,
    HitRatio,
    OriginEgressGb,
    ReplicaLag,
    QueueLag,
    CompletionTime,
    Rpo,
    Rto,
    Ttft,
    Recall,
    Precision,
    Accuracy,
    Quality,
    FalsePositiveRate,
    BlockRate,
    SecurityScore,
    TheftRisk,
    RebufferRate,
    DataMismatches,
    RemappedKeys,
    DetectionTime,
    ReplayTime,
    SloTime,
    BudgetLoss,
    GasCost,
}
struct Variant;
impl serde::Serializer for Variant {
    type Ok = (&'static str, u32, &'static str);
    type Error = serde_json::Error;
    type SerializeSeq = Impossible<Self::Ok, Self::Error>;
    type SerializeTuple = Impossible<Self::Ok, Self::Error>;
    type SerializeTupleStruct = Impossible<Self::Ok, Self::Error>;
    type SerializeTupleVariant = Impossible<Self::Ok, Self::Error>;
    type SerializeMap = Impossible<Self::Ok, Self::Error>;
    type SerializeStruct = Impossible<Self::Ok, Self::Error>;
    type SerializeStructVariant = Impossible<Self::Ok, Self::Error>;
    fn serialize_unit_variant(
        self,
        n: &'static str,
        i: u32,
        v: &'static str,
    ) -> Result<Self::Ok, Self::Error> {
        Ok((n, i, v))
    }
    fn serialize_bool(self, _v: bool) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_i8(self, _v: i8) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_i16(self, _v: i16) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_i32(self, _v: i32) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_i64(self, _v: i64) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_u8(self, _v: u8) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_u16(self, _v: u16) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_u32(self, _v: u32) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_u64(self, _v: u64) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_f32(self, _v: f32) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_f64(self, _v: f64) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_char(self, _v: char) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_str(self, _v: &str) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_bytes(self, _v: &[u8]) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_some<T: Serialize + ?Sized>(self, _v: &T) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_unit_struct(self, _n: &'static str) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _n: &'static str,
        _v: &T,
    ) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _n: &'static str,
        _i: u32,
        _v: &'static str,
        _x: &T,
    ) -> Result<Self::Ok, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_seq(self, _n: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_tuple(self, _n: usize) -> Result<Self::SerializeTuple, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_tuple_struct(
        self,
        _s: &'static str,
        _n: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_tuple_variant(
        self,
        _s: &'static str,
        _i: u32,
        _v: &'static str,
        _n: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_map(self, _n: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_struct(
        self,
        _s: &'static str,
        _n: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
    fn serialize_struct_variant(
        self,
        _s: &'static str,
        _i: u32,
        _v: &'static str,
        _n: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        Err(ser::Error::custom("expected unit variant"))
    }
}
#[test]
fn all_metrics_keep_derived_unit_variant_metadata_and_json_bytes() {
    let all = [
        DerivedMetric::P50,
        DerivedMetric::P99,
        DerivedMetric::ErrorRate,
        DerivedMetric::Throughput,
        DerivedMetric::Availability,
        DerivedMetric::Durability,
        DerivedMetric::Freshness,
        DerivedMetric::Cost,
        DerivedMetric::Parts,
        DerivedMetric::Edits,
        DerivedMetric::LostWrites,
        DerivedMetric::StaleReads,
        DerivedMetric::ReadYourWritesViolations,
        DerivedMetric::Duplicates,
        DerivedMetric::DoubleSpends,
        DerivedMetric::DoubleBookings,
        DerivedMetric::OutOfOrder,
        DerivedMetric::LateEventsDropped,
        DerivedMetric::SplitBrainWrites,
        DerivedMetric::DirtyReads,
        DerivedMetric::NonRepeatableReads,
        DerivedMetric::LostUpdates,
        DerivedMetric::WriteSkew,
        DerivedMetric::Phantoms,
        DerivedMetric::CpuUtilization,
        DerivedMetric::RamGb,
        DerivedMetric::DiskGb,
        DerivedMetric::BandwidthMbps,
        DerivedMetric::HitRatio,
        DerivedMetric::OriginEgressGb,
        DerivedMetric::ReplicaLag,
        DerivedMetric::QueueLag,
        DerivedMetric::CompletionTime,
        DerivedMetric::Rpo,
        DerivedMetric::Rto,
        DerivedMetric::Ttft,
        DerivedMetric::Recall,
        DerivedMetric::Precision,
        DerivedMetric::Accuracy,
        DerivedMetric::Quality,
        DerivedMetric::FalsePositiveRate,
        DerivedMetric::BlockRate,
        DerivedMetric::SecurityScore,
        DerivedMetric::TheftRisk,
        DerivedMetric::RebufferRate,
        DerivedMetric::DataMismatches,
        DerivedMetric::RemappedKeys,
        DerivedMetric::DetectionTime,
        DerivedMetric::ReplayTime,
        DerivedMetric::SloTime,
        DerivedMetric::BudgetLoss,
        DerivedMetric::GasCost,
    ];
    for old in all {
        let bytes = serde_json::to_vec(&old).unwrap();
        let new: Metric = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(bytes, serde_json::to_vec(&new).unwrap());
        let (_, old_index, old_name) = old.serialize(Variant).unwrap();
        let (new_type, new_index, new_name) = new.serialize(Variant).unwrap();
        assert_eq!(new_type, "Metric");
        assert_eq!((new_index, new_name), (old_index, old_name));
    }
}

fn same_decode(raw: &str) {
    let old = serde_json::from_str::<DerivedMetric>(raw);
    let new = serde_json::from_str::<Metric>(raw);
    assert_eq!(old.is_ok(), new.is_ok(), "decision for {raw}");
    if let (Ok(old), Ok(new)) = (old, new) {
        assert_eq!(
            serde_json::to_vec(&old).unwrap(),
            serde_json::to_vec(&new).unwrap(),
            "value for {raw}"
        );
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) {
        let old = serde_json::from_value::<DerivedMetric>(value.clone());
        let new = serde_json::from_value::<Metric>(value);
        assert_eq!(old.is_ok(), new.is_ok(), "Value decision for {raw}");
        if let (Ok(old), Ok(new)) = (old, new) {
            assert_eq!(
                serde_json::to_vec(&old).unwrap(),
                serde_json::to_vec(&new).unwrap(),
                "Value for {raw}"
            );
        }
    }
}
#[test]
fn unit_metric_reader_preserves_strings_maps_and_rejections() {
    let names = [
        "p50",
        "p99",
        "errorRate",
        "throughput",
        "availability",
        "durability",
        "freshness",
        "cost",
        "parts",
        "edits",
        "lostWrites",
        "staleReads",
        "readYourWritesViolations",
        "duplicates",
        "doubleSpends",
        "doubleBookings",
        "outOfOrder",
        "lateEventsDropped",
        "splitBrainWrites",
        "dirtyReads",
        "nonRepeatableReads",
        "lostUpdates",
        "writeSkew",
        "phantoms",
        "cpuUtilization",
        "ramGb",
        "diskGb",
        "bandwidthMbps",
        "hitRatio",
        "originEgressGb",
        "replicaLag",
        "queueLag",
        "completionTime",
        "rpo",
        "rto",
        "ttft",
        "recall",
        "precision",
        "accuracy",
        "quality",
        "falsePositiveRate",
        "blockRate",
        "securityScore",
        "theftRisk",
        "rebufferRate",
        "dataMismatches",
        "remappedKeys",
        "detectionTime",
        "replayTime",
        "sloTime",
        "budgetLoss",
        "gasCost",
    ];
    for name in names {
        same_decode(&format!("\"{name}\""));
        same_decode(&format!("{{\"{name}\":null}}"));
        for value in ["0", "false", "[]", "{}", "\"\"", "1e309"] {
            same_decode(&format!("{{\"{name}\":{value}}}"));
        }
        same_decode(&format!("{{\"{name}\":null,\"{name}\":null}}"));
        same_decode(&format!("{{\"{name}\":null,\"p50\":null}}"));
        let escaped = name
            .chars()
            .map(|c| format!("\\u{:04x}", c as u32))
            .collect::<String>();
        same_decode(&format!("\"{escaped}\""));
        same_decode(&format!("{{\"{escaped}\":null}}"));
    }
    for raw in [
        "null",
        "true",
        "0",
        "51",
        "52",
        "-1",
        "1.0",
        "1e309",
        "[]",
        "{}",
        "[\"p50\"]",
        "\"P50\"",
        "\"\"",
        "{\"unknown\":null}",
        "{\"p50\":null,\"unknown\":null}",
    ] {
        same_decode(raw);
    }
}
