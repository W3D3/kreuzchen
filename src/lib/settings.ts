import { contrast, mix } from "./colors";
import type { PdfColors } from "./types";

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

const PDF_COLORS = "kreuzchen.pdfColors";

/** The result colours' defaults, the app's light theme; `Colors::default()` in `src-tauri/src/report.rs`. */
export const DEFAULT_PDF_COLORS: PdfColors = {
  accent: "#1f6f78",
  dot: "#b42318",
  line: "#5f6f75",
  over: "#b4531a",
  bar: "#4a9aa3",
  row: "#ebeff0",
};

/** Stored colours, each `#rrggbb` or its default. */
export function parsePdfColors(raw: string | null): PdfColors {
  let stored: Record<string, unknown> = {};
  try {
    stored = Object(JSON.parse(raw ?? "{}"));
  } catch {
    // Unreadable: the defaults.
  }
  const pick = (key: keyof PdfColors) => {
    const v = stored[key];
    return typeof v === "string" && /^#[0-9a-f]{6}$/i.test(v) ? v.toLowerCase() : DEFAULT_PDF_COLORS[key];
  };
  return { accent: pick("accent"), dot: pick("dot"), line: pick("line"), over: pick("over"), bar: pick("bar"), row: pick("row") };
}

/** The PDF colours in localStorage; saving `null` goes back to the defaults. */
export const pdfColors = {
  load(): PdfColors {
    try {
      return parsePdfColors(localStorage.getItem(PDF_COLORS));
    } catch {
      return DEFAULT_PDF_COLORS;
    }
  },
  save(colors: PdfColors | null) {
    try {
      if (colors) localStorage.setItem(PDF_COLORS, JSON.stringify(colors));
      else localStorage.removeItem(PDF_COLORS);
    } catch {
      // Storage unavailable: the choice applies until the app closes.
    }
  },
};

/** Fill opacity of the typical range and bar tracks, `SHADE_ALPHA` in `src-tauri/src/report/typeset.rs`. */
export const SHADE_ALPHA = 0.16;

/** WCAG contrast of the profile markers against the shaded middle range, on a white and a striped
 *  row; luminance alone, so it is what stays of them in grayscale. */
export function dotContrast(c: PdfColors): number {
  return Math.min(
    ...["#ffffff", c.row].map((bg) => {
      const band = mix(bg, c.accent, SHADE_ALPHA);
      return contrast(c.dot, band);
    }),
  );
}

/** Contrast of a bar under its cut-off against one over it, luminance alone: what tells them apart
 *  in a grayscale print and for colour-blind readers, besides the icon and the wording. */
export const barContrast = (c: PdfColors) => contrast(c.bar, c.over);
