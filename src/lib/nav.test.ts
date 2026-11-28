import { describe, expect, it } from "vitest";
import { TAB_OF } from "./nav";

describe("TAB_OF", () => {
  it("lights Support and Einstellungen separately", () => {
    expect(TAB_OF.support).toBe("support");
    expect(TAB_OF.settings).toBe("settings");
  });
  it("keeps sub-screens on their parent tab", () => {
    expect([TAB_OF.entry, TAB_OF.result, TAB_OF.editor]).toEqual(["list", "saved", "definitions"]);
  });
});
