import type { Area, Structure } from "./api";

// spec: REQ-WEB-0015
/** A share as a percent; a whole of nothing is whole, as in `oxispec coverage`. */
export function percent(part: number, whole: number): number {
  if (whole === 0) return 100;
  return Math.floor((part * 1000) / whole) / 10;
}

export interface Totals {
  requirements: number;
  implemented: number;
  scenarios: number;
  verified: number;
}

/** What the areas add up to. */
export function totals(areas: Area[]): Totals {
  const sum: Totals = { requirements: 0, implemented: 0, scenarios: 0, verified: 0 };
  for (const a of areas) {
    sum.requirements += a.requirements;
    sum.implemented += a.implemented;
    sum.scenarios += a.scenarios;
    sum.verified += a.verified;
  }
  return sum;
}

/** The areas with a gap first (the least covered above), then the rest in the order they came. */
export function gapsFirst(areas: Area[]): Area[] {
  const covered = (a: Area) => percent(a.implemented + a.verified, a.requirements + a.scenarios);
  const gaps = areas.filter((a) => covered(a) < 100).sort((a, b) => covered(a) - covered(b));
  return [...gaps, ...areas.filter((a) => covered(a) >= 100)];
}

/** The counts of the types of documents, the largest first and then by name. */
export function typeCounts(structure: Structure): [string, number][] {
  return Object.entries(structure.types).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}

/** How many documents have each status, over all types. */
export function statusCounts(structure: Structure): [string, number][] {
  const sum = new Map<string, number>();
  for (const byStatus of Object.values(structure.statuses)) {
    for (const [status, count] of Object.entries(byStatus)) sum.set(status, (sum.get(status) ?? 0) + count);
  }
  return [...sum.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}
