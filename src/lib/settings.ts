import { GRID, SURFACE, TEXT, contrast, mix, resultPalette, translucent } from "./colors";
import type { ResultColors } from "./types";

/** On unless explicitly turned off. */
export const parseFlag = (raw: string | null): boolean => raw !== "off";

/** An on/off setting in localStorage, on by default. */
const flag = (key: string) => ({
  load(): boolean {
    try {
      return parseFlag(localStorage.getItem(key));
    } catch {
      return true;
    }
  },
  save(on: boolean) {
    try {
      localStorage.setItem(key, on ? "on" : "off");
    } catch {
      // Storage unavailable: the choice applies until the app closes.
    }
  },
});

export const autoSaveResult = flag("kreuzchen.autoSaveResult");
export const groupSavedByDate = flag("kreuzchen.groupSavedByDate");
/** Legends under the result charts, on screen and in the PDF. */
export const resultLegend = flag("kreuzchen.resultLegend");

/** Named when the colours were PDF-only; kept so stored choices stay. */
export const RESULT_COLORS = "kreuzchen.pdfColors";

/** Which keys pick answers while entering: the questionnaire's own, or the answer's index 1, 2, 3 … (its position, not its points) for every set. */
export type KeyMode = "definition" | "index";

const KEY_MODE = "kreuzchen.keyMode";

export const parseKeyMode = (raw: string | null): KeyMode => (raw === "index" ? "index" : "definition");

export const keyMode = {
  load(): KeyMode {
    try {
      return parseKeyMode(localStorage.getItem(KEY_MODE));
    } catch {
      return "definition";
    }
  },
  save(mode: KeyMode) {
    try {
      localStorage.setItem(KEY_MODE, mode);
    } catch {
      // Storage unavailable: the choice applies until the app closes.
    }
  },
};

/** The result colours' defaults, the app's light theme; `Colors::default()` in `src-tauri/src/report.rs`. */
export const DEFAULT_RESULT_COLORS: ResultColors = {
  accent: "#1f6f78",
  dot: "#b42318",
  line: "#5f6f75",
  over: "#b4531a",
  bar: "#4a9aa3",
  row: "#ebeff0",
};

/** Stored colours, each `#rrggbb` or its default. */
export function parseResultColors(raw: string | null): ResultColors {
  let stored: Record<string, unknown> = {};
  try {
    stored = Object(JSON.parse(raw ?? "{}"));
  } catch {
    // Unreadable: the defaults.
  }
  const pick = (key: keyof ResultColors) => {
    const v = stored[key];
    return typeof v === "string" && /^#[0-9a-f]{6}$/i.test(v) ? v.toLowerCase() : DEFAULT_RESULT_COLORS[key];
  };
  return { accent: pick("accent"), dot: pick("dot"), line: pick("line"), over: pick("over"), bar: pick("bar"), row: pick("row") };
}

/** The result colours in localStorage; saving `null` goes back to the defaults. */
export const resultColors = {
  load(): ResultColors {
    try {
      return parseResultColors(localStorage.getItem(RESULT_COLORS));
    } catch {
      return DEFAULT_RESULT_COLORS;
    }
  },
  save(colors: ResultColors | null) {
    try {
      if (colors) localStorage.setItem(RESULT_COLORS, JSON.stringify(colors));
      else localStorage.removeItem(RESULT_COLORS);
    } catch {
      // Storage unavailable: the choice applies until the app closes.
    }
  },
};

/** Fill opacity of the typical range and bar tracks, `SHADE_ALPHA` in `src-tauri/src/report/typeset.rs`. */
export const SHADE_ALPHA = 0.16;

/** WCAG contrast of the profile markers against the shaded middle range, on a white and a striped
 *  row; luminance alone, so it is what stays of them in grayscale. */
export function dotContrast(c: ResultColors): number {
  return Math.min(
    ...["#ffffff", c.row].map((bg) => {
      const band = mix(bg, c.accent, SHADE_ALPHA);
      return contrast(c.dot, band);
    }),
  );
}

/** Contrast of a bar under its cut-off against one over it, luminance alone: what tells them apart
 *  in a grayscale print and for colour-blind readers, besides the icon and the wording. */
export const barContrast = (c: ResultColors) => contrast(c.bar, c.over);

/** One sample of the result colours in Einstellungen. */
export interface Look {
  name: string;
  gray: boolean;
  bg: string; fg: string; grid: string; row: string;
  /** Translucent fills, as `#rrggbbaa`. */
  shade: string; track: string;
  accent: string; over: string; line: string; dot: string; bar: string;
}

/** What the PDF prints, in colour and in grayscale, then what the screen derives for each theme. */
export function previews(c: ResultColors): Look[] {
  const pdf = {
    bg: "#ffffff", fg: TEXT.light, grid: GRID.light, row: c.row, shade: translucent(c.accent, SHADE_ALPHA), track: translucent(c.bar, SHADE_ALPHA),
    accent: c.accent, over: c.over, line: c.line, dot: c.dot, bar: c.bar,
  };
  const screen = (theme: "light" | "dark") => {
    const p = resultPalette(c, theme);
    return {
      bg: SURFACE[theme], fg: TEXT[theme], grid: GRID[theme], row: p["viz-row"], shade: p["viz-shade"], track: p["viz-track"],
      accent: p["viz-accent"], over: p["viz-over"], line: p["viz-line"], dot: p["viz-dot"], bar: p["viz-bar"],
    };
  };
  return [
    { ...pdf, name: "PDF", gray: false },
    { ...pdf, name: "PDF in Graustufen (Ausdruck)", gray: true },
    { ...screen("light"), name: "Bildschirm, hell", gray: false },
    { ...screen("dark"), name: "Bildschirm, dunkel", gray: false },
  ];
}
