// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import { POE1_XML, POE2_XML, importBuild, openTab, renderApp } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { createBuildPlannerCommands } from "../../../backend/build-files/planner-commands";

const DEFAULT_PATH = ".../Path of Exile 2/BuildPlanner/Unnamed Build [0.5].build";

async function openPlanner(): Promise<HTMLElement> {
  openTab("Import/Export Build");
  const section = await screen.findByRole("region", { name: "Export to in-game build planner" });
  await within(section).findByText(`Save location: ${DEFAULT_PATH}`);
  return section;
}

describe("build planner export", () => {
  it("exports the selected sets of a PoE 2 build and asks before it overwrites", async () => {
    const client = await renderApp();
    await importBuild(POE2_XML);
    const section = await openPlanner();
    const exportSpy = vi.spyOn(client, "exportBuildPlannerFile");

    fireEvent.change(within(section).getByLabelText("Build name"), {
      target: { value: "Spark/Witch" },
    });
    await within(section).findByText(
      "Save location: .../Path of Exile 2/BuildPlanner/Spark-Witch [0.5].build",
    );
    fireEvent.click(within(section).getByRole("button", { name: "Export Selected Sets" }));
    const success = await screen.findByRole("dialog", { name: "Success" });
    expect(success.textContent).toContain("Build file exported successfully to:");
    fireEvent.click(within(success).getByRole("button", { name: "Ok" }));
    expect(exportSpy).toHaveBeenCalledWith({
      overwrite: false,
      path: "/home/exile/Documents/My Games/Path of Exile 2/BuildPlanner/Spark-Witch [0.5].build",
      sets: { item_set: 1, skill_set: 1, tree_spec: 1 },
      text: { author: "Author", description: "", generated_item_text: true, name: "Spark/Witch" },
    });

    fireEvent.click(within(section).getByRole("button", { name: "Export Selected Sets" }));
    const question = await screen.findByRole("dialog", { name: "Overwrite?" });
    expect(question.textContent).toContain("A file already exists at:");
    fireEvent.click(within(question).getByRole("button", { name: "Overwrite" }));
    await vi.waitFor(() => {
      expect(exportSpy).toHaveBeenLastCalledWith(expect.objectContaining({ overwrite: true }));
    });
    await screen.findByRole("dialog", { name: "Success" });
  });

  it("shows the full path when asked, and exports every loadout", async () => {
    await renderApp();
    await importBuild(POE2_XML);
    const section = await openPlanner();

    fireEvent.click(within(section).getByLabelText("Show full path"));
    expect(within(section).getByLabelText<HTMLInputElement>("Path").value).toBe(
      "/home/exile/Documents/My Games/Path of Exile 2/BuildPlanner/Unnamed Build [0.5].build",
    );
    expect(within(section).getByLabelText<HTMLInputElement>("Path").maxLength).toBe(260);
    fireEvent.click(within(section).getByRole("button", { name: "Export All Loadouts" }));
    const popup = await screen.findByRole("dialog", { name: "Loadout export" });
    expect(popup.textContent).toContain("Wrote 1 file(s):");
    expect(popup.textContent).toContain("Unnamed Build - Default [0.5].build");
  });

  it("names the folder that it could not open", async () => {
    const client = await renderApp();
    await importBuild(POE2_XML);
    const section = await openPlanner();
    vi.spyOn(client, "openBuildPlannerFolder").mockRejectedValue(new Error("no opener"));
    fireEvent.click(within(section).getByRole("button", { name: "Open Folder" }));
    const popup = await screen.findByRole("dialog", { name: "Error" });
    expect(popup.textContent).toContain(
      "Couldn't open the folder:\n.../Path of Exile 2/BuildPlanner/\n\nno opener",
    );
  });

  it("keeps the form and the path when the user opens another tab", async () => {
    await renderApp();
    await importBuild(POE2_XML);
    let section = await openPlanner();
    fireEvent.change(within(section).getByLabelText("Build name"), { target: { value: "Spark" } });
    fireEvent.change(within(section).getByLabelText("Author name"), { target: { value: "Me" } });
    fireEvent.change(within(section).getByLabelText("Description:"), {
      target: { value: "Line one" },
    });
    fireEvent.click(within(section).getByLabelText("Show full path"));
    const path = "/home/exile/Documents/My Games/Path of Exile 2/BuildPlanner/Spark [0.5].build";
    await vi.waitFor(() => {
      expect(within(section).getByLabelText<HTMLInputElement>("Path").value).toBe(path);
    });

    openTab("Notes");
    openTab("Import/Export Build");
    section = await screen.findByRole("region", { name: "Export to in-game build planner" });
    expect(within(section).getByLabelText<HTMLInputElement>("Build name").value).toBe("Spark");
    expect(within(section).getByLabelText<HTMLInputElement>("Author name").value).toBe("Me");
    expect(within(section).getByLabelText<HTMLTextAreaElement>("Description:").value).toBe(
      "Line one",
    );
    expect(within(section).getByLabelText<HTMLInputElement>("Path").value).toBe(path);
  });

  it("keeps the setting of generated item text in the build", async () => {
    const client = await renderApp();
    await importBuild(POE2_XML);
    const section = await openPlanner();
    const exportSpy = vi.spyOn(client, "exportBuildPlannerFile");
    const setting = within(section).getByLabelText<HTMLInputElement>(
      "Generated text for empty item notes",
    );
    expect(setting.checked).toBe(true);
    fireEvent.click(setting);
    await vi.waitFor(() => {
      expect(setting.checked).toBe(false);
    });
    fireEvent.click(within(section).getByRole("button", { name: "Export Selected Sets" }));
    await vi.waitFor(() => {
      expect(exportSpy).toHaveBeenCalledWith({
        overwrite: false,
        path: "/home/exile/Documents/My Games/Path of Exile 2/BuildPlanner/Unnamed Build [0.5].build",
        sets: { item_set: 1, skill_set: 1, tree_spec: 1 },
        text: {
          author: "Author",
          description: "",
          generated_item_text: false,
          name: "Unnamed Build",
        },
      });
    });
  });

  it("is not on the tab of a PoE 1 build", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    openTab("Import/Export Build");
    expect(screen.queryByRole("region", { name: "Export to in-game build planner" })).toBeNull();
  });

  it("sends the arguments of the backend commands and reads their results", async () => {
    const calls: [string, Record<string, unknown> | undefined][] = [];
    const responses: Readonly<Record<string, unknown>> = {
      build_planner_file_path: "/x/A [0.5].build",
      build_planner_note: { generated_text: null, note: "N" },
      export_build_planner_loadouts: {
        files: [{ display_path: ".../a", path: "/a" }],
        kind: "existing",
      },
    };
    const commands = createBuildPlannerCommands(async (command, args) => {
      calls.push([command, args]);
      return responses[command];
    });
    const text = { author: "A", description: "", generated_item_text: false, name: "A" };
    await expect(commands.buildPlannerFilePath("A", 2)).resolves.toBe("/x/A [0.5].build");
    await expect(
      commands.exportBuildPlannerLoadouts("/x/A.build", text, false),
    ).resolves.toStrictEqual({
      files: [{ display_path: ".../a", path: "/a" }],
      kind: "existing",
    });
    const target = { kind: "slot", slot: "Helmet" } as const;
    await expect(commands.buildPlannerNote(target)).resolves.toStrictEqual({
      generated_text: null,
      note: "N",
    });
    expect(calls).toStrictEqual([
      ["build_planner_file_path", { current: undefined, name: "A", treeSpec: 2 }],
      ["export_build_planner_loadouts", { overwrite: false, path: "/x/A.build", text }],
      ["build_planner_note", { target }],
    ]);
  });
});
