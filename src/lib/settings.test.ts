import { expect, it } from "vitest";
import { DEFAULT_PDF_COLORS, SHADE_ALPHA, barContrast, dotContrast, parseFlag, parsePdfColors } from "./settings";
import rust from "../../src-tauri/src/report/typeset.rs?raw";

it("on/off settings are on unless turned off", () => {
  expect(parseFlag(null)).toBe(true);
  expect(parseFlag("on")).toBe(true);
  expect(parseFlag("off")).toBe(false);
});

it("pdf colours keep each valid hex colour and default the rest", () => {
  expect(parsePdfColors(null)).toEqual(DEFAULT_PDF_COLORS);
  expect(parsePdfColors("not json")).toEqual(DEFAULT_PDF_COLORS);
  expect(parsePdfColors("42")).toEqual(DEFAULT_PDF_COLORS);
  expect(parsePdfColors(JSON.stringify({ dot: "#00AA00", accent: "red", line: "#12345", row: 7 }))).toEqual({
    ...DEFAULT_PDF_COLORS,
    dot: "#00aa00",
  });
});

it("markers too close to the middle range in grayscale have low contrast", () => {
  expect(dotContrast(DEFAULT_PDF_COLORS)).toBeGreaterThan(3);
  // Light grey markers on the light band vanish in a black-and-white print.
  expect(dotContrast({ ...DEFAULT_PDF_COLORS, dot: "#dddddd" })).toBeLessThan(3);
});

it("pdf colour defaults match the report's in Rust", () => {
  const constant = (name: string) => rust.match(new RegExp(`const ${name}: \\w+ = ([^;]+);`))?.[1];
  const hex = (name: string) => constant(name)?.replace("0x", "#");
  // `Colors::default()` in report.rs takes these constants.
  expect(DEFAULT_PDF_COLORS).toEqual({
    accent: hex("ACCENT"),
    dot: hex("DANGER"),
    line: hex("MUTED"),
    over: hex("OVER"),
    bar: hex("BAR"),
    row: hex("ROW"),
  });
  expect(SHADE_ALPHA).toBe(Number(constant("SHADE_ALPHA")));
});

it("colours stored before the bar existed, or picked in orange, keep working", () => {
  // As saved by 0.8.0: five keys, no `bar`.
  const old = { accent: "#123456", dot: "#b42318", line: "#5f6f75", over: "#b4531a", row: "#ebeff0" };
  expect(parsePdfColors(JSON.stringify(old))).toEqual({ ...old, bar: DEFAULT_PDF_COLORS.bar });
  const orange = { accent: "#b85a14", dot: "#8f3f0c", line: "#d9822b", over: "#9a3d0c", bar: "#c96f1f", row: "#fbf1e8" };
  expect(parsePdfColors(JSON.stringify(orange))).toEqual(orange);
});

it("bars under and over the cut-off need a grayscale difference", () => {
  expect(barContrast(DEFAULT_PDF_COLORS)).toBeGreaterThanOrEqual(1.5);
  // The app's teal against its orange: distinct hues, nearly the same grey.
  expect(barContrast({ ...DEFAULT_PDF_COLORS, bar: "#1f6f78" })).toBeLessThan(1.5);
});
