import { describe, expect, it } from "vitest";
import { labelsFit, TAB_OF } from "./nav";

describe("TAB_OF", () => {
  it("lights Support and Einstellungen separately", () => {
    expect(TAB_OF.support).toBe("support");
    expect(TAB_OF.settings).toBe("settings");
  });
  it("keeps sub-screens on their parent tab", () => {
    expect([TAB_OF.entry, TAB_OF.result, TAB_OF.editor]).toEqual(["list", "saved", "definitions"]);
  });
});

describe("labelsFit", () => {
  it("labels the tabs in the 1000px default window, with the technician tab or the update button", () => {
    expect([labelsFit(1000, false, false), labelsFit(1000, true, false), labelsFit(1000, false, true)]).toEqual([true, true, true]);
  });
  it("shows icons only where the labels do not fit", () => {
    expect([labelsFit(1000, true, true), labelsFit(760, false, false)]).toEqual([false, false]);
  });
});
