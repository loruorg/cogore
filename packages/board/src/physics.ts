import type { Medium, RegionId } from "@cogore/schema";

export const REGION_IDS = [
  "eu-central",
  "eu-west",
  "us-east",
  "us-west",
  "ap-northeast",
  "ap-southeast",
  "sa-east",
  "au-east",
] as const satisfies readonly RegionId[];

export const LINK_MEDIA = [
  "dac",
  "smf",
  "mmf",
  "hcf",
  "air",
  "vacuum",
] as const satisfies readonly Medium[];

export function assertRegion(props: Readonly<Record<string, unknown>>): void {
  if (!Object.hasOwn(props, "region")) return;
  if (typeof props.region !== "string" || !(REGION_IDS as readonly string[]).includes(props.region))
    throw new TypeError("The part or zone region is invalid.");
}

/** Add only authored physical fields. No default changes an older board. */
export function connectionPhysics(input: { medium?: unknown; lengthM?: unknown }): {
  medium?: Medium;
  lengthM?: number;
} {
  const result: { medium?: Medium; lengthM?: number } = {};
  if (Object.hasOwn(input, "medium")) {
    if (
      typeof input.medium !== "string" ||
      !(LINK_MEDIA as readonly string[]).includes(input.medium)
    )
      throw new TypeError("The link medium is invalid.");
    result.medium = input.medium as Medium;
  }
  if (Object.hasOwn(input, "lengthM")) {
    const length = input.lengthM;
    if (
      typeof length !== "number" ||
      !Number.isFinite(length) ||
      length < 0 ||
      length > 1_000_000_000 ||
      length !== Math.floor(length * 1_000_000 + 0.5) / 1_000_000
    )
      throw new TypeError("Link length must be 0 to 1000000000 m in whole micrometers.");
    result.lengthM = length === 0 ? 0 : length;
  }
  return result;
}
