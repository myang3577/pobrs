// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import {
  chooseImportMode,
  currentBuild,
  openTab,
  renderLoadedPoe1,
  submitImport,
} from "../../testing/test-support";
import { closeBuilds, openBuilds, saveAs } from "../../header/modals/builds/test-helpers";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";

const OTHER_XML = '<PathOfBuilding><Build level="42"/></PathOfBuilding>';

function modeSelect(): HTMLSelectElement {
  return screen.getByLabelText<HTMLSelectElement>("Import mode");
}

async function saveActiveBuild(name: string): Promise<void> {
  const dialog = await openBuilds();
  await saveAs(dialog, name);
  closeBuilds(dialog);
}

describe("import modes of the import box", () => {
  it("imports to a new build while the build has no saved file", async () => {
    await renderLoadedPoe1();
    openTab("Import/Export Build");
    expect(modeSelect().value).toBe("new");
    const option = within(modeSelect()).getByRole<HTMLOptionElement>("option", {
      name: "Import to this build",
    });
    expect(option.disabled).toBe(true);
    const exportSupport = screen.getByLabelText<HTMLInputElement>("Export Support");
    const exportLabel = exportSupport.closest("label");
    expect(exportLabel?.classList.contains("check")).toBe(true);
    expect(exportLabel?.firstChild?.textContent?.trim()).toBe("Export Support");
    expect(exportLabel?.lastElementChild).toBe(exportSupport);
  });

  it("asks before an import replaces the saved build, which keeps its file", async () => {
    const client = await renderLoadedPoe1();
    await saveActiveBuild("Main");
    const importBuild = vi.spyOn(client, "importBuild");
    openTab("Import/Export Build");
    expect(modeSelect().value).toBe("active");

    await submitImport(OTHER_XML);
    const warning = await screen.findByRole("dialog", { name: "Build Import" });
    expect(warning.textContent).toContain("will erase ALL existing data for this build");
    fireEvent.click(within(warning).getByRole("button", { name: "Cancel" }));
    expect(importBuild).not.toHaveBeenCalled();

    await submitImport(OTHER_XML);
    const confirm = await screen.findByRole("dialog", { name: "Build Import" });
    fireEvent.click(within(confirm).getByRole("button", { name: "Import" }));
    await vi.waitFor(async () => {
      expect(importBuild).toHaveBeenCalledWith(OTHER_XML, "active", undefined);
      const build = await currentBuild(client);
      expect(build.active_build_name).toBe("Main");
      expect(build.is_dirty).toBe(true);
    });
  });

  it("adds an imported comparison to the Compare tab without a change of the build", async () => {
    const client = await renderLoadedPoe1();
    const before = await currentBuild(client);
    chooseImportMode("comparison");
    await submitImport(OTHER_XML);
    const select = await screen.findByLabelText<HTMLSelectElement>("Compare with");
    expect(within(select).getByRole("option", { name: "Imported comparison" })).toBeInstanceOf(
      HTMLOptionElement,
    );
    await expect(currentBuild(client)).resolves.toStrictEqual(before);
  });

  it("sends the page link of a build site with the import", async () => {
    const client = await renderLoadedPoe1();
    const importBuild = vi.spyOn(client, "importBuild");
    chooseImportMode("new");
    await submitImport("https://pobb.in/abc123");
    await vi.waitFor(() => {
      expect(importBuild).toHaveBeenCalledWith(
        expect.stringContaining("<PathOfBuilding>"),
        "new",
        "https://pobb.in/abc123",
      );
    });
  });

  it("opens the Tree tab after the import of a calculated build, as upstream", async () => {
    await renderLoadedPoe1();
    chooseImportMode("new");
    await submitImport(OTHER_XML);
    await vi.waitFor(() => {
      expect(screen.getByRole("tab", { name: "Tree" }).getAttribute("aria-selected")).toBe("true");
    });
  });
});
