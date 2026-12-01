/** The header tabs, left to right. */
export type Tab = "list" | "saved" | "definitions" | "registry" | "support" | "settings";

/** The one tab each screen lights up. */
export const TAB_OF = {
  list: "list",
  entry: "list",
  saved: "saved",
  result: "saved",
  definitions: "definitions",
  editor: "definitions",
  registry: "registry",
  support: "support",
  settings: "settings",
} as const satisfies Record<string, Tab>;

/**
 * Whether the header has room for the tab labels; below this the tabs show only their icons.
 * Measured: the five tabs with an unread badge need 745px (+16 scrollbar), the technician tab 216px,
 * the update button up to 200px. So the 1000px default window has labels with either one, but not with both.
 */
export const labelsFit = (width: number, tech: boolean, update: boolean) => width >= 770 + (tech ? 216 : 0) + (update ? 200 : 0);
