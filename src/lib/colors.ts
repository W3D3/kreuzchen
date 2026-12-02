import type { ResultColors } from "./types";

const channels = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
const toHex = (rgb: number[]) => "#" + rgb.map((v) => Math.round(v * 255).toString(16).padStart(2, "0")).join("");

/** Relative luminance (WCAG) of `#rrggbb`, or of channels in 0–1. */
export function luminance(c: string | number[]): number {
  const [r, g, b] = (typeof c === "string" ? channels(c) : c).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG contrast ratio of two colours. */
export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

/** `share` of `top` over `base`, as an opaque colour: a fill at that opacity. */
export function mix(base: string, top: string, share: number): string {
  const [b, t] = [channels(base), channels(top)];
  return toHex(b.map((v, i) => v + (t[i] - v) * share));
}

/** `c`, lightened on a dark background or darkened on a light one until it reaches `min` against
 *  every background; a user-picked colour stays readable in both themes. */
export function readable(c: string, backgrounds: string[], min: number): string {
  const toward = luminance(backgrounds[0]) < 0.2 ? "#ffffff" : "#000000";
  for (let step = 0; step <= 20; step++) {
    const out = mix(c, toward, step / 20);
    if (backgrounds.every((bg) => contrast(out, bg) >= min)) return out;
  }
  return toward;
}

/** Card surfaces the results are drawn on, `--surface` in `src/app.css`. */
export const SURFACE = { light: "#ffffff", dark: "#1b2428" } as const;

/** Text on the result cards, `--fg` in `src/app.css`. */
export const TEXT = { light: "#1d2a2f", dark: "#e4ecee" } as const;

/** Grid lines, `--line` in `src/app.css`. */
export const GRID = { light: "#d3dbde", dark: "#2d3a3f" } as const;

/** Tint of the shaded typical range and the bar tracks; dark needs more to show at all. */
const TINT = { light: 0.16, dark: 0.3 } as const;

/** Tint of the verdict box behind a finding; light enough that the default „auffällig“ stays as picked. */
const SOFT = { light: 0.07, dark: 0.16 } as const;

/** `#rrggbb` at opacity `alpha`, as `#rrggbbaa`. */
export const translucent = (c: string, alpha: number) => c + Math.round(alpha * 255).toString(16).padStart(2, "0");

/** The result colours for one theme as CSS custom properties (without the leading `--`). Lines
 *  and markers keep ≥ 3:1 and text ≥ 4.5:1 against what they are drawn on (WCAG 1.4.11 / 1.4.3). */
export function resultPalette(c: ResultColors, theme: "light" | "dark"): Record<string, string> {
  const surface = SURFACE[theme];
  const accent = readable(c.accent, [surface], 3);
  const shade = translucent(theme === "light" ? c.accent : accent, TINT[theme]);
  // The typical range on a plain row; translucent, so the row stripes show through as in the PDF.
  const mid = mix(surface, shade.slice(0, 7), TINT[theme]);
  const soft = mix(surface, readable(c.over, [surface], 4.5), SOFT[theme]);
  const over = readable(c.over, [surface, soft], 4.5);
  const vars: Record<string, string> = {
    "viz-accent": readable(c.accent, [surface, mid], 4.5),
    "viz-shade": shade,
    "viz-dot": readable(c.dot, [surface, mid], 3),
    "viz-line": readable(c.line, [surface, mid], 3),
    "viz-over": over,
    "viz-over-soft": soft,
    "viz-bar": readable(c.bar, [surface], 3),
    "viz-track": mix(surface, c.bar, TINT[theme]),
    // Every other table and profile row, as in the PDF; faded until text on it stays ≥ 4.5:1.
    "viz-row": [1, 0.75, 0.5, 0.25, 0]
      .map((share) => mix(surface, c.row, theme === "light" ? share : share * 0.08))
      .find((bg) => contrast(TEXT[theme], bg) >= 4.5)!,
  };
  // Norm bands away from the typical one: ever stronger tints of the „auffällig“ colour.
  [0.14, 0.28, 0.45].forEach((share, i) => {
    const bg = mix(surface, over, share);
    vars[`band-${i + 1}`] = bg;
    vars[`band-${i + 1}-fg`] = readable(c.over, [bg], 4.5);
  });
  return vars;
}

/** Sets the light and the dark result palette on `root`; `src/app.css` picks one by theme. */
export function applyResultColors(root: { style: { setProperty(name: string, value: string): void } }, c: ResultColors) {
  for (const theme of ["light", "dark"] as const) {
    for (const [name, value] of Object.entries(resultPalette(c, theme))) {
      root.style.setProperty(`--${name}-${theme[0]}`, value);
    }
  }
}
