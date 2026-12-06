// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CustomModBlockView, IpcClient } from "../../backend/types";
import {
  POE1_XML,
  POE2_XML,
  currentBuild,
  importBuild,
  loadData,
  openTab,
  renderApp,
} from "../../testing/test-support";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { createIpcClient } from "../../backend/ipc";
import { demoBuild } from "../../backend/mock-demo";
import { parseBuildView } from "../../backend/validate/build-view";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

function xmlOf(game: "PoE 1" | "PoE 2"): string {
  if (game === "PoE 2") {
    return POE2_XML;
  }
  return POE1_XML;
}

async function openConfigTab(game: "PoE 1" | "PoE 2" = "PoE 1"): Promise<IpcClient> {
  const client = await renderApp();
  await loadData(game);
  await importBuild(xmlOf(game));
  openTab("Config");
  return client;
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

describe("config tab parity controls", () => {
  it("renders game-specific combat controls for PoE 1 and PoE 2", async () => {
    await openConfigTab("PoE 1");
    expect(screen.getByLabelText("Fortification")).toBeInstanceOf(HTMLInputElement);
    expect(screen.getByLabelText("Use brine charges")).toBeInstanceOf(HTMLInputElement);
    expect(screen.queryByLabelText("Lifetap")).toBeNull();
    expect(screen.queryByRole("group", { name: "Campaign quests" })).toBeNull();
  });

  it("renders PoE 2 campaign quest rewards checked by default and writes false on uncheck", async () => {
    const client = await openConfigTab("PoE 2");
    expect(screen.getByLabelText("Lifetap")).toBeInstanceOf(HTMLInputElement);
    expect(screen.getByLabelText("Enemy Armour is Broken")).toBeInstanceOf(HTMLInputElement);
    expect(screen.queryByLabelText("Fortification")).toBeNull();

    const quests = screen.getByRole("group", { name: "Campaign quests" });
    const beira = within(quests).getByRole<HTMLInputElement>("checkbox", { name: /Beira/u });
    expect(beira.checked).toBe(true);

    fireEvent.click(beira);
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.config.find((entry) => entry.name === "questAct 1ClearfellBeira")).toStrictEqual(
        {
          kind: "bool",
          name: "questAct 1ClearfellBeira",
          value: "false",
        },
      );
    });
    expect(beira.checked).toBe(false);
  });

  it("clears enemy level and numeric config inputs via removeConfigInput", async () => {
    const client = await openConfigTab("PoE 1");
    const removeSpy = vi.spyOn(client, "removeConfigInput");

    const enemyLevel = screen.getByLabelText<HTMLInputElement>("Enemy level");
    expect(enemyLevel.value).toBe("84");
    fireEvent.change(enemyLevel, { target: { value: "" } });
    fireEvent.blur(enemyLevel);

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.config.find((entry) => entry.name === "enemyLevel")).toBeUndefined();
    });
    expect(removeSpy).toHaveBeenCalledWith("enemyLevel");

    const rage = screen.getByLabelText<HTMLInputElement>("Rage");
    fireEvent.change(rage, { target: { value: "30" } });
    fireEvent.blur(rage);
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.config.find((entry) => entry.name === "multiplierRage")?.value).toBe("30");
    });

    const updatedRage = screen.getByLabelText<HTMLInputElement>("Rage");
    fireEvent.change(updatedRage, { target: { value: "" } });
    fireEvent.keyDown(updatedRage, { key: "Enter" });
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.config.find((entry) => entry.name === "multiplierRage")).toBeUndefined();
    });
    expect(removeSpy).toHaveBeenCalledWith("multiplierRage");
  });

  it("edits general text config rows on blur/Enter and removes rows", async () => {
    const client = await openConfigTab("PoE 1");
    await client.setConfigInput("customNote", { type: "text", value: "alpha" });
    // Trigger a UI refresh via a harmless config toggle so the general table displays the new row.
    fireEvent.click(screen.getByLabelText("Onslaught"));

    const textInput = await screen.findByLabelText<HTMLInputElement>("customNote");
    expect(textInput.value).toBe("alpha");

    fireEvent.change(textInput, { target: { value: "beta" } });
    fireEvent.keyDown(textInput, { key: "Enter" });
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.config.find((entry) => entry.name === "customNote")?.value).toBe("beta");
    });

    fireEvent.click(screen.getByRole("button", { name: "Remove customNote" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.config.find((entry) => entry.name === "customNote")).toBeUndefined();
    });
  });

  it("edits multi-block custom modifiers without flattening untouched blocks", async () => {
    const client = await openConfigTab("PoE 1");
    const apply = screen.getByRole<HTMLButtonElement>("button", { name: "Apply modifiers" });
    expect(apply.disabled).toBe(true);

    fireEvent.change(screen.getByLabelText("Block 1 title"), { target: { value: "Core" } });
    fireEvent.change(screen.getByLabelText("Custom modifier lines"), {
      target: { value: "+50 to maximum Life" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add block" }));

    const second = screen.getByTestId("custom-mod-block-1");
    fireEvent.change(within(second).getByLabelText("Block 2 title"), {
      target: { value: "Disabled Group" },
    });
    fireEvent.click(within(second).getByRole("checkbox", { name: "Enable Disabled Group" }));
    fireEvent.change(within(second).getByLabelText("Custom modifier lines"), {
      target: { value: "+999 to maximum Life" },
    });

    expect(apply.disabled).toBe(false);
    fireEvent.click(apply);
    await expectBlocks(client, [
      { enabled: true, text: "+50 to maximum Life", title: "Core" },
      { enabled: false, text: "+999 to maximum Life", title: "Disabled Group" },
    ]);

    // Disabled block must not contribute to Life; only the enabled +50 Life block applies.
    const buildAfter = await currentBuild(client);
    expect(buildAfter.stats["Life"]).toBe(4260);

    // Removing the second block keeps the first block intact.
    const updatedSecond = screen.getByTestId("custom-mod-block-1");
    fireEvent.click(within(updatedSecond).getByRole("button", { name: "Remove Disabled Group" }));
    fireEvent.click(screen.getByRole("button", { name: "Apply modifiers" }));
    await expectBlocks(client, [{ enabled: true, text: "+50 to maximum Life", title: "Core" }]);
  });

  it("forwards removeConfigInput and setCustomModBlocks over Tauri IPC and validates payloads", async () => {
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
      .mockResolvedValue(validBuild);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    await client.removeConfigInput("enemyLevel");
    await client.setCustomModBlocks(validBuild.custom_mod_blocks);

    expect(invoke.mock.calls).toStrictEqual([
      ["remove_config_input", { name: "enemyLevel" }],
      ["set_custom_modifier_blocks", { blocks: validBuild.custom_mod_blocks }],
    ]);
  });
});
