import { expect, it } from "vitest";
import { SURFACE, applyResultColors, contrast, mix, readable, resultPalette } from "./colors";
import { DEFAULT_RESULT_COLORS, SHADE_ALPHA, previews } from "./settings";

/** `#rrggbbaa` painted on `bg`. */
const over = (bg: string, c: string) => mix(bg, c.slice(0, 7), parseInt(c.slice(7), 16) / 255);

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
  const p = resultPalette(DEFAULT_RESULT_COLORS, "light");
  expect(p["viz-bar"]).toBe(DEFAULT_RESULT_COLORS.bar);
  expect(p["viz-over"]).toBe(DEFAULT_RESULT_COLORS.over);
  expect(p["viz-dot"]).toBe(DEFAULT_RESULT_COLORS.dot);
  expect(resultPalette(orange, "light")["viz-bar"]).toBe(orange.bar);
  expect(p["viz-row"]).toBe(DEFAULT_RESULT_COLORS.row);
});

it("every derived colour is readable on its theme's surface, for the defaults and a custom set", () => {
  for (const colors of [DEFAULT_RESULT_COLORS, orange, { ...orange, bar: "#fff2cc", dot: "#202020", row: "#333333" }]) {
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
      expect(contrast(p["viz-dot"], over(surface, p["viz-shade"]))).toBeGreaterThanOrEqual(3);
      // The verdict of a finding: its words and icon on the box's tint.
      expect(contrast(p["viz-over"], p["viz-over-soft"])).toBeGreaterThanOrEqual(4.5);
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

it("the typical range is translucent, so row stripes show through it as in the PDF", () => {
  for (const theme of ["light", "dark"] as const) {
    const shade = resultPalette(DEFAULT_RESULT_COLORS, theme)["viz-shade"];
    expect(shade).toMatch(/^#[0-9a-f]{8}$/);
    const row = resultPalette(DEFAULT_RESULT_COLORS, theme)["viz-row"];
    expect(over(row, shade)).not.toBe(over(SURFACE[theme], shade));
  }
});

it("the previews show the PDF's colours as picked and the screen's as derived", () => {
  // Too pale for the screen: the screen darkens it, the PDF prints it as picked.
  const pale = { ...orange, bar: "#fff2cc", dot: "#ffd0d0" };
  const [pdf, gray, light, dark] = previews(pale);
  expect([pdf.gray, gray.gray, light.gray, dark.gray]).toEqual([false, true, false, false]);
  expect(pdf.bar).toBe(pale.bar);
  expect(pdf.shade).toBe(pale.accent + Math.round(SHADE_ALPHA * 255).toString(16));
  for (const [look, theme] of [[light, "light"], [dark, "dark"]] as const) {
    const p = resultPalette(pale, theme);
    expect(look.bg).toBe(SURFACE[theme]);
    expect([look.bar, look.dot, look.over, look.shade, look.row]).toEqual([p["viz-bar"], p["viz-dot"], p["viz-over"], p["viz-shade"], p["viz-row"]]);
  }
  expect(light.bar).not.toBe(pale.bar);
});
