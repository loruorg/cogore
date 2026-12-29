#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum DerivedEvent {
    /// Delete a fraction of the selected source key population.
    Delete {
        at: f64,
        part: String,
        class: String,
        fraction: f64,
    },
    /// Destroy the selected simulated database data and start backup recovery.
    DataLoss {
        at: f64,
        part: String,
    },
    Fail {
        at: f64,
        #[serde(default)]
        part: Option<String>,
        #[serde(default)]
        zone: Option<String>,
        #[serde(default)]
        duration: Option<f64>,
    },
    Recover {
        at: f64,
        #[serde(default)]
        part: Option<String>,
        #[serde(default)]
        zone: Option<String>,
    },
    Slow {
        at: f64,
        part: String,
        factor: f64,
        duration: f64,
    },
    Partition {
        at: f64,
        a: String,
        b: String,
        duration: f64,
    },
    Cut {
        at: f64,
        connection: String,
        #[serde(default)]
        duration: Option<f64>,
    },
    Heal {
        at: f64,
        connection: String,
    },
    /// Add measured latency to one connection, with optional expiry.
    LinkLatency {
        at: f64,
        connection: String,
        ms: f64,
        #[serde(default)]
        duration: Option<f64>,
    },
    Loss {
        at: f64,
        connection: String,
        p: f64,
        duration: f64,
    },
    Spike {
        at: f64,
        class: String,
        factor: f64,
        duration: f64,
    },
    HotKey {
        at: f64,
        class: String,
        share: f64,
        duration: f64,
    },
    GcPause {
        at: f64,
        part: String,
        ms: f64,
    },
    NoisyNeighbor {
        at: f64,
        host: String,
        factor: f64,
        duration: f64,
    },
    ClockSkew {
        at: f64,
        part: String,
        ms: f64,
    },
    Deploy {
        at: f64,
        part: String,
        mode: DeployKind,
        #[serde(default)]
        error_rate: f64,
    },
    RegionOutage {
        at: f64,
        region: cogore_content::RegionId,
        #[serde(default)]
        duration: Option<f64>,
    },
    PriceChange {
        at: f64,
        item: String,
        factor: f64,
    },
    ConfigChange {
        at: f64,
        part: String,
        #[serde(deserialize_with = "cogore_content::link_physics::deserialize_properties")]
        props: Properties,
    },
    Corrupt {
        at: f64,
        part: String,
        share: f64,
    },
    Compromise {
        at: f64,
        part: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rate: Option<f64>,
    },
}
