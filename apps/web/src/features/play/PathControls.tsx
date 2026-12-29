import type { BoardSnapshot, PathControl, PathSelection, PathSpec } from "@cogore/schema";
import { type Translate, translator } from "../../lib/i18n";
import { type PathBuildPolicy, pathName } from "./path-build";
import "./path.css";

const english = translator();
export interface PathPolicy {
  baseline: BoardSnapshot;
  controlMirrors: (
    | { kind: "length"; controlId: string; connectionIds: string[] }
    | { kind: "configuration"; controlId: string; partIds: string[] }
  )[];
  /** Build choices: optional parts and links, permitted links, knobs, setting prices. */
  build?: PathBuildPolicy;
}
export function initialPathSelection(source: PathSpec): PathSelection {
  return {
    controls: source.controls.flatMap((control): PathSelection["controls"] => {
      if (control.kind === "distance") {
        const distance = source.distances.find((row) => row.id === control.distanceId);
        if (!distance || distance.kind !== "literal")
          throw new Error("This distance control needs a fixed starting value.");
        return [{ kind: "distance", controlId: control.id, valueUm: distance.distanceUm }];
      }
      if (control.kind === "profile") {
        const profileId = authoredProfile(source, control);
        if (!profileId) throw new Error("This profile control needs a fixed starting value.");
        return [{ kind: "profile", controlId: control.id, profileId }];
      }
      if (control.kind === "route") {
        const routeId = source.pathSets
          .find((set) => set.id === control.pathSetId)
          ?.bindings.find((binding) => binding.slot === control.slot)?.routeId;
        if (!routeId) throw new Error("This route control needs a fixed starting value.");
        return [{ kind: "route", controlId: control.id, routeId }];
      }
      if (control.kind === "routeFactor") {
        const geometries = control.geometryIds.map((id) =>
          source.geometries.find((row) => row.id === id),
        );
        const first = geometries[0];
        if (
          !first ||
          first.kind !== "surface" ||
          geometries.some(
            (row) => row?.kind !== "surface" || row.routeFactorPpm !== first.routeFactorPpm,
          )
        )
          throw new Error("This route factor needs one fixed starting value.");
        return [{ kind: "routeFactor", controlId: control.id, valuePpm: first.routeFactorPpm }];
      }
      if (control.kind === "microbatches") {
        const value = authoredMicrobatches(source);
        if (value === undefined || value < 1 || value > control.max)
          throw new Error("This micro-batch control needs a fixed starting value.");
        return [{ kind: "microbatches", controlId: control.id, value }];
      }
      return [];
    }),
  };
}
/**
 * The micro-batch count of the level source: the training count, else the count of a
 * pipeline workload. The engine requires both to be equal when both are set.
 */
function authoredMicrobatches(source: PathSpec): number | undefined {
  const training = source.scenario?.training?.microbatches;
  const pipeline = source.workload.kind === "pipeline" ? source.workload.microbatches : undefined;
  if (training !== undefined && pipeline !== undefined && training !== pipeline) return undefined;
  const value = training ?? pipeline;
  return Number.isSafeInteger(value) ? value : undefined;
}
type ProfileControl = Extract<PathControl, { kind: "profile" }>;
/** The profile that the level source gives the target of a profile control. */
function authoredProfile(source: PathSpec, control: ProfileControl): string | undefined {
  const target = control.target;
  if (target.kind === "resource")
    return source.resources.find((row) => row.id === target.resourceId)?.profileId;
  if (target.kind === "gpu") {
    const device = source.nodes.find((row) => row.id === target.nodeId)?.device;
    return device?.kind === "gpu" ? device.profileId : undefined;
  }
  const segment = source.segments.find((row) => target.segmentIds.includes(row.id));
  return segment?.kind === "delay" ? segment.delay.profileId : undefined;
}
export function validPathSelection(source: PathSpec, selection: PathSelection): boolean {
  const expected = initialPathSelection(source);
  if (
    !selection ||
    !Array.isArray(selection.controls) ||
    selection.controls.length !== expected.controls.length
  )
    return false;
  if (selection.controls.some((row) => !row || typeof row !== "object")) return false;
  return expected.controls.every((base) => {
    const rows = selection.controls.filter((row) => row.controlId === base.controlId);
    if (rows.length !== 1) return false;
    const row = rows[0],
      control = source.controls.find((item) => item.id === base.controlId);
    if (row?.kind === "distance" && control?.kind === "distance")
      return (
        Number.isSafeInteger(row.valueUm) &&
        row.valueUm >= control.minUm &&
        row.valueUm <= control.maxUm &&
        (row.valueUm - control.minUm) % control.stepUm === 0
      );
    if (row?.kind === "routeFactor" && control?.kind === "routeFactor")
      return (
        Number.isSafeInteger(row.valuePpm) &&
        row.valuePpm >= control.minPpm &&
        row.valuePpm <= control.maxPpm &&
        (row.valuePpm - control.minPpm) % control.stepPpm === 0
      );
    if (row?.kind === "profile" && control?.kind === "profile")
      return typeof row.profileId === "string" && control.allowedProfileIds.includes(row.profileId);
    if (row?.kind === "route" && control?.kind === "route")
      return typeof row.routeId === "string" && control.allowedRouteIds.includes(row.routeId);
    if (row?.kind === "microbatches" && control?.kind === "microbatches")
      return Number.isSafeInteger(row.value) && row.value >= 1 && row.value <= control.max;
    return false;
  });
}
/** UI projection only. The native checked compiler verifies this complete board again. */
export function pathControlBoard(
  board: BoardSnapshot,
  source: PathSpec,
  policy: PathPolicy,
  selection: PathSelection,
): BoardSnapshot {
  if (!validPathSelection(source, selection))
    throw new Error("Choose a value inside each Path control range.");
  const output = structuredClone(board);
  const mirrored = new Set(
    policy.controlMirrors.flatMap((row) => (row.kind === "length" ? row.connectionIds : [])),
  );
  for (const id of mirrored) {
    const connection = output.connections.find((row) => row.id === id);
    const segment = source.segments.find(
      (row) => row.kind === "wire" && row.boardConnectionId === id,
    );
    const geometry =
      segment?.kind === "wire"
        ? source.geometries.find((row) => row.id === segment.geometryId)
        : undefined;
    if (!connection || geometry?.kind !== "surface")
      throw new Error("This Path control has no supported board length.");
    const distance = source.distances.find((row) => row.id === geometry.distanceId);
    if (distance?.kind !== "literal") throw new Error("This board length needs a fixed distance.");
    let length = distance.distanceUm,
      factor = geometry.routeFactorPpm;
    for (const control of source.controls) {
      const value = selection.controls.find((row) => row.controlId === control.id);
      if (
        control.kind === "distance" &&
        control.distanceId === distance.id &&
        value?.kind === "distance"
      )
        length = value.valueUm;
      if (
        control.kind === "routeFactor" &&
        control.geometryIds.includes(geometry.id) &&
        value?.kind === "routeFactor"
      )
        factor = value.valuePpm;
    }
    const micrometers = (BigInt(length) * BigInt(factor) + 500_000n) / 1_000_000n;
    if (micrometers > BigInt(Number.MAX_SAFE_INTEGER))
      throw new Error("The board length exceeds its exact range.");
    connection.lengthM = Number(micrometers) / 1_000_000;
  }
  // A profile shows on its parts as the configuration with the same last word, for
  // example "hw.nic.400g" as "400g". The native compiler checks the mapped value.
  for (const mirror of policy.controlMirrors) {
    if (mirror.kind !== "configuration") continue;
    const value = selection.controls.find((row) => row.controlId === mirror.controlId);
    if (value?.kind !== "profile") continue;
    const configuration = value.profileId.slice(value.profileId.lastIndexOf(".") + 1);
    for (const part of output.parts)
      if (mirror.partIds.includes(part.id) && typeof part.props.configuration === "string")
        part.props.configuration = configuration;
  }
  return output;
}
/**
 * The board with the setting of each mirrored part set from the profile choice, so that
 * the board and its inspector show the chosen setting. Null when nothing changes.
 */
export function mirroredBoard(
  board: BoardSnapshot,
  source: PathSpec,
  policy: PathPolicy,
  selection: PathSelection,
): BoardSnapshot | null {
  if (!validPathSelection(source, selection)) return null;
  let changed = false;
  const parts = board.parts.map((part) => {
    for (const mirror of policy.controlMirrors) {
      if (mirror.kind !== "configuration" || !mirror.partIds.includes(part.id)) continue;
      const value = selection.controls.find((row) => row.controlId === mirror.controlId);
      if (value?.kind !== "profile" || typeof part.props.configuration !== "string") continue;
      const configuration = value.profileId.slice(value.profileId.lastIndexOf(".") + 1);
      if (part.props.configuration === configuration) continue;
      changed = true;
      return { ...part, props: { ...part.props, configuration } };
    }
    return part;
  });
  return changed ? { ...board, parts } : null;
}

/**
 * The selection after a player changes the setting of a mirrored part on the board (in
 * the inspector, or with undo): the profile with the same last word. The same object
 * when the board agrees with the selection or names no allowed profile.
 */
export function selectionFromBoard(
  board: BoardSnapshot,
  source: PathSpec,
  policy: PathPolicy,
  selection: PathSelection,
): PathSelection {
  let controls = selection.controls;
  for (const mirror of policy.controlMirrors) {
    if (mirror.kind !== "configuration") continue;
    const control = source.controls.find((row) => row.id === mirror.controlId);
    const at = controls.findIndex((row) => row.controlId === mirror.controlId);
    const current = controls[at];
    if (control?.kind !== "profile" || current?.kind !== "profile") continue;
    const part = board.parts.find((row) => mirror.partIds.includes(row.id));
    const configuration = part?.props.configuration;
    if (typeof configuration !== "string") continue;
    if (current.profileId.endsWith(`.${configuration}`)) continue;
    const profileId = control.allowedProfileIds.find((id) => id.endsWith(`.${configuration}`));
    if (!profileId) continue;
    controls = controls.map((row, index) =>
      index === at ? { kind: "profile", controlId: control.id, profileId } : row,
    );
  }
  return controls === selection.controls ? selection : { controls };
}
function exactControlValue(text: string, digits: number): number {
  if (text.length > 64 || !/^\d+(?:\.\d*)?$/.test(text)) return Number.NaN;
  const [whole, rawFraction = ""] = text.split(".");
  const fraction = rawFraction.replace(/0+$/, "");
  if (fraction.length > digits) return Number.NaN;
  const integer =
    BigInt(whole ?? "0") * 10n ** BigInt(digits) + BigInt(fraction.padEnd(digits, "0") || "0");
  return integer <= BigInt(Number.MAX_SAFE_INTEGER) ? Number(integer) : Number.NaN;
}
export function PathControls({
  source,
  selection,
  change,
  disabled,
  names,
  t = english,
}: {
  source: PathSpec;
  selection: PathSelection;
  change(value: PathSelection): void;
  disabled: boolean;
  /** Names of profiles and routes from the level text (`options`). */
  names?: Readonly<Record<string, string>> | null;
  /** Text from the message catalog. English when the page passes none. */
  t?: Translate;
}) {
  return (
    <fieldset className="path-controls" disabled={disabled}>
      <legend className="sr-only">{t("play.pathSettings")}</legend>
      {selection.controls.map((value, index) => {
        const control = source.controls.find((row) => row.id === value.controlId);
        if (control?.kind === "profile" || control?.kind === "route") {
          const profile = control.kind === "profile";
          const choices = profile ? control.allowedProfileIds : control.allowedRouteIds;
          const current =
            value.kind === "profile"
              ? value.profileId
              : value.kind === "route"
                ? value.routeId
                : "";
          return (
            <fieldset className="path-choice" key={control.id}>
              <legend>
                {names?.[control.id] ??
                  (profile
                    ? t("play.path.profile")
                    : t("play.path.route", { slot: pathName(control.slot, names) }))}
              </legend>
              {choices.map((id) => (
                <label className="path-option" key={id}>
                  <input
                    type="radio"
                    name={`path-${control.id}`}
                    value={id}
                    checked={current === id}
                    onChange={() => {
                      const controls = [...selection.controls];
                      controls[index] = profile
                        ? { kind: "profile", controlId: control.id, profileId: id }
                        : { kind: "route", controlId: control.id, routeId: id };
                      change({ controls });
                    }}
                  />
                  <span>{pathName(id, names)}</span>
                </label>
              ))}
            </fieldset>
          );
        }
        if (control?.kind === "microbatches") {
          const id = `path-${control.id}`;
          const current = value.kind === "microbatches" ? value.value : Number.NaN;
          const label = names?.[control.id] ?? t("play.path.microbatches");
          const set = (number: number) => {
            const controls = [...selection.controls];
            controls[index] = { kind: "microbatches", controlId: control.id, value: number };
            change({ controls });
          };
          return (
            <div className="path-control" key={control.id}>
              <label htmlFor={id}>{label}</label>
              <output className="path-value tabular" htmlFor={id}>
                {Number.isFinite(current) ? current.toLocaleString("en") : t("play.pathCheck")}
              </output>
              <input
                id={id}
                type="range"
                min={1}
                max={control.max}
                step={1}
                value={Number.isFinite(current) ? current : 1}
                onChange={(event) => set(Number(event.target.value))}
              />
              <input
                className="path-number"
                type="number"
                inputMode="numeric"
                enterKeyHint="done"
                aria-label={label}
                min={1}
                max={control.max}
                step={1}
                value={Number.isFinite(current) ? current : ""}
                onChange={(event) => set(exactControlValue(event.target.value, 0))}
              />
            </div>
          );
        }
        if (!control || (control.kind !== "distance" && control.kind !== "routeFactor"))
          return null;
        const distance = control.kind === "distance",
          scale = distance ? 1_000_000_000 : 1_000_000;
        const current =
          value.kind === "distance"
            ? value.valueUm
            : value.kind === "routeFactor"
              ? value.valuePpm
              : Number.NaN;
        const min = control.kind === "distance" ? control.minUm : control.minPpm,
          max = control.kind === "distance" ? control.maxUm : control.maxPpm,
          step = control.kind === "distance" ? control.stepUm : control.stepPpm;
        const label = distance ? t("play.pathDistance") : t("play.pathFactor");
        const id = `path-${control.id}`;
        const set = (number: number) => {
          const controls = [...selection.controls];
          controls[index] = distance
            ? { kind: "distance", controlId: control.id, valueUm: number }
            : { kind: "routeFactor", controlId: control.id, valuePpm: number };
          change({ controls });
        };
        const shown = Number.isFinite(current) ? current / scale : Number.NaN;
        return (
          <div className="path-control" key={control.id}>
            <label htmlFor={id}>{label}</label>
            <output className="path-value tabular" htmlFor={id}>
              {Number.isFinite(shown)
                ? distance
                  ? `${shown.toLocaleString("en", { maximumFractionDigits: 0 })} km`
                  : `${shown.toLocaleString("en", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}x`
                : t("play.pathCheck")}
            </output>
            <input
              id={id}
              type="range"
              min={min}
              max={max}
              step={step}
              value={Number.isFinite(current) ? current : min}
              aria-valuetext={Number.isFinite(shown) ? `${shown} ${distance ? "km" : ""}` : ""}
              onChange={(event) => set(Number(event.target.value))}
            />
            <input
              className="path-number"
              type="number"
              inputMode="decimal"
              enterKeyHint="done"
              aria-label={distance ? t("play.pathDistanceKm") : label}
              min={min / scale}
              max={max / scale}
              step={step / scale}
              value={Number.isFinite(current) ? current / scale : ""}
              onChange={(event) => set(exactControlValue(event.target.value, distance ? 9 : 6))}
            />
          </div>
        );
      })}
    </fieldset>
  );
}
