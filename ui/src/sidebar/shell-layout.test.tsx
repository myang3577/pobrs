import { POE1_XML, importBuild, openTab, renderApp } from "../testing/test-support";
import { describe, expect, it } from "vitest";
import { screen, within } from "@testing-library/react";

/** The sidebar tabs in display order. */
const TABS = [
  "Import/Export",
  "Notes",
  "Config",
  "Tree",
  "Skills",
  "Items",
  "Calcs",
  "Party",
  "Compare",
  "Preview",
];

describe("shell layout", () => {
  it("puts the tabs, main skill, and comparison in the sidebar", async () => {
    await renderApp();
    await importBuild(POE1_XML);

    const nav = screen.getByRole("navigation", { name: "Build navigation" });
    const tabs = within(nav)
      .getAllByRole("tab")
      .map((tab) => tab.textContent);
    expect(tabs).toStrictEqual(TABS);
    expect(within(nav).getByLabelText("Main skill")).toBeInstanceOf(HTMLSelectElement);
    expect(within(nav).getByRole("button", { name: "Pin Baseline" })).toBeInstanceOf(
      HTMLButtonElement,
    );
  });

  it("keeps only character and build file controls in the top bar", async () => {
    await renderApp();
    await importBuild(POE1_XML);

    const header = screen.getByRole("banner");
    expect(within(header).getByLabelText("Character class")).toBeInstanceOf(HTMLSelectElement);
    expect(within(header).queryByLabelText("Main skill")).toBeNull();
    expect(within(header).queryByLabelText("Bandit")).toBeNull();
    expect(within(header).queryByRole("button", { name: "Import Build" })).toBeNull();
    expect(within(header).queryByRole("button", { name: "Load Data" })).toBeNull();
  });

  it("switches between all tabs", async () => {
    await renderApp();
    await importBuild(POE1_XML);

    for (const name of TABS) {
      openTab(name);
      expect(screen.getByRole("tab", { name }).getAttribute("aria-selected")).toBe("true");
      expect(screen.getByRole("region", { name })).toBeInstanceOf(HTMLElement);
    }
  });
});
