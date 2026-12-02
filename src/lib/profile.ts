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
  // Table ends far from the mean (SRS-2: T 0–96) would squeeze the bands; the scores stay on the axis.
  const near = (v: number) => !mid || (v >= mid[1] - 3 * (mid[1] - mid[0]) && v <= mid[1] + 4 * (mid[1] - mid[0]));
  if (norms) values.push(...rows.flatMap((r) => Object.values(norms.tables[r.id] ?? {})).filter(near));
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

/** Where the band names go, given each zone's `l`eft and `r`ight end and the name's `w`idth. A name
 *  that fits its zone is centred in it; the others are `lifted` to a row above, each centred over
 *  its zone as far as its lifted neighbours and the axis ends `lo`..`hi` allow, with a leader down
 *  to the zone. None is cut. `place` in `src-tauri/src/report.rs`. */
export function placeLabels(zones: { l: number; r: number; w: number }[], lo: number, hi: number): { x: number; lifted: boolean }[] {
  const GAP = 6;
  const out = zones.map((z) => ({ x: (z.l + z.r - z.w) / 2, lifted: z.w > z.r - z.l - 2 }));
  const lifted = zones.flatMap((_, i) => (out[i].lifted ? [i] : []));
  let edge = lo;
  for (const i of lifted) {
    out[i].x = Math.max(out[i].x, edge);
    edge = out[i].x + zones[i].w + GAP;
  }
  edge = hi;
  for (const i of lifted.reverse()) {
    out[i].x = Math.min(out[i].x, edge - zones[i].w);
    edge = out[i].x - GAP;
  }
  return out;
}

/** A legend line and the sample drawn before it; `Symbol` in `src-tauri/src/report.rs`. */
export interface LegendLine { symbol: "axis" | "shade" | "bands" | "ring" | "bar"; text: string }

export const BAR_LEGEND: LegendLine = { symbol: "bar", text: "Balken: Rohwert im Verhältnis zum Cut-off (senkrechter Strich)" };

/** The legend lines that apply to profile `p`, as the PDF's (`Profile::legend`). */
export function legend(p: Profile): LegendLine[] {
  const axis = p.middle
    ? `Achse: ${p.name}-Werte (Mittelwert m = ${p.middle[1]}, Standardabweichung s = ${p.middle[1] - p.middle[0]})`
    : `Achse: ${p.name}-Werte`;
  const lines: LegendLine[] = [{ symbol: "axis", text: axis }];
  if (p.shade) {
    const range = p.shade.label ? `Normbereich „${p.shade.label}“` : "-s bis +s";
    lines.push({ symbol: "shade", text: `Schattiert: typischer Bereich (${range})` });
  }
  if (p.bands.length > 1) {
    lines.push({ symbol: "bands", text: `Gestrichelt: Grenzen der Normbereiche (${p.bands.map((b) => b.label).join(", ")})` });
  }
  if (p.rows.some((r) => r.over && r.norm)) lines.push({ symbol: "ring", text: "Ring: über dem Cut-off" });
  return lines;
}
