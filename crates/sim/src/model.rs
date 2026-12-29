use cogore_content::{BehaviourKind, Part, PartSpec, TrafficClass};
#[cfg(feature = "replay-state")]
#[path = "replay_state/model.rs"]
mod replay_state;

use crate::{
    SimError,
    board_check::{flag, number, text},
};

#[derive(Clone, Debug)]
pub(crate) struct Model {
    pub kind: BehaviourKind,
    pub cpu_ms: Vec<f64>,
    pub read_cpu_ms: Vec<f64>,
    pub write_cpu_ms: Vec<f64>,
    pub median_ms: Vec<f64>,
    pub sigma: f64,
    pub cs2: f64,
    pub hit: Vec<f64>,
    pub vcpu: f64,
    pub ram_mb: f64,
    pub base_ram_mb: f64,
    pub ram_per_request_kb: f64,
    pub disk_iops: f64,
    pub disk_mb_s: f64,
    pub disk_read_mb: Vec<f64>,
    pub disk_write_mb: Vec<f64>,
    pub hottest_key_share: Vec<f64>,
    pub iops: Vec<f64>,
    pub read_iops: f64,
    pub write_iops: f64,
    pub pool: f64,
    pub buffer: f64,
    pub fanout: f64,
}

impl Model {
    pub fn new(part: &Part, spec: &PartSpec, classes: &[TrafficClass]) -> Result<Self, SimError> {
        use BehaviourKind::*;
        if spec.behaviour == Path {
            return Err(SimError::Invalid(
                "A Path part requires the checked Path engine.".into(),
            ));
        }
        if spec.behaviour == Zone {
            return Err(SimError::Invalid(
                "A host or zone must be in the board zones list.".into(),
            ));
        }
        let p = &part.props;
        let replicas = number(p, "replicas", 1.0);
        let vcpu = number(p, "vcpu", spec.capacity.vcpu) * replicas;
        let mut model = Self {
            kind: spec.behaviour,
            cpu_ms: Vec::with_capacity(classes.len()),
            read_cpu_ms: Vec::with_capacity(classes.len()),
            write_cpu_ms: Vec::with_capacity(classes.len()),
            median_ms: Vec::with_capacity(classes.len()),
            sigma: libm::log((spec.latency.p99 / spec.latency.median.max(0.000_001)).max(1.0))
                / 2.326_347_874_040_840_8,
            cs2: 1.0,
            hit: vec![0.0; classes.len()],
            vcpu,
            ram_mb: number(p, "ramGb", spec.capacity.ram_gb) * 1000.0 * replicas,
            base_ram_mb: (spec.memory.base_mb
                + crate::extended::extra_memory_mb(part, spec.behaviour)
                + number(p, "workerPool", 0.0) * number(p, "ramPerWorkerMb", 0.0))
                * replicas
                + if spec.behaviour == Cache {
                    number(p, "sizeGb", 1.0) * 1000.0
                } else {
                    0.0
                },
            ram_per_request_kb: number(p, "ramPerRequestKb", spec.memory.per_request_kb),
            disk_iops: spec.capacity.disk_iops * replicas,
            disk_mb_s: number(p, "diskMbS", spec.capacity.disk_mb_s) * replicas,
            disk_read_mb: Vec::with_capacity(classes.len()),
            disk_write_mb: Vec::with_capacity(classes.len()),
            hottest_key_share: Vec::with_capacity(classes.len()),
            iops: Vec::with_capacity(classes.len()),
            read_iops: number(p, "iopsPerRead", 1.0),
            write_iops: number(p, "iopsPerWrite", 2.0),
            pool: number(p, "workerPool", number(p, "maxConnections", 512.0)) * replicas,
            buffer: number(p, "bufferSize", 10_000.0),
            fanout: if flag(p, "batchRequests", false) {
                1.0
            } else {
                number(p, "fanout", 1.0)
            },
        };
        model.cs2 = libm::exp(model.sigma * model.sigma) - 1.0;
        match spec.behaviour {
            GpuInfer => {
                let gpu_ram = match text(p, "gpuModel", "h100") {
                    "t4" => 16000.0,
                    "l4" => 24000.0,
                    "a100" => 80000.0,
                    "h100" => 80000.0,
                    _ => spec.capacity.ram_gb * 1000.0,
                };
                model.ram_mb = gpu_ram * replicas;
                let tokens = classes
                    .iter()
                    .map(|class| (class.input_tokens + class.output_tokens) as f64)
                    .fold(0.0, f64::max)
                    .min(number(p, "contextTokens", 8192.0));
                model.ram_per_request_kb +=
                    tokens * number(p, "kvBytesPerToken", 524288.0) / 1000.0;
                model.pool = number(p, "maxBatch", 64.0) * replicas;
            }
            Olap => model.pool = number(p, "concurrencySlots", 8.0) * replicas,
            ChainNode => {
                model.buffer = number(p, "mempoolSize", 100000.0);
                model.pool = 1e12;
            }
            Queue => model.pool = 1e12,
            Agent => model.fanout = number(p, "stepsPerTask", 6.0) * number(p, "toolsPerStep", 2.0),
            Log => model.fanout = number(p, "consumerGroups", 1.0),
            _ => {}
        }
        model.fanout *= number(p, "recipientCount", 1.0);
        for (index, class) in classes.iter().enumerate() {
            let read = class.read_ratio;
            let (cpu, median, iops) = match spec.behaviour {
                Client => (0.0, number(p, "radioLatencyMs", 0.0), 0.0),
                Service | Lb | EdgeFn => {
                    let compression_ms =
                        class.resp_bytes as f64 / 1e6 * number(p, "compressionLevel", 0.0) * 20.0;
                    let cpu = number(p, "cpuMs", spec.latency.median)
                        + compression_ms
                        + if flag(p, "signRequests", false) {
                            0.03
                        } else {
                            0.0
                        };
                    let default_cpu = spec
                        .props
                        .get("cpuMs")
                        .map(|value| value.default_value())
                        .and_then(|value| value.number())
                        .unwrap_or(spec.latency.median);
                    (
                        cpu,
                        spec.latency.median * cpu / default_cpu.max(0.000_001),
                        0.0,
                    )
                }
                SqlDb | KvDb => {
                    let scan = database_read_work(part, class);
                    let indexes = 1.0 + (number(p, "indexCount", 1.0) - 1.0).max(0.0) * 0.1;
                    let lock = 1.0 + number(p, "hotRowShare", 0.0) * (1.0 - read) * 10.0;
                    let cpu = (read * scan / number(p, "readsPerVcpu", 15_000.0)
                        + (1.0 - read) * indexes / number(p, "writesPerVcpu", 2_500.0))
                        * 1000.0
                        * lock;
                    // A durable commit waits for its group commit window to close.
                    let commit_wait = if spec.behaviour == SqlDb && class.durable_commits {
                        number(p, "groupCommitMs", 0.0).max(0.0) / 2.0
                    } else {
                        0.0
                    };
                    // A write does not pay the scan of a table with no index.
                    // A scan from the class query keeps the old law.
                    let write_scan = if missing_index_scan(part, class) {
                        1.0
                    } else {
                        scan
                    };
                    (
                        cpu,
                        spec.latency.median * (read * scan + (1.0 - read) * write_scan)
                            + (1.0 - read) * (number(p, "fsyncMs", 0.4) + commit_wait),
                        read * number(p, "iopsPerRead", 1.0)
                            + (1.0 - read) * number(p, "iopsPerWrite", 2.0),
                    )
                }
                Cache | Cdn => {
                    model.hit[index] = cache_hit(part, class);
                    (
                        1000.0 / spec.capacity.ops_per_second.max(1.0),
                        if spec.behaviour == Cdn {
                            number(p, "edgeLatencyMs", 10.0)
                        } else {
                            spec.latency.median
                        },
                        0.0,
                    )
                }
                Security => (
                    1000.0 / spec.capacity.ops_per_second.max(1.0),
                    spec.latency.median,
                    0.0,
                ),
                ObjectStore => {
                    let prefixes = number(p, "prefixes", 1.0).max(1.0);
                    (
                        1000.0
                            * (read / number(p, "readsPerPrefix", 5500.0)
                                + (1.0 - read) / number(p, "writesPerPrefix", 3500.0))
                            / prefixes,
                        spec.latency.median
                            + (class.resp_bytes as f64 / 1e9) * 1000.0
                                / spec.capacity.disk_mb_s.max(1.0),
                        0.0,
                    )
                }
                Dns => (
                    1000.0 / spec.capacity.ops_per_second.max(1.0),
                    spec.latency.median,
                    0.0,
                ),
                ChainNode if class.chain.is_some() => {
                    let law = crate::chain::node_law(part, class, model.vcpu);
                    (
                        read * law.read_cpu_ms + (1.0 - read) * law.write_cpu_ms,
                        read * law.read_ms + (1.0 - read) * law.write_ms,
                        1.0,
                    )
                }
                _ => crate::extended::coefficients(part, spec, class).ok_or_else(|| {
                    SimError::Unsupported(format!("part behavior {:?}", spec.behaviour))
                })?,
            };
            let (read_cpu, write_cpu) = if matches!(spec.behaviour, SqlDb | KvDb) {
                let scan = database_read_work(part, class);
                (
                    1000.0 * scan / number(p, "readsPerVcpu", 15_000.0),
                    1000.0 * (1.0 + (number(p, "indexCount", 1.0) - 1.0).max(0.0) * 0.1)
                        / number(p, "writesPerVcpu", 2500.0),
                )
            } else if spec.behaviour == ObjectStore {
                let prefixes = number(p, "prefixes", 1.0).max(1.0);
                (
                    1000.0 / number(p, "readsPerPrefix", 5500.0) / prefixes,
                    1000.0 / number(p, "writesPerPrefix", 3500.0) / prefixes,
                )
            } else if spec.behaviour == ChainNode && class.chain.is_some() {
                let law = crate::chain::node_law(part, class, model.vcpu);
                (law.read_cpu_ms, law.write_cpu_ms)
            } else {
                (cpu, cpu)
            };
            model.read_cpu_ms.push(read_cpu);
            model.write_cpu_ms.push(write_cpu);
            model.cpu_ms.push(cpu.max(0.000_001));
            model.median_ms.push(median);
            model.iops.push(iops);
            model
                .hottest_key_share
                .push(class.keys.as_ref().map_or(0.0, |keys| {
                    let count = keys.count.max(1) as f64;
                    let harmonic = if (keys.zipf - 1.0).abs() < 1e-9 {
                        1.0 + libm::log(count)
                    } else {
                        1.0 + (libm::pow(count, 1.0 - keys.zipf) - 1.0) / (1.0 - keys.zipf)
                    };
                    1.0 / harmonic.max(1.0)
                }));
            if matches!(spec.behaviour, SqlDb | KvDb) {
                model
                    .disk_read_mb
                    .push(class.resp_bytes as f64 / 1e6 * database_read_work(part, class));
                model.disk_write_mb.push(
                    (class.req_bytes as f64
                        + if part.part_type == "db.timeseries" {
                            crate::retention::POINT_METADATA_BYTES
                        } else {
                            0.0
                        })
                        / 1e6,
                );
            } else if spec.behaviour == Log {
                let bytes = class.req_bytes as f64 * number(p, "compressionRatio", 0.5);
                model.disk_read_mb.push(bytes / 1e6);
                model.disk_write_mb.push(bytes / 1e6);
            } else {
                model.disk_read_mb.push(0.0);
                model.disk_write_mb.push(0.0);
            }
        }
        Ok(model)
    }

    pub fn forward(&self, class: usize, read_ratio: f64) -> f64 {
        if matches!(self.kind, BehaviourKind::Cache | BehaviourKind::Cdn) {
            1.0 - self.hit[class] * read_ratio
        } else {
            self.fanout
        }
    }
}

/// True when the read work of this class comes from a missing index.
fn missing_index_scan(part: &Part, class: &TrafficClass) -> bool {
    let p = &part.props;
    let unindexed_query = class.query.as_ref().is_some_and(|query| {
        use cogore_content::QueryKind;
        !match query.kind {
            QueryKind::Point => flag(p, "index", true) && number(p, "indexCount", 1.0) >= 1.0,
            QueryKind::JsonPath => part.part_type == "db.document",
            QueryKind::FullText | QueryKind::Nearby => false,
            QueryKind::History => {
                part.part_type == "db.widecolumn" && text(p, "partitionKey", "hash") == "time"
            }
        }
    });
    !unindexed_query && (!flag(p, "index", true) || number(p, "indexCount", 1.0) < 1.0)
}

pub(crate) fn database_read_work(part: &Part, class: &TrafficClass) -> f64 {
    let p = &part.props;
    if let Some(query) = &class.query {
        use cogore_content::QueryKind;
        let indexed = match query.kind {
            QueryKind::Point => flag(p, "index", true) && number(p, "indexCount", 1.0) >= 1.0,
            QueryKind::JsonPath => part.part_type == "db.document",
            QueryKind::FullText | QueryKind::Nearby => false,
            QueryKind::History => {
                part.part_type == "db.widecolumn" && text(p, "partitionKey", "hash") == "time"
            }
        };
        if !indexed {
            return query.rows as f64 / query.result_rows as f64;
        }
    }
    if !flag(p, "index", true) || number(p, "indexCount", 1.0) < 1.0 {
        return number(p, "rows", 1_000_000.0)
            .max(number(p, "queryOffset", 0.0) + number(p, "pageSize", 50.0))
            / 100.0;
    }
    if text(p, "pagination", "offset") == "offset" {
        1.0 + number(p, "queryOffset", 0.0) / number(p, "pageSize", 50.0).max(1.0)
    } else {
        1.0
    }
}

pub(crate) fn cache_hit(part: &Part, class: &TrafficClass) -> f64 {
    let p = &part.props;
    let keys = class
        .keys
        .as_ref()
        .map_or(10_000.0, |keys| keys.count as f64)
        .max(1.0);
    let alpha = class.keys.as_ref().map_or(1.0, |keys| keys.zipf).max(0.0);
    let entries = (number(p, "sizeGb", 1.0) * 1e9
        / (class.resp_bytes as f64 + number(p, "keyOverheadBytes", 60.0)).max(1.0))
    .min(keys);
    let harmonic = |n: f64| {
        if (alpha - 1.0).abs() < 1e-9 {
            1.0 + libm::log(n.max(1.0))
        } else {
            1.0 + (libm::pow(n.max(1.0), 1.0 - alpha) - 1.0) / (1.0 - alpha)
        }
    };
    let popularity = (harmonic(entries) / harmonic(keys)).clamp(0.0, 1.0);
    let ttl = number(p, "ttlS", 60.0);
    let reuse = class.rate.base * class.read_ratio * ttl;
    let mut hit = popularity * reuse / (keys + reuse).max(1.0);
    if flag(p, "invalidateOnWrite", false) {
        hit *= class.read_ratio;
    }
    if number(p, "sizeGb", 1.0) <= 0.0 || ttl <= 0.0 {
        hit = 0.0;
    }
    hit.clamp(0.0, 0.999_999)
}

#[cfg(test)]
mod path_admission_tests {
    use super::*;

    #[test]
    fn supplied_path_alias_cannot_construct_a_fluid_model() {
        let data = crate::resources::Resources::builtin();
        let mut spec = data.catalog.parts["svc.api.fast"].clone();
        spec.id = "part.alias".into();
        spec.behaviour = BehaviourKind::Path;
        let part = Part {
            id: "p".into(),
            part_type: spec.id.clone(),
            ..Part::default()
        };
        assert!(
            matches!(Model::new(&part, &spec, &[]), Err(SimError::Invalid(message)) if message.contains("checked Path engine"))
        );
    }
}
