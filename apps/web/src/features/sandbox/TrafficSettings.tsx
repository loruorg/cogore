// biome-ignore-all lint/suspicious/noArrayIndexKey: These ordered form rows are fully controlled; their editable names cannot be stable keys.
import { type BoardModel, LOCAL, roots, simulationSnapshot } from "@cogore/board";
import type { Curve, Metric, TrafficClass } from "@cogore/schema";
import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { type MessageKey, type Translate, useMessages } from "../../lib/i18n";
import { metricName } from "../../lib/metrics";
import { partTitle } from "../../lib/part-text";
import {
  defaultSettings,
  parseSettings,
  type SandboxSettings,
  savedSettings,
  trafficClass,
} from "./settings";

function NumberField({
  label,
  value,
  onChange,
  optional = false,
  min = 0,
  max,
  integer = false,
  noLimit,
}: {
  label: string;
  value: number | null;
  onChange: (value: number | null) => void;
  optional?: boolean;
  min?: number;
  max?: number;
  integer?: boolean;
  /** The placeholder of an optional field. */
  noLimit?: string;
}) {
  return (
    <label>
      {label}
      <input
        type="number"
        inputMode={min < 0 ? undefined : integer ? "numeric" : "decimal"}
        enterKeyHint="done"
        min={min}
        max={max}
        step={integer ? 1 : "any"}
        required={!optional}
        value={value !== null && Number.isFinite(value) ? value : ""}
        placeholder={optional ? noLimit : undefined}
        onChange={(e) => onChange(e.target.value === "" ? null : e.target.valueAsNumber)}
      />
    </label>
  );
}
function Fields({
  value,
  label,
  change,
  children,
}: {
  value: object;
  label: (key: string) => string;
  change: (key: string, value: number) => void;
  children?: ReactNode;
}) {
  return (
    <div className="sandbox-fields">
      {Object.entries(value)
        .filter(([, v]) => typeof v === "number")
        .map(([key, v]) => (
          <NumberField
            key={key}
            label={label(key)}
            value={v}
            onChange={(n) => change(key, n ?? Number.NaN)}
          />
        ))}
      {children}
    </div>
  );
}
const metrics: Metric[] = [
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
/** Field labels of the optional groups and host limits, by field name. */
const fieldKeys: Record<string, MessageKey> = {
  count: "sandbox.field.count",
  zipf: "sandbox.field.zipf",
  variantsPerKey: "sandbox.field.variantsPerKey",
  missingRatio: "sandbox.field.missingRatio",
  rows: "sandbox.field.rows",
  resultRows: "sandbox.field.resultRows",
  terms: "sandbox.field.terms",
  initialCount: "sandbox.field.initialCount",
  durationSeconds: "sandbox.field.durationSeconds",
  poisonRatio: "sandbox.field.poisonRatio",
  delaySeconds: "sandbox.field.delaySeconds",
  totalSeconds: "sandbox.field.totalSeconds",
  rawSeconds: "sandbox.field.rawSeconds",
  aggregateSeconds: "sandbox.field.aggregateSeconds",
  vcpu: "sandbox.field.vcpu",
  ramGb: "sandbox.field.ramGb",
  diskGb: "sandbox.field.diskGb",
  nicMbps: "sandbox.field.nicMbps",
};
const fieldLabel = (t: Translate) => (key: string) => {
  const found = fieldKeys[key];
  return found ? t(found) : metricName(key);
};
const optionalDefaults = {
  keys: { count: 10000, zipf: 1, variantsPerKey: 1, missingRatio: 0 },
  query: { kind: "point" as const, rows: 10000, resultRows: 1, terms: 1 },
  retention: { totalSeconds: 86400, rawSeconds: 3600, aggregateSeconds: 60 },
  jobs: { initialCount: 0, durationSeconds: 1, poisonRatio: 0, delaySeconds: 0 },
};
const curveNames: Record<Curve, MessageKey> = {
  flat: "sandbox.curve.flat",
  spike: "sandbox.curve.spike",
  ramp: "sandbox.curve.ramp",
  step: "sandbox.curve.step",
  sine: "sandbox.curve.sine",
  points: "sandbox.curve.points",
};
const queryNames: Record<NonNullable<TrafficClass["query"]>["kind"], MessageKey> = {
  point: "sandbox.query.point",
  json_path: "sandbox.query.jsonPath",
  full_text: "sandbox.query.fullText",
  nearby: "sandbox.query.nearby",
  history: "sandbox.query.history",
};
const cpuNames = {
  shared: "sandbox.cpu.shared",
  dedicated: "sandbox.cpu.dedicated",
  gpu: "sandbox.cpu.gpu",
} as const satisfies Record<string, MessageKey>;
const groupLabels = {
  keys: "sandbox.group.keys",
  query: "sandbox.group.query",
  retention: "sandbox.group.retention",
  jobs: "sandbox.group.jobs",
} as const satisfies Record<string, MessageKey>;

export function SandboxSettingsPanel({
  model,
  close,
  applied,
  disabled,
  sizeControl,
}: {
  model: BoardModel;
  close: () => void;
  applied: () => void;
  disabled: boolean;
  sizeControl: ReactNode;
}) {
  const { t } = useMessages();
  const label = fieldLabel(t);
  const noLimit = t("sandbox.noLimit");
  const panel = useRef<HTMLElement>(null);
  const actions = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const element = panel.current;
    const footer = actions.current;
    if (!element || !footer) return;
    let frame = 0;
    const reveal = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        const active = document.activeElement;
        if (!(active instanceof HTMLElement) || !element.contains(active)) return;
        if (!active.matches("input, select, textarea")) return;
        const field = active.closest("label") ?? active;
        const box = field.getBoundingClientRect();
        const top = element.getBoundingClientRect().top + 16;
        const bottom = footer.getBoundingClientRect().top - 16;
        if (box.bottom > bottom) element.scrollTop += box.bottom - bottom;
        else if (box.top < top) element.scrollTop -= top - box.top;
      });
    };
    const observer = new ResizeObserver(reveal);
    observer.observe(element);
    observer.observe(footer);
    element.addEventListener("focusin", reveal);
    element.querySelector("input")?.focus();
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      element.removeEventListener("focusin", reveal);
    };
  }, []);
  const [error, setError] = useState("");
  const errorMessage = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (error) errorMessage.current?.focus();
  }, [error]);
  const [settings, setSettings] = useState<SandboxSettings>(() => {
    try {
      return savedSettings(model);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : t("sandbox.settingsUnreadable"));
      return defaultSettings(model);
    }
  });
  const [regionInput, setRegionInput] = useState(() => settings.limits.regions.join(", "));
  const [original, setOriginal] = useState(() =>
    JSON.stringify(roots(model.doc).meta.get("sandbox")),
  );
  const [remoteChanged, setRemoteChanged] = useState(false);
  useEffect(() => {
    const meta = roots(model.doc).meta;
    const changed = () => setRemoteChanged(JSON.stringify(meta.get("sandbox")) !== original);
    changed();
    meta.observe(changed);
    return () => meta.unobserve(changed);
  }, [model, original]);
  const prefix = useId();
  const snapshot = simulationSnapshot(model.doc);
  const clients = snapshot.parts.filter(
    (part) => model.catalog.get(part.type)?.behaviour === "client",
  );
  // Show part names only. Parts with the same name get a number, not their id.
  const names = new Map<string, string>();
  const seen = new Map<string, number>();
  for (const item of [...snapshot.parts, ...snapshot.zones]) {
    const name = model.scene.nodes.get(item.id)?.label || partTitle(t, item.type);
    const index = (seen.get(name) ?? 0) + 1;
    seen.set(name, index);
    names.set(item.id, index === 1 ? name : `${name} ${index}`);
  }
  const nameOf = (id: string) => names.get(id) ?? t("sandbox.part");
  const patch = (change: Partial<SandboxSettings>) => setSettings((s) => ({ ...s, ...change }));
  const traffic = settings.traffic;
  const limits = settings.limits;
  const changeClass = (index: number, change: Partial<TrafficClass>) => {
    const old = traffic.classes[index];
    patch({
      targets: change.id
        ? settings.targets.map((target) =>
            target.class === old?.id ? { ...target, class: change.id ?? null } : target,
          )
        : settings.targets,
      traffic: {
        ...traffic,
        primaryClass:
          change.id && traffic.primaryClass === old?.id ? change.id : traffic.primaryClass,
        classes: traffic.classes.map((item, i) => (i === index ? { ...item, ...change } : item)),
      },
    });
  };
  return (
    <aside
      ref={panel}
      className="sandbox-panel"
      aria-label={t("sandbox.testSettings")}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.stopPropagation();
          close();
        }
      }}
    >
      <div className="sandbox-panel-heading">
        <h2>{t("sandbox.testSettings")}</h2>
        <div className="sandbox-panel-controls">
          {sizeControl}
          <button
            type="button"
            className="btn btn-text sandbox-close"
            aria-label={t("sandbox.closeSettings")}
            onClick={close}
          >
            <Icon name="close" />
          </button>
        </div>
      </div>
      <p>{t("sandbox.settingsHelp")}</p>
      {remoteChanged && <p role="status">{t("sandbox.otherTab")}</p>}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (disabled || model.readOnly.peek()) return;
          try {
            if (JSON.stringify(roots(model.doc).meta.get("sandbox")) !== original)
              throw new Error(t("sandbox.otherTab"));
            const valid = parseSettings(
              {
                ...settings,
                limits: {
                  ...settings.limits,
                  regions: regionInput
                    .split(",")
                    .map((value) => value.trim())
                    .filter(Boolean),
                },
              },
              model,
            );
            model.doc.transact(() => roots(model.doc).meta.set("sandbox", valid), LOCAL);
            applied();
          } catch (cause) {
            setError(cause instanceof Error ? cause.message : t("sandbox.checkSettings"));
          }
        }}
      >
        <fieldset disabled={disabled}>
          <legend>{t("sandbox.time.legend")}</legend>
          <div className="sandbox-fields">
            <NumberField
              label={t("sandbox.time.length")}
              value={settings.time.ticks}
              min={1}
              max={864000}
              integer
              onChange={(ticks) =>
                patch({ time: { ...settings.time, ticks: ticks ?? Number.NaN } })
              }
            />
            <NumberField
              label={t("sandbox.time.step")}
              value={settings.time.tickSeconds}
              min={0.001}
              max={86400}
              onChange={(tickSeconds) =>
                patch({ time: { ...settings.time, tickSeconds: tickSeconds ?? Number.NaN } })
              }
            />
            <label>
              {t("sandbox.time.seed")}
              <input
                value={settings.seed}
                inputMode="numeric"
                autoComplete="off"
                enterKeyHint="done"
                maxLength={20}
                required
                pattern="(0|[1-9][0-9]{0,19})"
                onChange={(e) => patch({ seed: e.target.value })}
              />
            </label>
          </div>
          <p>
            {Number.isFinite(settings.time.ticks * settings.time.tickSeconds)
              ? t("sandbox.time.summary", {
                  steps: settings.time.ticks.toLocaleString("en"),
                  step: settings.time.tickSeconds.toLocaleString("en"),
                  total: (settings.time.ticks * settings.time.tickSeconds).toLocaleString("en", {
                    maximumFractionDigits: 3,
                  }),
                })
              : t("sandbox.time.enter")}
          </p>
        </fieldset>
        <fieldset disabled={disabled}>
          <legend>{t("sandbox.traffic")}</legend>
          {!clients.length && <p>{t("sandbox.needClient")}</p>}
          {traffic.classes.map((item, index) => (
            <details
              className="sandbox-class"
              key={`${prefix}-${index}`}
              open={traffic.classes.length === 1 || undefined}
            >
              <summary>{item.id || t("sandbox.trafficNumber", { number: index + 1 })}</summary>
              <div className="sandbox-fields">
                <label>
                  {t("sandbox.trafficName")}
                  <input
                    required
                    autoComplete="off"
                    autoCapitalize="none"
                    autoCorrect="off"
                    spellCheck={false}
                    enterKeyHint="done"
                    value={item.id}
                    onChange={(e) => changeClass(index, { id: e.target.value })}
                  />
                </label>
                <label>
                  {t("sandbox.sourceClient")}
                  <select
                    required
                    value={item.from}
                    onChange={(e) => changeClass(index, { from: e.target.value })}
                  >
                    <option value="">{t("sandbox.selectClient")}</option>
                    {clients.map((part) => (
                      <option key={part.id} value={part.id}>
                        {nameOf(part.id)}
                      </option>
                    ))}
                  </select>
                </label>
                <NumberField
                  label={t("sandbox.rate")}
                  value={item.rate.base}
                  onChange={(base) =>
                    changeClass(index, { rate: { ...item.rate, base: base ?? Number.NaN } })
                  }
                />
                <label>
                  {t("sandbox.curve")}
                  <select
                    value={item.rate.curve}
                    onChange={(e) =>
                      changeClass(index, {
                        rate: {
                          ...item.rate,
                          curve: e.target.value as Curve,
                          factor: item.rate.factor ?? 3,
                          spikeAt: item.rate.spikeAt ?? 10,
                          duration: item.rate.duration ?? 10,
                        },
                      })
                    }
                  >
                    {(Object.keys(curveNames) as Curve[]).map((curve) => (
                      <option key={curve} value={curve}>
                        {t(curveNames[curve])}
                      </option>
                    ))}
                  </select>
                </label>
                {!["flat", "points"].includes(item.rate.curve) && (
                  <>
                    <NumberField
                      label={t("sandbox.curveStart")}
                      value={item.rate.spikeAt}
                      onChange={(spikeAt) =>
                        changeClass(index, { rate: { ...item.rate, spikeAt } })
                      }
                    />
                    <NumberField
                      label={t("sandbox.curveFactor")}
                      value={item.rate.factor}
                      onChange={(factor) => changeClass(index, { rate: { ...item.rate, factor } })}
                    />
                    <NumberField
                      label={t("sandbox.curveDuration")}
                      min={0.001}
                      value={item.rate.duration}
                      onChange={(duration) =>
                        changeClass(index, { rate: { ...item.rate, duration } })
                      }
                    />
                  </>
                )}
                <NumberField
                  label={t("sandbox.requestSize")}
                  value={item.reqBytes}
                  max={1e12}
                  integer
                  onChange={(v) => changeClass(index, { reqBytes: v ?? Number.NaN })}
                />
                <NumberField
                  label={t("sandbox.responseSize")}
                  value={item.respBytes}
                  max={1e12}
                  integer
                  onChange={(v) => changeClass(index, { respBytes: v ?? Number.NaN })}
                />
                <NumberField
                  label={t("sandbox.readRatio")}
                  value={item.readRatio}
                  max={1}
                  onChange={(v) => changeClass(index, { readRatio: v ?? Number.NaN })}
                />
                <NumberField
                  label={t("sandbox.priority")}
                  value={item.priority}
                  integer
                  max={255}
                  onChange={(v) => changeClass(index, { priority: v ?? Number.NaN })}
                />
              </div>
              {item.rate.curve === "points" && (
                <div className="sandbox-points">
                  {item.rate.points.map((point, i) => (
                    <div className="sandbox-fields" key={`${prefix}-point-${i}`}>
                      <NumberField
                        label={t("sandbox.pointTime", { number: i + 1 })}
                        value={point.at}
                        onChange={(at) =>
                          changeClass(index, {
                            rate: {
                              ...item.rate,
                              points: item.rate.points.map((p, j) =>
                                j === i ? { ...p, at: at ?? Number.NaN } : p,
                              ),
                            },
                          })
                        }
                      />
                      <NumberField
                        label={t("sandbox.pointRate", { number: i + 1 })}
                        value={point.rate}
                        onChange={(rate) =>
                          changeClass(index, {
                            rate: {
                              ...item.rate,
                              points: item.rate.points.map((p, j) =>
                                j === i ? { ...p, rate: rate ?? Number.NaN } : p,
                              ),
                            },
                          })
                        }
                      />
                      <button
                        type="button"
                        className="btn btn-text"
                        onClick={() =>
                          changeClass(index, {
                            rate: {
                              ...item.rate,
                              points: item.rate.points.filter((_, j) => j !== i),
                            },
                          })
                        }
                      >
                        {t("sandbox.removePoint")}
                      </button>
                    </div>
                  ))}
                  <button
                    type="button"
                    className="btn btn-text"
                    onClick={() =>
                      changeClass(index, {
                        rate: {
                          ...item.rate,
                          points: [
                            ...item.rate.points,
                            { at: (item.rate.points.at(-1)?.at ?? -10) + 10, rate: item.rate.base },
                          ],
                        },
                      })
                    }
                  >
                    <Icon name="plus" />
                    {t("sandbox.addPoint")}
                  </button>
                </div>
              )}
              <label className="sandbox-check">
                <input
                  type="checkbox"
                  checked={item.personalized}
                  onChange={(e) => changeClass(index, { personalized: e.target.checked })}
                />
                {t("sandbox.private")}
              </label>
              <details>
                <summary>{t("sandbox.dataTasks")}</summary>
                <label>
                  {t("sandbox.destinations")}
                  <select
                    multiple
                    size={4}
                    value={item.destinations}
                    onChange={(e) =>
                      changeClass(index, {
                        destinations: Array.from(
                          e.target.selectedOptions,
                          (option) => option.value,
                        ),
                      })
                    }
                  >
                    {snapshot.parts
                      .filter((part) => part.id !== item.from)
                      .map((part) => (
                        <option key={part.id} value={part.id}>
                          {nameOf(part.id)}
                        </option>
                      ))}
                  </select>
                  <small>{t("sandbox.destinationsHelp")}</small>
                </label>
                <button
                  type="button"
                  className="btn btn-text"
                  onClick={() => changeClass(index, { destinations: [] })}
                >
                  {t("sandbox.clearDestinations")}
                </button>
                <label>
                  {t("sandbox.dataset")}
                  <input
                    value={item.dataset ?? ""}
                    autoComplete="off"
                    autoCapitalize="none"
                    autoCorrect="off"
                    spellCheck={false}
                    enterKeyHint="done"
                    maxLength={64}
                    placeholder={t("sandbox.datasetHint")}
                    onChange={(e) => changeClass(index, { dataset: e.target.value || null })}
                  />
                </label>
                {(Object.keys(optionalDefaults) as (keyof typeof optionalDefaults)[]).map((key) => (
                  <section key={key} aria-label={t(groupLabels[key])}>
                    <label className="sandbox-check">
                      <input
                        type="checkbox"
                        checked={item[key] !== null}
                        onChange={(e) =>
                          changeClass(index, {
                            [key]: e.target.checked ? { ...optionalDefaults[key] } : null,
                          })
                        }
                      />
                      {t(groupLabels[key])}
                    </label>
                    {item[key] && (
                      <Fields
                        value={item[key]}
                        label={label}
                        change={(field, value) =>
                          changeClass(index, { [key]: { ...item[key], [field]: value } })
                        }
                      >
                        {key === "query" && item.query && (
                          <label>
                            {t("sandbox.queryKind")}
                            <select
                              value={item.query.kind}
                              onChange={(e) =>
                                changeClass(index, {
                                  query: {
                                    ...(item.query ?? optionalDefaults.query),
                                    kind: e.target.value as NonNullable<
                                      TrafficClass["query"]
                                    >["kind"],
                                  },
                                })
                              }
                            >
                              {(Object.keys(queryNames) as (keyof typeof queryNames)[]).map(
                                (kind) => (
                                  <option key={kind} value={kind}>
                                    {t(queryNames[kind])}
                                  </option>
                                ),
                              )}
                            </select>
                          </label>
                        )}
                      </Fields>
                    )}
                  </section>
                ))}
                <div className="sandbox-fields">
                  <NumberField
                    label={t("sandbox.inputTokens")}
                    value={item.inputTokens}
                    integer
                    onChange={(v) => changeClass(index, { inputTokens: v ?? Number.NaN })}
                  />
                  <NumberField
                    label={t("sandbox.outputTokens")}
                    value={item.outputTokens}
                    integer
                    onChange={(v) => changeClass(index, { outputTokens: v ?? Number.NaN })}
                  />
                </div>
              </details>
              <button
                type="button"
                className="btn btn-text"
                disabled={traffic.classes.length === 1}
                onClick={() => {
                  const classes = traffic.classes.filter((_, i) => i !== index);
                  patch({
                    traffic: {
                      classes,
                      primaryClass:
                        traffic.primaryClass === item.id
                          ? (classes[0]?.id ?? "")
                          : traffic.primaryClass,
                    },
                  });
                }}
              >
                {t("sandbox.removeTraffic")}
              </button>
            </details>
          ))}
          <button
            type="button"
            className="btn btn-text"
            onClick={() => {
              let count = traffic.classes.length + 1;
              while (traffic.classes.some((c) => c.id === `requests-${count}`)) count++;
              patch({
                traffic: {
                  ...traffic,
                  classes: [
                    ...traffic.classes,
                    trafficClass(`requests-${count}`, clients[0]?.id ?? ""),
                  ],
                },
              });
            }}
          >
            <Icon name="plus" />
            {t("sandbox.addTraffic")}
          </button>
          <label>
            {t("sandbox.primaryTraffic")}
            <select
              value={traffic.primaryClass}
              onChange={(e) => patch({ traffic: { ...traffic, primaryClass: e.target.value } })}
            >
              {traffic.classes.map((item, i) => (
                <option key={`${prefix}-primary-${i}`} value={item.id}>
                  {item.id || t("sandbox.unnamed")}
                </option>
              ))}
            </select>
          </label>
        </fieldset>
        <fieldset disabled={disabled}>
          <legend>{t("sandbox.limits")}</legend>
          <p>{t("sandbox.limitsHelp")}</p>
          <div className="sandbox-fields">
            <NumberField
              label={t("sandbox.budget")}
              noLimit={noLimit}
              optional
              value={limits.budgetUsdPerMonth}
              onChange={(budgetUsdPerMonth) => patch({ limits: { ...limits, budgetUsdPerMonth } })}
            />
            <NumberField
              label={t("sandbox.maxParts")}
              noLimit={noLimit}
              optional
              integer
              value={limits.maxParts}
              onChange={(maxParts) => patch({ limits: { ...limits, maxParts } })}
            />
            <NumberField
              label={t("sandbox.maxEdits")}
              noLimit={noLimit}
              optional
              integer
              value={limits.maxEdits}
              onChange={(maxEdits) => patch({ limits: { ...limits, maxEdits } })}
            />
            <label>
              {t("sandbox.managed")}
              <select
                value={
                  limits.managedServices === false
                    ? "no"
                    : limits.managedServices === true
                      ? "yes"
                      : "any"
                }
                onChange={(e) =>
                  patch({
                    limits: {
                      ...limits,
                      managedServices: e.target.value === "any" ? null : e.target.value === "yes",
                    },
                  })
                }
              >
                <option value="any">{noLimit}</option>
                <option value="yes">{t("sandbox.allowed")}</option>
                <option value="no">{t("sandbox.notAllowed")}</option>
              </select>
            </label>
          </div>
          <label>
            {t("sandbox.regions")}
            <input
              value={regionInput}
              autoComplete="off"
              autoCapitalize="none"
              autoCorrect="off"
              spellCheck={false}
              enterKeyHint="done"
              placeholder={t("sandbox.allRegions")}
              onChange={(e) => setRegionInput(e.target.value)}
            />
            <small>{t("sandbox.regionsHelp")}</small>
          </label>
          <details>
            <summary>{t("sandbox.partLimits")}</summary>
            {(["allowedParts", "bannedParts"] as const).map((key) => (
              <label key={key}>
                {key === "allowedParts" ? t("sandbox.limit.allowed") : t("sandbox.limit.banned")}
                <select
                  multiple
                  size={6}
                  value={limits[key]}
                  onChange={(e) =>
                    patch({
                      limits: {
                        ...limits,
                        [key]: Array.from(e.target.selectedOptions, (option) => option.value),
                      },
                    })
                  }
                >
                  {[...model.catalog.values()].map((part) => (
                    <option key={part.id} value={part.id}>
                      {partTitle(t, part.id)}
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  className="btn btn-text"
                  onClick={() => patch({ limits: { ...limits, [key]: [] } })}
                >
                  {key === "allowedParts" ? t("sandbox.allowAll") : t("sandbox.clearBanned")}
                </button>
              </label>
            ))}
          </details>
          <details>
            <summary>{t("sandbox.hostLimits")}</summary>
            <label className="sandbox-check">
              <input
                type="checkbox"
                checked={limits.hosts !== null}
                onChange={(e) =>
                  patch({
                    limits: {
                      ...limits,
                      hosts: e.target.checked
                        ? {
                            fixed: simulationSnapshot(model.doc)
                              .zones.filter((z) => z.type === "zone.host")
                              .map((z) => ({
                                id: z.id,
                                vcpu: Number(z.props.vcpu ?? 2),
                                ramGb: Number(z.props.ramGb ?? 8),
                                diskGb: Number(z.props.diskGb ?? 80),
                                nicMbps: Number(z.props.nicMbps ?? 1000),
                                cpuClass:
                                  z.props.cpuClass === "gpu"
                                    ? "gpu"
                                    : z.props.cpuClass === "dedicated"
                                      ? "dedicated"
                                      : "shared",
                              })),
                            allowNew: false,
                          }
                        : null,
                    },
                  })
                }
              />
              {t("sandbox.fixedHosts")}
            </label>
            {limits.hosts && (
              <>
                <label className="sandbox-check">
                  <input
                    type="checkbox"
                    checked={limits.hosts.allowNew}
                    onChange={(e) =>
                      patch({
                        limits: {
                          ...limits,
                          hosts: { fixed: limits.hosts?.fixed ?? [], allowNew: e.target.checked },
                        },
                      })
                    }
                  />
                  {t("sandbox.newHosts")}
                </label>
                {!limits.hosts.fixed.length && <p>{t("sandbox.noHosts")}</p>}
                {limits.hosts.fixed.map((host, index) => (
                  <div key={host.id}>
                    <h3>{nameOf(host.id)}</h3>
                    <Fields
                      value={host}
                      label={label}
                      change={(key, value) =>
                        patch({
                          limits: {
                            ...limits,
                            hosts: {
                              allowNew: limits.hosts?.allowNew ?? false,
                              fixed: (limits.hosts?.fixed ?? []).map((h, i) =>
                                i === index ? { ...h, [key]: value } : h,
                              ),
                            },
                          },
                        })
                      }
                    >
                      <label>
                        {t("sandbox.cpuClass")}
                        <select
                          value={host.cpuClass}
                          onChange={(e) =>
                            patch({
                              limits: {
                                ...limits,
                                hosts: {
                                  allowNew: limits.hosts?.allowNew ?? false,
                                  fixed: (limits.hosts?.fixed ?? []).map((h, i) =>
                                    i === index
                                      ? { ...h, cpuClass: e.target.value as typeof host.cpuClass }
                                      : h,
                                  ),
                                },
                              },
                            })
                          }
                        >
                          {(Object.keys(cpuNames) as (keyof typeof cpuNames)[]).map((kind) => (
                            <option key={kind} value={kind}>
                              {t(cpuNames[kind])}
                            </option>
                          ))}
                        </select>
                      </label>
                    </Fields>
                  </div>
                ))}
              </>
            )}
          </details>
        </fieldset>
        <fieldset disabled={disabled}>
          <legend>{t("sandbox.targets")}</legend>
          <p>{t("sandbox.targetsHelp")}</p>
          {settings.targets.map((target, index) => (
            <div className="sandbox-target" key={`${prefix}-target-${index}`}>
              <div className="sandbox-fields">
                <label>
                  {t("sandbox.metric")}
                  <select
                    value={target.metric}
                    onChange={(e) =>
                      patch({
                        targets: settings.targets.map((entry, i) =>
                          i === index ? { ...entry, metric: e.target.value as Metric } : entry,
                        ),
                      })
                    }
                  >
                    {metrics.map((metric) => (
                      <option key={metric} value={metric}>
                        {metricName(metric)}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  {t("sandbox.targetTraffic")}
                  <select
                    value={target.class ?? ""}
                    onChange={(e) =>
                      patch({
                        targets: settings.targets.map((entry, i) =>
                          i === index ? { ...entry, class: e.target.value || null } : entry,
                        ),
                      })
                    }
                  >
                    <option value="">{t("sandbox.wholeSystem")}</option>
                    <option value="*">{t("sandbox.eachClass")}</option>
                    {traffic.classes.map((item, i) => (
                      <option key={`${prefix}-target-class-${i}`} value={item.id}>
                        {item.id || t("sandbox.unnamed")}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  {t("sandbox.bound")}
                  <select
                    value={target.min !== null ? "min" : "max"}
                    onChange={(e) =>
                      patch({
                        targets: settings.targets.map((entry, i) =>
                          i === index
                            ? {
                                ...entry,
                                min: e.target.value === "min" ? (entry.max ?? 0) : null,
                                max: e.target.value === "max" ? (entry.min ?? 0) : null,
                              }
                            : entry,
                        ),
                      })
                    }
                  >
                    <option value="max">{t("sandbox.atMost")}</option>
                    <option value="min">{t("sandbox.atLeast")}</option>
                  </select>
                </label>
                <NumberField
                  label={t("sandbox.targetValue")}
                  value={target.min ?? target.max}
                  onChange={(v) =>
                    patch({
                      targets: settings.targets.map((entry, i) =>
                        i === index
                          ? { ...entry, [entry.min !== null ? "min" : "max"]: v ?? Number.NaN }
                          : entry,
                      ),
                    })
                  }
                />
              </div>
              <button
                type="button"
                className="btn btn-text"
                onClick={() => patch({ targets: settings.targets.filter((_, i) => i !== index) })}
              >
                {t("sandbox.removeTarget")}
              </button>
            </div>
          ))}
          <button
            type="button"
            className="btn btn-text"
            onClick={() =>
              patch({
                targets: [...settings.targets, { metric: "p99", class: null, min: null, max: 200 }],
              })
            }
          >
            <Icon name="plus" />
            {t("sandbox.addTarget")}
          </button>
        </fieldset>
        <div ref={actions} className="sandbox-form-actions">
          {error && (
            <p ref={errorMessage} role="alert" tabIndex={-1}>
              {error}
            </p>
          )}
          <div>
            <button type="submit" className="btn btn-primary" disabled={disabled}>
              {t("sandbox.apply")}
            </button>
            <button
              type="button"
              className="btn btn-text"
              disabled={disabled}
              onClick={() => {
                setSettings(defaultSettings(model));
                setRegionInput("");
                setOriginal(JSON.stringify(roots(model.doc).meta.get("sandbox")));
                setError("");
              }}
            >
              {t("sandbox.reset")}
            </button>
          </div>
        </div>
      </form>
    </aside>
  );
}
