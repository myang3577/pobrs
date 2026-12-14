// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CustomModBlockView, IpcClient } from "../../../backend/types";
import {
  POE1_XML,
  POE2_XML,
  chooseListEntry,
  currentBuild,
  importBuild,
  loadData,
  openConfigTab,
  openTab,
  renderApp,
} from "../../../testing/test-support";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { createIpcClient } from "../../../backend/ipc";
import { demoBuild } from "../../../backend/mock-demo";
import { parseBuildView } from "../../../backend/validate/build-view";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

const XML = { "PoE 1": POE1_XML, "PoE 2": POE2_XML } as const;

async function openConfig(game: keyof typeof XML = "PoE 1"): Promise<IpcClient> {
  const client = await renderApp();
  await loadData(game);
  await importBuild(XML[game]);
  await openConfigTab();
  return client;
}

/** Waits until the build has the saved values of `name`. */
async function expectSaved(
  client: IpcClient,
  name: string,
  values: readonly string[],
): Promise<void> {
  await vi.waitFor(async () => {
    const build = await currentBuild(client);
    const saved = build.config.filter((entry) => entry.name === name);
    expect(saved.map(({ value }) => value)).toStrictEqual(values);
  });
}

/** The label of the selected entry of the list `label`. */
function shownEntry(label: string): string | null {
  return screen.getByRole("combobox", { name: label }).textContent;
}

async function expectBlocks(
  client: IpcClient,
  expected: readonly CustomModBlockView[],
): Promise<void> {
  await vi.waitFor(async () => {
    const build = await currentBuild(client);
    expect(build.custom_mod_blocks).toStrictEqual(expected);
  });
}

describe("config options", () => {
  it("saves and clears a number", async () => {
    const client = await openConfig();
    const rage = screen.getByLabelText<HTMLInputElement>("Rage:");
    fireEvent.change(rage, { target: { value: "30" } });
    fireEvent.blur(rage);
    await expectSaved(client, "multiplierRage", ["30"]);
    await screen.findByDisplayValue("30");

    const saved = screen.getByLabelText<HTMLInputElement>("Rage:");
    fireEvent.change(saved, { target: { value: "" } });
    fireEvent.keyDown(saved, { key: "Enter" });
    await expectSaved(client, "multiplierRage", []);
    expect(screen.getByLabelText<HTMLInputElement>("Rage:").value).toBe("");
  });

  it("saves only values that are not the default", async () => {
    const client = await openConfig("PoE 2");
    const beira = screen.getByLabelText<HTMLInputElement>("Act 1: Clearfell");
    expect(beira.checked).toBe(true);
    fireEvent.click(beira);
    await expectSaved(client, "questAct 1ClearfellBeira", ["false"]);
    await vi.waitFor(() => {
      expect(beira.checked).toBe(false);
    });
    expect(beira.closest(".config-option")).toHaveProperty("dataset.changed", "true");
    fireEvent.click(beira);
    await expectSaved(client, "questAct 1ClearfellBeira", []);
  });

  it("saves a list choice and restores the default", async () => {
    const client = await openConfig("PoE 2");
    const label = "Act 2: Valley of the Titans";
    const gain = "30% increased Charm Charges Gained\n\t+1 Charm Slot";
    expect(shownEntry(label)).toBe("Nothing");
    chooseListEntry(label, "30% increased Charm Charges Gained +1 Charm Slot");
    await expectSaved(client, "questAct 2Valley of the TitansMedallion", [gain]);
    chooseListEntry(label, "Nothing");
    await expectSaved(client, "questAct 2Valley of the TitansMedallion", []);
  });

  it("saves each choice of a list without a default", async () => {
    const client = await openConfig();
    const entries = { EleOverload: "Elemental Overload", ResTechnique: "Resolute Technique" };
    expect(shownEntry("Augyre:")).toBe("Not set");
    for (const value of ["EleOverload", "ResTechnique", "EleOverload"] as const) {
      chooseListEntry("Augyre:", entries[value]);
      // Each choice starts from the saved value before it.
      // oxlint-disable-next-line eslint/no-await-in-loop
      await expectSaved(client, "conditionHaveAugyre", [value]);
    }
    chooseListEntry("Augyre:", "Not set");
    await expectSaved(client, "conditionHaveAugyre", []);
  });
});

describe("custom modifiers of the config tab", () => {
  it("edits multi-block custom modifiers live without flattening untouched blocks", async () => {
    const client = await openConfig();

    fireEvent.change(screen.getByLabelText("Group 1 title"), { target: { value: "Core" } });
    fireEvent.change(screen.getByLabelText("Core modifiers"), {
      target: { value: "+50 to maximum Life" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add Mod Group" }));

    const second = screen.getByTestId("custom-mod-block-1");
    expect(within(second).getByLabelText<HTMLInputElement>("Group 2 title").value).toBe("Group 2");
    fireEvent.change(within(second).getByLabelText("Group 2 title"), {
      target: { value: "Disabled Group" },
    });
    fireEvent.click(within(second).getByRole("checkbox", { name: "Enable Disabled Group" }));
    fireEvent.change(within(second).getByLabelText("Disabled Group modifiers"), {
      target: { value: "+999 to maximum Life" },
    });

    await expectBlocks(client, [
      { enabled: true, text: "+50 to maximum Life", title: "Core" },
      { enabled: false, text: "+999 to maximum Life", title: "Disabled Group" },
    ]);

    // Disabled block must not contribute to Life; only the enabled +50 Life block applies.
    const buildAfter = await currentBuild(client);
    expect(buildAfter.stats["Life"]).toBe(4260);

    // Removing the second block keeps the first block intact.
    const updatedSecond = screen.getByTestId("custom-mod-block-1");
    fireEvent.click(within(updatedSecond).getByRole("button", { name: "Delete Disabled Group" }));
    await expectBlocks(client, [{ enabled: true, text: "+50 to maximum Life", title: "Core" }]);

    // Deleting the last remaining block resets it to an empty Default block.
    fireEvent.click(screen.getByRole("button", { name: "Delete Core" }));
    await expectBlocks(client, []);
    expect(screen.getByLabelText<HTMLInputElement>("Group 1 title").value).toBe("Default");
    expect(screen.getByLabelText<HTMLTextAreaElement>("Default modifiers").value).toBe("");
  });

  it("forwards config and mod browser commands over Tauri IPC and validates payloads", async () => {
    const validBuild = {
      ...demoBuild("poe1", true),
      custom_mod_blocks: [{ enabled: true, text: "+10 to Strength", title: "Default" }],
    };
    const parsed = parseBuildView(validBuild, "get_build_view");
    expect(parsed.custom_mod_blocks).toStrictEqual(validBuild.custom_mod_blocks);
    expect(() =>
      parseBuildView(
        { ...validBuild, custom_mod_blocks: [{ enabled: "yes", text: "", title: "A" }] },
        "get_build_view",
      ),
    ).toThrow("enabled");

    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>()
      .mockResolvedValueOnce(validBuild)
      .mockResolvedValueOnce(validBuild)
      .mockResolvedValueOnce([true, false])
      .mockResolvedValueOnce([{ sources: ["Notable Node"], text: "+50 to maximum Life" }])
      .mockResolvedValueOnce([]);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    await client.removeConfigInput("enemyLevel");
    await client.setCustomModBlocks(validBuild.custom_mod_blocks);
    const results = await Promise.all([
      client.checkCustomModLines("poe1", ["+10 to Strength", "bad"]),
      client.listModBrowserEntries("poe1"),
      client.previewCustomModBlock(0, false),
    ]);
    expect(results).toStrictEqual([
      [true, false],
      [{ sources: ["Notable Node"], text: "+50 to maximum Life" }],
      [],
    ]);
    expect(invoke.mock.calls).toStrictEqual([
      ["remove_config_input", { name: "enemyLevel" }],
      ["set_custom_modifier_blocks", { blocks: validBuild.custom_mod_blocks }],
      ["check_custom_mod_lines", { game: "poe1", lines: ["+10 to Strength", "bad"] }],
      ["list_mod_browser_entries", { game: "poe1" }],
      ["preview_custom_mod_block", { enabled: false, index: 0 }],
    ]);
  });

  it("persists custom modifiers across tab switches and resets on New Build", async () => {
    const client = await openConfig();
    fireEvent.change(screen.getByLabelText("Default modifiers"), {
      target: { value: "+7 to Strength" },
    });
    await expectBlocks(client, [{ enabled: true, text: "+7 to Strength", title: "Default" }]);

    openTab("Tree");
    await openConfigTab();
    expect(screen.getByLabelText<HTMLTextAreaElement>("Default modifiers").value).toBe(
      "+7 to Strength",
    );

    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    fireEvent.click(await screen.findByRole("button", { name: "Don't Save" }));
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLTextAreaElement>("Default modifiers").value).toBe("");
    });
  });
});
