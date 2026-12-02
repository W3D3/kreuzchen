import { expect, it } from "vitest";
import { axis, bandLevel, legend, middle, num, placeLabels, pos, profile } from "./profile";
import cases from "../../fixtures/profile.json";
import type { Grading, Norms, ResultRow } from "./types";

it("scores read like the copy text, and a value that rounds to zero has no sign", () => {
  expect([55, 3.5, 3.667, -0.001, -1.5].map(num)).toEqual(["55", "3,5", "3,67", "0", "-1,5"]);
});

it("axis covers the values with round ends and at most 12 ticks, as in the PDF", () => {
  expect(axis([1, 9])).toEqual({ lo: 1, hi: 9, step: 1 });
  expect(axis([25, 80, 31])).toEqual({ lo: 25, hi: 80, step: 5 });
  expect(axis([1, 99])).toEqual({ lo: 0, hi: 100, step: 10 });
  expect(axis([-3, 3])).toEqual({ lo: -3, hi: 3, step: 1 });
  expect(axis([50])).toEqual({ lo: 50, hi: 50, step: 1 });
  expect(axis([])).toBeNull();
});

it("positions sit at the centre of each value's cell and clamp to the axis", () => {
  const a = { lo: 1, hi: 9, step: 1 };
  expect(pos(a, 1)).toBeCloseTo(100 / 18);
  expect(pos(a, 5)).toBeCloseTo(50);
  expect(pos(a, 12)).toBeCloseTo(pos(a, 9));
  expect(middle("Stanine")).toEqual([3, 5, 7]);
  expect(middle("Prozentrang")).toBeNull();
});

const sum = (id: string, value: number, norm: number | null, band: string | null = null, over = false): ResultRow =>
  ({ kind: "sum", id, label: `Skala ${id}`, value, cutoff: null, over, norm: norm === null ? null : { name: "T", value: norm, band } });
const grading = (rows: ResultRow[]): Grading =>
  ({ fields: [], rows, rules: [], caveats: [], verdict: null, missing: 0, missing_items: [] });

const srs: Norms = {
  name: "T",
  bands: [{ from: 0, label: "unauffällig" }, { from: 60, label: "mild" }, { from: 66, label: "moderat" }, { from: 76, label: "schwer" }],
  tables: { A: { 0: 38, 24: 86 }, B: { 0: 38, 24: 86 } },
};

// Shared with `profile_matches_the_shared_fixture` in report.rs: the screen and the PDF agree.
it.each(cases)("profile matches the PDF's: $name", (c) => {
  const p = profile(c.grading as Grading, c.norms as Norms | null)!;
  expect({
    rows: p.rows.map((r) => r.id),
    axis: [p.axis.lo, p.axis.hi, p.axis.step],
    shade: p.shade && [p.shade.lo, p.shade.hi],
    bands: p.bands.map((b) => [b.lo, b.hi, b.label]),
    legend: legend(p).map((l) => [l.symbol, l.text]),
  }).toEqual(c.expect);
});

it("band names that do not fit their zone are lifted whole and kept apart, as in the PDF", () => {
  // SRS-2 bands on a T 0–100 axis: „mild“ and „moderat“ get 15 and 25 units.
  const zones = [{ l: 218, r: 367, w: 40 }, { l: 367, r: 382, w: 16 }, { l: 382, r: 407, w: 30 }, { l: 407, r: 469, w: 26 }];
  const placed = placeLabels(zones, 218, 469);
  expect(placed.map((p) => p.lifted)).toEqual([false, true, true, false]);
  expect(placed[0].x).toBe((218 + 367 - 40) / 2);
  expect(placed[1].x + 16 + 6).toBeLessThanOrEqual(placed[2].x);
  expect(placed[1].x).toBeGreaterThanOrEqual(218);
  expect(placed[2].x + 30).toBeLessThanOrEqual(469);
  // Crowded at the right end: pushed back left, still apart.
  const right = placeLabels([{ l: 400, r: 460, w: 20 }, { l: 460, r: 465, w: 30 }, { l: 465, r: 469, w: 30 }], 218, 469);
  expect(right.map((p) => p.x)).toEqual([420, 469 - 30 - 6 - 30, 469 - 30]);
});

it("profile rows keep the cut-off for display beside the raw score", () => {
  const p = profile(grading([{ ...sum("A", 12, 62), cutoff: 60 } as ResultRow, sum("B", 3, 40)]), null)!;
  expect(p.rows.map((r) => r.cutoff)).toEqual([60, null]);
});

it("band shades grow with the distance from the mean's band", () => {
  expect(["unauffällig", "mild", "moderat", "schwer"].map((b) => bandLevel(srs, b))).toEqual([0, 1, 2, 3]);
  const both: Norms = { name: "T", bands: [{ from: 0, label: "niedrig" }, { from: 40, label: "durchschnittlich" }, { from: 61, label: "hoch" }], tables: {} };
  expect(["niedrig", "durchschnittlich", "hoch"].map((b) => bandLevel(both, b))).toEqual([1, 0, 1]);
  // A saved result without its tables falls back to the usual labels.
  expect(bandLevel(null, "moderat")).toBe(2);
  expect(bandLevel(null, "sonstwie")).toBe(-1);
});
