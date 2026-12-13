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
});
