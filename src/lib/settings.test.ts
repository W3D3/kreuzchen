import { afterEach, expect, it, vi } from "vitest";
import {
  DEFAULT_RESULT_COLORS,
  SHADE_ALPHA,
  barContrast,
  dotContrast,
  keyMode,
  parseFlag,
  parseKeyMode,
  parseResultColors,
  resultColors,
  resultLegend,
} from "./settings";
import rust from "../../src-tauri/src/report/typeset.rs?raw";

it("on/off settings are on unless turned off", () => {
  expect(parseFlag(null)).toBe(true);
  expect(parseFlag("on")).toBe(true);
  expect(parseFlag("off")).toBe(false);
});

it("result colours keep each valid hex colour and default the rest", () => {
  expect(parseResultColors(null)).toEqual(DEFAULT_RESULT_COLORS);
  expect(parseResultColors("not json")).toEqual(DEFAULT_RESULT_COLORS);
  expect(parseResultColors("42")).toEqual(DEFAULT_RESULT_COLORS);
  expect(parseResultColors(JSON.stringify({ dot: "#00AA00", accent: "red", line: "#12345", row: 7 }))).toEqual({
    ...DEFAULT_RESULT_COLORS,
    dot: "#00aa00",
  });
});

it("markers too close to the middle range in grayscale have low contrast", () => {
  expect(dotContrast(DEFAULT_RESULT_COLORS)).toBeGreaterThan(3);
  // Light grey markers on the light band vanish in a black-and-white print.
  expect(dotContrast({ ...DEFAULT_RESULT_COLORS, dot: "#dddddd" })).toBeLessThan(3);
});

it("result colour defaults match the report's in Rust", () => {
  const constant = (name: string) => rust.match(new RegExp(`const ${name}: \\w+ = ([^;]+);`))?.[1];
  const hex = (name: string) => constant(name)?.replace("0x", "#");
  // `ResultColors::default()` in report.rs takes these constants.
  expect(DEFAULT_RESULT_COLORS).toEqual({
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
  expect(parseResultColors(JSON.stringify(old))).toEqual({ ...old, bar: DEFAULT_RESULT_COLORS.bar });
  const orange = { accent: "#b85a14", dot: "#8f3f0c", line: "#d9822b", over: "#9a3d0c", bar: "#c96f1f", row: "#fbf1e8" };
  expect(parseResultColors(JSON.stringify(orange))).toEqual(orange);
});

it("bars under and over the cut-off need a grayscale difference", () => {
  expect(barContrast(DEFAULT_RESULT_COLORS)).toBeGreaterThanOrEqual(1.5);
  // The app's teal against its orange: distinct hues, nearly the same grey.
  expect(barContrast({ ...DEFAULT_RESULT_COLORS, bar: "#1f6f78" })).toBeLessThan(1.5);
});

it("colours stay under the key 0.8.0 saved them in; the legend is on until switched off", () => {
  const store = new Map<string, string>();
  vi.stubGlobal("localStorage", {
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => store.set(k, v),
    removeItem: (k: string) => store.delete(k),
  });
  try {
    store.set("kreuzchen.pdfColors", JSON.stringify({ ...DEFAULT_RESULT_COLORS, dot: "#00aa00" }));
    expect(resultColors.load()).toEqual({ ...DEFAULT_RESULT_COLORS, dot: "#00aa00" });
    resultColors.save({ ...DEFAULT_RESULT_COLORS, over: "#ff0000" });
    expect(JSON.parse(store.get("kreuzchen.pdfColors")!).over).toBe("#ff0000");
    expect(resultLegend.load()).toBe(true);
    resultLegend.save(false);
    expect(store.get("kreuzchen.resultLegend")).toBe("off");
    expect(resultLegend.load()).toBe(false);
  } finally {
    vi.unstubAllGlobals();
  }
});

afterEach(() => vi.unstubAllGlobals());

it("the key mode is stored and defaults to the questionnaire's keys", () => {
  expect(parseKeyMode(null)).toBe("definition");
  expect(parseKeyMode("garbage")).toBe("definition");
  const store = new Map<string, string>();
  vi.stubGlobal("localStorage", { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => store.set(k, v) });
  expect(keyMode.load()).toBe("definition");
  keyMode.save("numbers");
  expect(keyMode.load()).toBe("numbers");
  keyMode.save("definition");
  expect(keyMode.load()).toBe("definition");
});
