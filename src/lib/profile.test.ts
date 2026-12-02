import { expect, it } from "vitest";
import { axis, bandLevel, middle, num, pos, profile } from "./profile";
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

it("profile takes the scales with a norm table and shades the band that holds the mean", () => {
  const p = profile(grading([sum("A", 12, 62, "mild", true), sum("B", 0, null), sum("C", 3, null)]), srs)!;
  expect(p.rows.map((r) => r.id)).toEqual(["A", "B"]);
  expect(profile(grading([{ ...sum("A", 12, 62), cutoff: 60 } as ResultRow]), srs)!.rows[0].cutoff).toBe(60);
  expect(p.axis).toEqual({ lo: 35, hi: 90, step: 5 });
  // Bands are clipped to the axis; the typical one is shaded instead of mean ± 1 SD.
  expect(p.bands).toEqual([
    { lo: 35, hi: 59, label: "unauffällig" },
    { lo: 60, hi: 65, label: "mild" },
    { lo: 66, hi: 75, label: "moderat" },
    { lo: 76, hi: 90, label: "schwer" },
  ]);
  expect(p.shade).toBe(p.bands[0]);
  expect(p.middle).toEqual([40, 50, 60]);
});

it("without bands or tables the profile shades mean ± 1 SD and spans the middle range", () => {
  const p = profile(grading([sum("A", 2, 55), sum("B", 1, 45)]), null)!;
  expect(p.axis).toEqual({ lo: 40, hi: 60, step: 2 });
  expect(p.shade).toEqual({ lo: 40, hi: 60, label: "" });
  expect(p.bands).toEqual([]);
  expect(profile(grading([sum("A", 2, null)]), null)).toBeNull();
});

it("band shades grow with the distance from the mean's band", () => {
  expect(["unauffällig", "mild", "moderat", "schwer"].map((b) => bandLevel(srs, b))).toEqual([0, 1, 2, 3]);
  const both: Norms = { name: "T", bands: [{ from: 0, label: "niedrig" }, { from: 40, label: "durchschnittlich" }, { from: 61, label: "hoch" }], tables: {} };
  expect(["niedrig", "durchschnittlich", "hoch"].map((b) => bandLevel(both, b))).toEqual([1, 0, 1]);
  // A saved result without its tables falls back to the usual labels.
  expect(bandLevel(null, "moderat")).toBe(2);
  expect(bandLevel(null, "sonstwie")).toBe(-1);
});
