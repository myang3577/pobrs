// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { closeBuilds, openBuilds, saveAs } from "../../header/modals/builds/test-helpers";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { openTab, renderLoadedPoe1 } from "../../testing/test-support";

const OTHER_XML = '<PathOfBuilding><Build level="42"/></PathOfBuilding>';

function compareWith(): HTMLSelectElement {
  return screen.getByLabelText<HTMLSelectElement>("Compare with");
}

function optionNames(select: HTMLSelectElement): string[] {
  return within(select)
    .getAllByRole("option")
    .map((option) => option.textContent);
}

async function openImport(): Promise<HTMLElement> {
  fireEvent.click(screen.getByRole("button", { name: "Import..." }));
  return screen.findByRole("dialog", { name: "Import Comparison Build" });
}

describe("compare tab", () => {
  it("imports builds from a code, shows the chosen one, and removes them", async () => {
    await renderLoadedPoe1();
    openTab("Compare");
    expect(screen.getByText("No comparison build loaded.")).toBeInstanceOf(HTMLElement);

    let dialog = await openImport();
    fireEvent.change(within(dialog).getByLabelText("Build code or URL"), {
      target: { value: OTHER_XML },
    });
    fireEvent.change(within(dialog).getByLabelText("Name"), { target: { value: "Rival" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Import" }));
    await screen.findByRole("group", { name: "Compared build sets" });
    expect(optionNames(compareWith())).toStrictEqual(["Rival"]);

    dialog = await openImport();
    fireEvent.change(within(dialog).getByLabelText("Build code or URL"), {
      target: { value: OTHER_XML },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Import" }));
    await vi.waitFor(() => {
      expect(optionNames(compareWith())).toStrictEqual(["Rival", "Imported build"]);
    });
    expect(compareWith().value).toBe("1");

    fireEvent.change(compareWith(), { target: { value: "0" } });
    await vi.waitFor(() => {
      expect(compareWith().value).toBe("0");
    });
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    await vi.waitFor(() => {
      expect(optionNames(compareWith())).toStrictEqual(["Imported build"]);
    });
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    await screen.findByText("No comparison build loaded.");
  });

  it("shows an error of an invalid build code in the popup", async () => {
    await renderLoadedPoe1();
    openTab("Compare");
    const dialog = await openImport();
    fireEvent.change(within(dialog).getByLabelText("Build code or URL"), {
      target: { value: "not a build" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Import" }));
    const state = await within(dialog).findByRole("status");
    expect(state.textContent).not.toBe("");
    expect(screen.getByText("No comparison build loaded.")).toBeInstanceOf(HTMLElement);
  });

  it("imports a saved build from the folder list with its file name", async () => {
    await renderLoadedPoe1();
    const builds = await openBuilds();
    await saveAs(builds, "Main build");
    closeBuilds(builds);
    openTab("Compare");
    const dialog = await openImport();
    fireEvent.click(within(dialog).getByRole("button", { name: "Import from Folder" }));
    const folder = await screen.findByRole("dialog", { name: "Import from Folder" });
    fireEvent.change(within(folder).getByLabelText("Search saved builds"), {
      target: { value: "main" },
    });
    fireEvent.change(within(folder).getByLabelText("Saved builds"), {
      target: { value: "Main build" },
    });
    fireEvent.click(within(folder).getByRole("button", { name: "Open" }));
    await vi.waitFor(() => {
      expect(optionNames(compareWith())).toStrictEqual(["Main build"]);
    });
  });

  it("strips a leading AccountName - prefix from the primary build name", async () => {
    const client = await renderLoadedPoe1();
    const builds = await openBuilds();
    await saveAs(builds, "MyAccount - Cleave Slayer");
    closeBuilds(builds);
    await client.addComparedBuild(OTHER_XML, "Rival");
    openTab("Compare");
    const table = await screen.findByRole("table", { name: "Compared stats" });
    const headers = within(table)
      .getAllByRole("columnheader")
      .map((cell) => cell.textContent);
    expect(headers).toStrictEqual(["Stat", "Cleave Slayer", "Rival", "Difference"]);
  });

  it("preserves sub-view UI state when switching between Compare sub-tabs", async () => {
    const client = await renderLoadedPoe1();
    await client.addComparedBuild(OTHER_XML, "Rival");
    openTab("Compare");
    const views = await screen.findByRole("tablist", { name: "Compare views" });
    function selectView(name: string): void {
      fireEvent.click(within(views).getByRole("tab", { name }));
    }

    fireEvent.change(screen.getByLabelText("Power report metric"), { target: { value: "Life" } });
    fireEvent.click(screen.getByRole("checkbox", { name: "Tree:" }));

    selectView("Tree");
    fireEvent.click(screen.getByRole("checkbox", { name: "Overlay comparison" }));

    selectView("Items");
    fireEvent.click(screen.getByRole("checkbox", { name: "Expanded mode" }));

    selectView("Calcs");
    fireEvent.click(screen.getByRole("checkbox", { name: "Show only differences" }));

    selectView("Config");
    fireEvent.change(screen.getByLabelText("Search config options"), { target: { value: "boss" } });
    fireEvent.click(screen.getByRole("button", { name: "Show All Configurations" }));

    selectView("Summary");
    const summarySnapshot = {
      metric: screen.getByLabelText<HTMLSelectElement>("Power report metric").value,
      treeChecked: screen.getByRole<HTMLInputElement>("checkbox", { name: "Tree:" }).checked,
    };

    selectView("Tree");
    const treeOverlay = screen.getByRole<HTMLInputElement>("checkbox", {
      name: "Overlay comparison",
    }).checked;

    selectView("Items");
    const itemsExpanded = screen.getByRole<HTMLInputElement>("checkbox", {
      name: "Expanded mode",
    }).checked;

    selectView("Calcs");
    const onlyDiffs = screen.getByRole<HTMLInputElement>("checkbox", {
      name: "Show only differences",
    }).checked;

    selectView("Config");
    const configSnapshot = {
      query: screen.getByLabelText<HTMLInputElement>("Search config options").value,
      toggleLabel: screen.getByRole("button", { name: "Hide Ineligible Configurations" })
        .textContent,
    };

    expect({
      configSnapshot,
      itemsExpanded,
      onlyDiffs,
      summarySnapshot,
      treeOverlay,
    }).toStrictEqual({
      configSnapshot: { query: "boss", toggleLabel: "Hide Ineligible Configurations" },
      itemsExpanded: true,
      onlyDiffs: false,
      summarySnapshot: { metric: "Life", treeChecked: false },
      treeOverlay: false,
    });
  });
});
