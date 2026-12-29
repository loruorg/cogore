/**
 * Readable names for part settings. Catalog keys are code names ("ttlS",
 * "readQuorum"); players see "TTL (s)" and "Read quorum".
 */
const names: Record<string, string> = {
  replicas: "Replicas",
  vcpu: "vCPU",
  ramGb: "Memory",
  diskGb: "Disk",
  nicMbps: "Network",
  az: "Zone",
  managed: "Managed service",
  timeoutMs: "Timeout",
  retries: "Retries",
  backoffMs: "Retry backoff",
  idempotency: "Idempotency key",
  breakerWindowS: "Breaker window",
  breakerCooldownS: "Breaker cooldown",
  minReplicas: "Minimum replicas",
  maxReplicas: "Maximum replicas",
  targetUtilization: "Target CPU use",
  cooldownS: "Scale cooldown",
  ttlS: "TTL",
  mtls: "Mutual TLS",
  wal: "Write-ahead log",
  rpm: "Requests per minute",
  tpm: "Tokens per minute",
  cpuClass: "CPU class",
  cpuSteal: "CPU steal",
  diskIops: "Disk IOPS",
  readQuorum: "Read quorum",
  writeQuorum: "Write quorum",
  originShield: "Origin shield",
  staleWhileRevalidateS: "Serve stale for",
  gpuMemoryGb: "GPU memory",
  gpuModel: "GPU model",
  replicaLagS: "Replica lag",
  readYourWrites: "Read your own writes",
  logRetentionS: "Log retention",
  tokenLifetimeS: "Token lifetime",
  healthIntervalS: "Health check interval",
  syntheticIntervalS: "Synthetic check interval",
  blockTimeS: "Block time",
  indexLagS: "Index lag",
  leaseS: "Lease",
  compactionMbS: "Compaction speed",
  diskMbS: "Disk speed",
  radioLatencyMs: "Radio latency",
  zeroRtt: "0-RTT resume",
  terminateTls: "Terminate TLS",
  visibilityTimeoutS: "Visibility timeout",
  visibilityTimeoutMs: "Visibility timeout",
  cpuLimitMs: "CPU limit",
  retryDelayMs: "Retry delay",
  memoryLimitMb: "Memory limit",
  executionTimeoutS: "Run timeout",
  idleTimeoutS: "Idle timeout",
  tickRate: "Tick rate",
  snapshotEveryEntries: "Snapshot every",
  uplinkMbps: "Uplink",
  rtcMode: "Call mode",
  freshnessS: "Freshness",
  efSearch: "Search width (ef)",
  topK: "Top K",
  modelBillions: "Model size",
  quantizationBits: "Quantization",
  backupIntervalS: "Backup interval",
  restoreMbps: "Restore speed",
  bloomBitsPerItem: "Bloom bits per item",
  budgetUsd: "Budget",
  withdrawalLimitUsd: "Withdrawal limit",
  jobSizeGb: "Job size",
  stateGb: "State size",
  sizeGb: "Size",
  storageGb: "Storage",
  fileSizeMb: "File size",
  chunkBytes: "Chunk size",
  promptCacheRatio: "Prompt cache share",
  prefixCacheRatio: "Prefix cache share",
  hotFraction: "Hot share",
  newConnectionRatio: "New connection share",
  packetLoss: "Packet loss",
  ingestMbps: "Ingest",
  throughputMbps: "Throughput",
  ackMode: "Write acknowledgment",
  sessionStore: "Session store",
  dedup: "Deduplication",
  nonceManager: "Nonce manager",
  mempoolSize: "Mempool size",
  feeBid: "Fee bid",
  idScheme: "ID scheme",
  tableFormat: "Table format",
  bootS: "Boot time",
  brokerMbps: "Broker bandwidth",
  capacityJobs: "Job capacity",
  checkpointS: "Checkpoint interval",
  chunkTokens: "Tokens per chunk",
  cpuMs: "CPU time",
  datasetGb: "Data set size",
  fanout: "Fan-out",
  fsyncMs: "Fsync time",
  keepAlive: "Keep-alive",
  kvBytesPerToken: "KV cache bytes per token",
  labelWaitDays: "Label wait",
  logBytesPerRequest: "Log size per request",
  offlineFraction: "Offline share",
  qos: "QoS level",
  qpsPerVcpu: "Queries per vCPU",
  ramPerRequestKb: "Memory per request",
  ramPerWorkerMb: "Memory per worker",
  readsPerVcpu: "Reads per vCPU",
  replayPerVcpu: "Replay per vCPU",
  retentionDays: "Retention",
  retentionHours: "Retention",
  scanMbpsPerVcpu: "Scan Mbps per vCPU",
  signedUrls: "Signed URLs",
  signingMs: "Signing time",
  snapshotBytes: "Snapshot size",
  startS: "Start time",
  tier: "Storage tier",
  ttftMs: "Time to first token",
  windowS: "Window size",
  writesPerVcpu: "Writes per vCPU",
};
const units: Array<[RegExp, string]> = [
  [/MbS$/, "MB/s"],
  [/Mbps$/, "Mbps"],
  [/Ms$/, "ms"],
  [/Gb$/, "GB"],
  [/Mb$/, "MB"],
  [/Usd$/, "USD"],
  [/Bytes$/, "bytes"],
  [/Billions$/, "billion"],
  [/Bits$/, "bits"],
  [/Kb$/, "KB"],
  [/Days$/, "days"],
  [/Hours$/, "hours"],
  [/S$/, "s"],
];
const words: Record<string, string> = {
  cpu: "CPU",
  gpu: "GPU",
  tls: "TLS",
  ttl: "TTL",
  api: "API",
  sql: "SQL",
  id: "ID",
  iops: "IOPS",
  rtt: "RTT",
  usd: "USD",
  vcpu: "vCPU",
  kv: "KV",
  qps: "QPS",
  url: "URL",
  urls: "URLs",
  mbps: "Mbps",
};

function humanize(code: string): string {
  const spaced = code
    .replace(/[_-]+/g, " ")
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .map((word) => words[word] ?? word)
    .join(" ");
  return spaced.charAt(0).toUpperCase() + spaced.slice(1);
}

/** The unit implied by the key, unless the catalog gives one. */
export function propertyUnit(key: string, unit: string | null | undefined): string | null {
  if (unit) return unit;
  for (const [pattern, value] of units) if (pattern.test(key)) return value;
  return null;
}

export function propertyName(key: string): string {
  if (names[key]) return names[key];
  let base = key;
  for (const [pattern] of units) {
    if (pattern.test(base)) {
      base = base.replace(pattern, "");
      break;
    }
  }
  return humanize(base || key);
}

const values: Record<string, string> = {
  semi_sync: "Semi-sync",
  at_least_once: "At least once",
  at_most_once: "At most once",
  exactly_once: "Exactly once",
  read_committed: "Read committed",
  read_uncommitted: "Read uncommitted",
  lru: "LRU",
  lfu: "LFU",
  lww: "Last write wins",
  hlc: "Hybrid logical clock",
  l4: "L4",
  h100: "H100",
  sfu: "SFU",
  mobile4g: "Mobile 4G",
  mobile5g: "Mobile 5G",
  iot: "IoT",
  power_of_two: "Power of two choices",
  compareAndSet: "Compare and set",
  readThenWrite: "Read then write",
  jobId: "Job ID",
  small_nn: "Small neural net",
  count_min: "Count-min sketch",
  hyperloglog: "HyperLogLog",
  microvm: "MicroVM",
  timeNode: "Time and node bits",
  blockLease: "Leased blocks",
  aside: "Cache aside",
  through: "Write through",
  back: "Write back",
  short: "Short term",
  long: "Long term",
  vector: "Vector clock",
};

/** Settings and options with a hand-written English name. Each one has a message too. */
export const namedProperties: readonly string[] = Object.keys(names);
export const namedValues: readonly string[] = Object.keys(values);

export function propertyValue(value: string): string {
  return values[value] ?? humanize(value);
}
