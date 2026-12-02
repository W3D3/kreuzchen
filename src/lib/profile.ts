import type { Grading, NormValue, Norms } from "./types";

/** A score in the engine's copy-text notation: `55`, `3,5`, `3,67`.
 *  Values that round to zero lose their sign; `signDisplay` would do that but throws on older WebKitGTK. */
export const num = (v: number) =>
  v.toLocaleString("de-DE", { maximumFractionDigits: 2, useGrouping: false }).replace(/^-0$/, "0");

/** Norm axis from `lo` to `hi` with a tick every `step`; `axis` in `src-tauri/src/report.rs`. */
export interface Axis { lo: number; hi: number; step: number }

/** The smallest 1-2-5 step that labels the value range with at most 12 ticks; both ends are multiples of it. */
export function axis(values: number[]): Axis | null {
  if (!values.length) return null;
  const [min, max] = [Math.min(...values), Math.max(...values)];
  for (let e = 0; ; e++) {
    for (const s of [1, 2, 5].map((m) => m * 10 ** e)) {
      const [lo, hi] = [Math.floor(min / s) * s, Math.ceil(max / s) * s];
      if ((hi - lo) / s < 12) return { lo, hi, step: s };
    }
  }
}

/** Mean ± 1 SD as `[-s, m, +s]`, for the norm scales whose mean and SD are fixed. */
export function middle(name: string): [number, number, number] | null {
  const fixed: Record<string, [number, number]> = { T: [50, 10], Stanine: [5, 2] };
  const [mean, sd] = fixed[name] ?? [];
  return mean === undefined ? null : [mean - sd, mean, mean + sd];
}

/** Centre of value `v`'s cell on the axis, in percent of its width. */
export function pos(a: Axis, v: number): number {
  const c = Math.min(Math.max(v, a.lo), a.hi);
  return ((c - a.lo + 0.5) / (a.hi - a.lo + 1)) * 100;
}

/** A value range on the axis, both ends inclusive. */
export interface Zone { lo: number; hi: number; label: string }

export interface ProfileRow { id: string; label: string; value: number; cutoff: number | null; over: boolean; norm: NormValue | null }

export interface Profile {
  name: string;
  rows: ProfileRow[];
  axis: Axis;
  middle: [number, number, number] | null;
  /** The shaded typical range: the band that holds the mean, or else mean ± 1 SD. */
  shade: Zone | null;
  /** The norm bands on the axis, labelled above it. */
  bands: Zone[];
}

/** The normed rows as a profile, as the PDF draws it (`Profile::new` in `report.rs`). */
export function profile(g: Grading, norms: Norms | null): Profile | null {
  const rows: ProfileRow[] = [];
  for (const r of g.rows) {
    if (r.kind !== "sum") continue;
    const normed = norms ? r.id in norms.tables : !!r.norm;
    if (normed) rows.push({ id: r.id, label: r.label, value: r.value, cutoff: r.cutoff, over: r.over, norm: r.norm ?? null });
  }
  const name = norms?.name ?? rows.find((r) => r.norm)?.norm?.name;
  if (name === undefined) return null;
  const mid = middle(name);
  const values = rows.flatMap((r) => (r.norm ? [r.norm.value] : []));
  if (norms) values.push(...rows.flatMap((r) => Object.values(norms.tables[r.id] ?? {})));
  else if (mid) values.push(...mid);
  const a = axis(values);
  if (!a) return null;
  const clip = (lo: number, hi: number, label: string): Zone | null =>
    Math.max(lo, a.lo) <= Math.min(hi, a.hi) ? { lo: Math.max(lo, a.lo), hi: Math.min(hi, a.hi), label } : null;
  const raw = norms?.bands ?? [];
  const bands = raw.flatMap((b, i) => clip(b.from, (raw[i + 1]?.from ?? Infinity) - 1, b.label) ?? []);
  const typical = mid ? raw.findLast((b) => mid[1] >= b.from)?.label : undefined;
  const shade = bands.find((b) => b.label === typical) ?? (mid ? clip(mid[0], mid[2], "") : null);
  return { name, rows, axis: a, middle: mid, shade, bands };
}

/** The --band-N shade of a norm band, 0–3: how far it lies from the band that holds the mean.
 *  Without the bands, by the usual severity labels; -1 for an unknown label. */
export function bandLevel(norms: Norms | null, band: string): number {
  const raw = norms?.bands ?? [];
  const i = raw.findIndex((b) => b.label === band);
  if (i < 0) return ["unauffällig", "mild", "moderat", "schwer"].indexOf(band);
  const mean = middle(norms!.name)?.[1];
  const typical = mean === undefined ? 0 : Math.max(raw.findLastIndex((b) => mean >= b.from), 0);
  return Math.min(Math.abs(i - typical), 3);
}
