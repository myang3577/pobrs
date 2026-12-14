import { POE1_XML, importBuild, openTab, renderApp } from "../testing/test-support";
import { describe, expect, it } from "vitest";
import { screen, within } from "@testing-library/react";

/** The sidebar tabs in display order, with the labels of upstream, and their panels. */
const TABS: readonly (readonly [string, string])[] = [
  ["Import/Export Build", "Import/Export"],
  ["Notes", "Notes"],
  ["Configuration", "Config"],
  ["Tree", "Tree"],
  ["Skills", "Skills"],
  ["Items", "Items"],
  ["Calcs", "Calcs"],
  ["Party", "Party"],
  ["Compare", "Compare"],
];

describe("shell layout", () => {
  it("puts the tabs and the main skill in the sidebar, without other controls", async () => {
    await renderApp();
    await importBuild(POE1_XML);

    const nav = screen.getByRole("navigation", { name: "Build navigation" });
    const tabs = within(nav)
      .getAllByRole("tab")
      .map((tab) => tab.textContent);
    expect(tabs).toStrictEqual(TABS.map(([label]) => label));
    expect(within(nav).getByLabelText("Main skill")).toBeInstanceOf(HTMLSelectElement);
    // Upstream's sidebar has no comparison, flask, or buff controls.
    expect(within(nav).queryByRole("button", { name: "Pin Baseline" })).toBeNull();
    expect(screen.queryByRole("checkbox", { name: /^Toggle /u })).toBeNull();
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

    for (const [name, panel] of TABS) {
      openTab(name);
      expect(screen.getByRole("tab", { name }).getAttribute("aria-selected")).toBe("true");
      expect(screen.getByRole("region", { name: panel })).toBeInstanceOf(HTMLElement);
    }
  });
});
