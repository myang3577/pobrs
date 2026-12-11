// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CustomModBlockView, IpcClient } from "../../../backend/types";
import {
  POE1_XML,
  POE2_XML,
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

function choose(label: string, value: string): void {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

function search(query: string): void {
  fireEvent.change(screen.getByLabelText("Search config options"), { target: { value: query } });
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

  it("shows the skill of options that have the same label", async () => {
    const client = await openConfig();
    expect(screen.getAllByLabelText("Bypass CD?")).toHaveLength(2);
    const flicker = screen.getByRole("group", { name: "Flicker Strike:" });
    fireEvent.click(within(flicker).getByLabelText("Bypass CD?"));
    await expectSaved(client, "FlickerStrikeBypassCD", ["true"]);
    await expectSaved(client, "SnipeBypassCD", []);
    const other = screen.getByLabelText("Added Damage?");
    expect(other.closest("[role=group]")).toBeNull();

    search("flicker");
    expect(screen.getAllByLabelText("Bypass CD?")).toHaveLength(1);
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
    expect(beira.closest(".config-option")?.textContent).toContain("Changed");
    fireEvent.click(beira);
    await expectSaved(client, "questAct 1ClearfellBeira", []);
  });

  it("saves a list choice and restores the default", async () => {
    const client = await openConfig("PoE 2");
    const label = "Act 2: Valley of the Titans";
    const gain = "30% increased Charm Charges Gained\n\t+1 Charm Slot";
    const medallion = screen.getByLabelText<HTMLSelectElement>(label);
    expect(medallion.value).toBe("None");
    fireEvent.change(medallion, { target: { value: gain } });
    await expectSaved(client, "questAct 2Valley of the TitansMedallion", [gain]);
    fireEvent.change(screen.getByLabelText(label), { target: { value: "None" } });
    await expectSaved(client, "questAct 2Valley of the TitansMedallion", []);
  });

  it("saves each choice of a list without a default", async () => {
    const client = await openConfig();
    expect(screen.getByLabelText<HTMLSelectElement>("Augyre:").value).toBe("");
    for (const value of ["EleOverload", "ResTechnique", "EleOverload"]) {
      choose("Augyre:", value);
      // Each choice starts from the saved value before it.
      // oxlint-disable-next-line eslint/no-await-in-loop
      await expectSaved(client, "conditionHaveAugyre", [value]);
    }
    choose("Augyre:", "");
    await expectSaved(client, "conditionHaveAugyre", []);
  });

  it("shows the options that the build does not use with Show all options", async () => {
    await openConfig();
    expect(screen.queryByLabelText("Do you use Brine Charges?")).toBeNull();
    fireEvent.click(screen.getByLabelText("Show all options"));
    expect(screen.getByLabelText("Do you use Brine Charges?")).toBeInstanceOf(HTMLInputElement);
  });

  it("shows the tooltip of an option", async () => {
    await openConfig();
    const onslaught = screen.getByLabelText("Do you have Onslaught?");
    expect(onslaught.closest(".config-option")?.getAttribute("title")).toBe(
      "This will enable the Onslaught buff.",
    );
  });

  it("finds options by label, and clears the search", async () => {
    await openConfig();
    search("FRENZY");
    expect(screen.getByLabelText("Do you use Frenzy Charges?")).toBeInstanceOf(HTMLInputElement);
    expect(screen.queryByLabelText("Do you have Onslaught?")).toBeNull();
    expect(screen.queryByRole("group", { name: "Custom modifiers" })).toBeNull();

    search("no such option");
    expect(screen.getByText('No config options match "no such option".')).toBeInstanceOf(
      HTMLElement,
    );
    fireEvent.click(screen.getByRole("button", { name: "Clear" }));
    expect(screen.getByLabelText("Do you have Onslaught?")).toBeInstanceOf(HTMLInputElement);
  });
});

describe("custom modifiers of the config tab", () => {
  it("edits multi-block custom modifiers without flattening untouched blocks", async () => {
    const client = await openConfig();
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

  it("keeps an unsaved custom modifier draft across tab switches until it is applied", async () => {
    const client = await openConfig();
    fireEvent.change(screen.getByLabelText("Custom modifier lines"), {
      target: { value: "+7 to Strength" },
    });
    expect(screen.getByText("Unsaved draft")).toBeInstanceOf(HTMLElement);

    openTab("Tree");
    await openConfigTab();
    expect(screen.getByLabelText<HTMLTextAreaElement>("Custom modifier lines").value).toBe(
      "+7 to Strength",
    );
    fireEvent.click(screen.getByRole("button", { name: "Apply modifiers" }));
    await expectBlocks(client, [{ enabled: true, text: "+7 to Strength", title: "Default" }]);
    expect(screen.queryByText("Unsaved draft")).toBeNull();

    fireEvent.change(screen.getByLabelText("Custom modifier lines"), {
      target: { value: "+8 to Strength" },
    });
    fireEvent.click(screen.getByRole("button", { name: "New Build" }));
    fireEvent.click(await screen.findByRole("button", { name: "Discard changes" }));
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLTextAreaElement>("Custom modifier lines").value).toBe("");
    });
    expect(screen.queryByText("Unsaved draft")).toBeNull();
  });
});
