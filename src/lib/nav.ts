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
