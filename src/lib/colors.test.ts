import { expect, it } from "vitest";
import { SURFACE, applyResultColors, contrast, readable, resultPalette } from "./colors";
import { DEFAULT_PDF_COLORS } from "./settings";

const orange = { accent: "#b85a14", dot: "#8f3f0c", line: "#d9822b", over: "#9a3d0c", bar: "#c96f1f", row: "#fbf1e8" };

it("readable keeps a colour that already contrasts and moves one that does not", () => {
  expect(readable("#1f6f78", ["#ffffff"], 3)).toBe("#1f6f78");
  // Pale yellow on white darkens, dark teal on the dark surface lightens; both until 3:1.
  for (const [c, bg] of [["#ffee99", SURFACE.light], ["#1f6f78", SURFACE.dark]]) {
    const out = readable(c, [bg], 3);
    expect(out).not.toBe(c);
    expect(contrast(out, bg)).toBeGreaterThanOrEqual(3);
  }
});

it("the screen takes the picked colours as they are in light mode when they are readable", () => {
  const p = resultPalette(DEFAULT_PDF_COLORS, "light");
  expect(p["viz-bar"]).toBe(DEFAULT_PDF_COLORS.bar);
  expect(p["viz-over"]).toBe(DEFAULT_PDF_COLORS.over);
  expect(p["viz-dot"]).toBe(DEFAULT_PDF_COLORS.dot);
  expect(resultPalette(orange, "light")["viz-bar"]).toBe(orange.bar);
  expect(p["viz-row"]).toBe(DEFAULT_PDF_COLORS.row);
});

it("every derived colour is readable on its theme's surface, for the defaults and a custom set", () => {
  for (const colors of [DEFAULT_PDF_COLORS, orange, { ...orange, bar: "#fff2cc", dot: "#202020", row: "#333333" }]) {
    for (const theme of ["light", "dark"] as const) {
      const p = resultPalette(colors, theme);
      const surface = SURFACE[theme];
      for (const key of ["viz-bar", "viz-dot", "viz-line", "viz-accent"]) {
        expect(contrast(p[key], surface), `${theme} ${key}`).toBeGreaterThanOrEqual(3);
      }
      expect(contrast(p["viz-over"], surface)).toBeGreaterThanOrEqual(4.5);
      // Text stays readable on the row stripes, even with a dark stripe colour picked.
      expect(contrast(theme === "light" ? "#1d2a2f" : "#e4ecee", p["viz-row"])).toBeGreaterThanOrEqual(4.5);
      // Markers stay visible on the shaded range, band text on its band.
      expect(contrast(p["viz-dot"], p["viz-mid"])).toBeGreaterThanOrEqual(3);
      for (const i of [1, 2, 3]) expect(contrast(p[`band-${i}-fg`], p[`band-${i}`])).toBeGreaterThanOrEqual(4.5);
    }
  }
});

it("applyResultColors sets a light and a dark variant of each variable", () => {
  const set: Record<string, string> = {};
  applyResultColors({ style: { setProperty: (k: string, v: string) => (set[k] = v) } }, orange);
  expect(set["--viz-bar-l"]).toBe(orange.bar);
  expect(set["--viz-bar-d"]).toBe(resultPalette(orange, "dark")["viz-bar"]);
  expect(Object.keys(set)).toHaveLength(2 * Object.keys(resultPalette(orange, "light")).length);
});
