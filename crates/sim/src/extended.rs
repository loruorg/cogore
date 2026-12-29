//! Resource laws for the data, model, and workflow behavior families.
use crate::board_check::{flag, number, text};
use cogore_content::{BehaviourKind, Part, PartSpec, TrafficClass};

/// CPU demand in ms/request, own latency in ms, and disk operations/request.
pub(crate) fn coefficients(
    part: &Part,
    spec: &PartSpec,
    class: &TrafficClass,
) -> Option<(f64, f64, f64)> {
    use BehaviourKind::*;
    let p = &part.props;
    let bytes = class.req_bytes.max(1) as f64;
    let nominal = spec.capacity.ops_per_second.max(1.0);
    let latency = spec.latency.median;
    let result = match spec.behaviour {
        Log => {
            let bandwidth = (number(p, "partitions", 1.0) * number(p, "mbpsPerPartition", 10.0))
                .min(number(p, "brokerMbps", 300.0));
            let bytes = bytes * number(p, "compressionRatio", 0.5);
            (
                1000.0 / nominal.min(bandwidth * 1e6 / bytes.max(1.0))
                    + class.req_bytes as f64 / 1e6 * 2.0,
                latency,
                1.0 / number(p, "batchSize", 100.0).max(1.0),
            )
        }
        Queue => (
            1000.0 / nominal,
            latency,
            if flag(p, "durable", true) { 1.0 } else { 0.0 },
        ),
        Search => {
            let terms = class.query.as_ref().map_or_else(
                || number(p, "termsPerQuery", 3.0).max(1.0),
                |query| query.terms as f64,
            );
            let documents = class.query.as_ref().map_or_else(
                || number(p, "indexDocuments", 1e6),
                |query| query.rows as f64,
            );
            let depth = libm::log2(documents.max(2.0));
            let work = class.query.as_ref().map_or(terms * depth / 60.0, |query| {
                if query.kind == cogore_content::QueryKind::Nearby && !flag(p, "geospatial", false)
                {
                    query.rows as f64 / query.result_rows as f64
                } else {
                    terms * depth / 60.0
                }
            });
            let shards = number(p, "shards", 1.0).max(1.0);
            (
                1000.0 / nominal * work / shards,
                latency * work + libm::log2(shards) * 0.1,
                class.read_ratio,
            )
        }
        Olap => {
            let scan = bytes
                * number(p, "compressionRatio", 0.2)
                * if flag(p, "partitionPruning", false) {
                    0.1
                } else {
                    1.0
                };
            let ms = scan / (number(p, "scanMbpsPerVcpu", 1000.0).max(0.001) * 1e6) * 1000.0;
            (ms.max(0.001), ms.max(latency), scan / 4096.0)
        }
        StreamProc => {
            let overlap = if text(p, "windowKind", "tumbling") == "sliding" {
                (number(p, "windowS", 60.0) / number(p, "watermarkS", 10.0).max(1.0)).max(1.0)
            } else {
                1.0
            };
            (
                1000.0 / nominal * overlap,
                latency * overlap,
                if flag(p, "exactlyOnce", false) {
                    1.0
                } else {
                    0.0
                },
            )
        }
        Batch => {
            let throughput = number(p, "throughputMbps", 100.0).max(0.001)
                * number(p, "parallelism", 4.0).max(1.0);
            let ms = bytes / (throughput * 1e6) * 1000.0;
            (ms.max(0.001), ms.max(latency), bytes / 4096.0)
        }
        GpuInfer => {
            let (input, cached) = match &class.llm {
                // An LLM class: the cache serves at most the shared prefix,
                // and the server reads at most contextTokens of the prompt.
                Some(llm) => (
                    (class.input_tokens as f64).min(number(p, "contextTokens", 8192.0)),
                    number(p, "prefixCacheRatio", 0.0).min(llm.prefix_share),
                ),
                None => (
                    class.input_tokens as f64,
                    number(p, "prefixCacheRatio", 0.0),
                ),
            };
            let tokens = class.output_tokens.max(1) as f64 + input * 0.1 * (1.0 - cached);
            let batch = number(p, "batchSize", 32.0)
                .min(number(p, "maxBatch", 64.0))
                .max(1.0);
            let batching = (1.0 + libm::log2(batch)) / 6.0;
            let size = 8.0 / number(p, "modelBillions", 8.0).max(0.1);
            let quantization = 16.0 / number(p, "quantizationBits", 16.0).max(1.0);
            let throughput = number(p, "tokensPerSecond", 2500.0)
                * batching
                * size
                * libm::sqrt(quantization)
                * if flag(p, "continuousBatching", true) {
                    1.0
                } else {
                    0.65
                };
            let demand = tokens / throughput.max(0.001) * 1000.0;
            (demand, number(p, "ttftMs", 150.0) + demand * batch, 0.0)
        }
        CpuInfer => {
            let kind = match text(p, "modelKind", "boosted_trees") {
                "logistic" => 0.2,
                "small_nn" => 3.0,
                _ => 1.0,
            };
            let batch = number(p, "batchSize", 1.0).max(1.0);
            let ms = number(p, "latencyMs", 1.0) * kind;
            (ms / (1.0 + libm::log2(batch) * 0.25), ms, 0.0)
        }
        VectorDb => {
            // A labeled class searches wide enough for the recall prop, and
            // its keyword leg has a cost. Other classes keep the old law.
            let (effort, hybrid) = if class.labels.is_some() {
                (
                    crate::quality::vector_width(p) / 64.0,
                    if flag(p, "hybridSearch", false) {
                        crate::quality::HYBRID_COST
                    } else {
                        1.0
                    },
                )
            } else {
                (number(p, "efSearch", 64.0).max(1.0) / 64.0, 1.0)
            };
            let effort = effort * hybrid;
            let dimensions = number(p, "dimensions", 768.0).max(1.0) / 768.0;
            let rerank = if flag(p, "rerank", false) { 2.0 } else { 1.0 };
            (
                1000.0 / number(p, "qpsPerVcpu", 1000.0).max(1.0) * effort * dimensions * rerank,
                latency * effort * rerank,
                0.0,
            )
        }
        FeatureStore => (1000.0 / nominal, number(p, "latencyMs", 2.5), 1.0),
        LlmApi if class.llm.is_some() && part.part_type == "llm.gateway" => {
            // A gateway routes LLM calls: a short own time and its call quota.
            (
                1000.0 * number(p, "vcpu", spec.capacity.vcpu) * number(p, "replicas", 1.0)
                    / (number(p, "rpm", 10000.0) / 60.0).max(0.001),
                crate::llm::ROUTER_MS,
                0.0,
            )
        }
        LlmApi => {
            let tokens = (class.input_tokens + class.output_tokens) as f64;
            let rate = (number(p, "rpm", 10000.0) / 60.0).min(if tokens > 0.0 {
                number(p, "tpm", 1e6) / (tokens * 60.0)
            } else {
                f64::MAX
            });
            let ms = crate::llm::api_ttft_ms(p, class, latency)
                + class.output_tokens as f64 / number(p, "tokensPerSecond", 100.0).max(0.001)
                    * 1000.0;
            // The remote account has one quota. Local compute settings do
            // not multiply RPM or TPM. These coefficients map the account
            // quota into the shared service capacity solver.
            (
                1000.0 * number(p, "vcpu", spec.capacity.vcpu) * number(p, "replicas", 1.0)
                    / rate.max(0.001),
                ms,
                0.0,
            )
        }
        Agent => {
            let steps = number(p, "stepsPerTask", 6.0).max(1.0);
            let tools = number(p, "toolsPerStep", 2.0).max(1.0);
            (
                1000.0 / nominal * steps * tools,
                latency * steps * tools,
                if flag(p, "durable", false) {
                    steps
                } else {
                    0.0
                },
            )
        }
        Sandbox => (
            number(p, "warmStartMs", 20.0),
            number(p, "warmStartMs", 20.0),
            0.0,
        ),
        ChainNode => {
            let block = number(p, "blockTimeS", 12.0).max(0.001);
            let capacity = number(p, "blockCapacity", 1000.0).max(1.0);
            (
                block / capacity * 1000.0,
                block * (number(p, "confirmations", 1.0).max(1.0) - 0.5) * 1000.0,
                1.0,
            )
        }
        Wallet => {
            let quorum = number(p, "approvalQuorum", 1.0).max(1.0);
            let ms = number(p, "signingMs", 1.0) * quorum;
            (ms, ms, 1.0)
        }
        Matching => {
            let partitions = if flag(p, "sequencer", true) {
                1.0
            } else {
                number(p, "instruments", 1000.0).max(1.0)
            };
            (
                1000.0 / (number(p, "ordersPerSecond", 1e6) * partitions).max(1.0),
                number(p, "latencyMs", 0.05),
                0.0,
            )
        }
        Observability => (
            1000.0 * bytes / (number(p, "ingestMbps", 100.0).max(0.001) * 1e6),
            latency,
            bytes / 4096.0,
        ),
        _ => return None,
    };
    Some(result)
}

pub(crate) fn extra_memory_mb(part: &Part, kind: BehaviourKind) -> f64 {
    let p = &part.props;
    match kind {
        BehaviourKind::VectorDb => {
            number(p, "vectors", 1e6) * (number(p, "dimensions", 768.0) * 4.0 + 128.0) / 1e6
        }
        BehaviourKind::GpuInfer => {
            number(p, "modelBillions", 8.0) * 1000.0 * number(p, "quantizationBits", 16.0) / 8.0
        }
        BehaviourKind::StreamProc => number(p, "stateGb", 1.0) * 1000.0,
        _ => 0.0,
    }
}
