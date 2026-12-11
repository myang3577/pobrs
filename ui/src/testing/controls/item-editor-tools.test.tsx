// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, ItemView } from "../../backend/types";
import { POE1_XML, currentBuild, importBuild, loadData, openTab } from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import { App } from "../../App";
import { BaseItemPicker } from "../../tabs/items/base-picker/BaseItemPicker";
import type { GameList } from "../../tabs/use-game-list";
import { ItemEditor } from "../../tabs/items/ItemEditor";
import { createElement } from "react";
import { createMockClient } from "../../backend/mock-backend";
import { useGameList } from "../../tabs/use-game-list";

const RING_RAW = "Rarity: RARE\nDoom Bite\nSteel Ring\n+10 to Strength";
const RING: ItemView = {
  active: true,
  craft_state: {
    anoint_slots: 0,
    anoints: [],
    base_lines: [],
    base_name: "Steel Ring",
    can_catalyst: true,
    can_influence: true,
    can_socket: false,
    catalyst: null,
    catalyst_quality: null,
    cluster: null,
    corrupted: false,
    foulborn: [],
    influences: [],
    mirrored: false,
    mods: [],
    name: "Doom Bite",
    quality: null,
    rarity: "RARE",
    sockets: "",
    synthesised: false,
    twice_corrupted: false,
  },
  id: 1,
  raw: RING_RAW,
  slot: "Ring 1",
  title: "Doom Bite",
};

type Save = (slot: string, rawText: string) => Promise<boolean>;
type ListFn = (game: Game) => Promise<readonly string[]>;
type Pick = (rawText: string, slot: string | null) => void;

function picker(bases: GameList<never>): void {
  render(createElement(BaseItemPicker, { bases, onPick: vi.fn<Pick>(), slots: [] }));
}

function editText(): HTMLTextAreaElement {
  return screen.getByLabelText<HTMLTextAreaElement>("Edit item text");
}

function openEditor(onSave = vi.fn<Save>().mockResolvedValue(true)): typeof onSave {
  render(
    createElement(ItemEditor, {
      buildRevision: 0,
      game: "poe1",
      item: RING,
      onPreview: undefined,
      onSave,
    }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Edit item text" }));
  return onSave;
}

describe("item editor tools", () => {
  it("sets quality with the number field and the +20% button", () => {
    openEditor();
    fireEvent.click(screen.getByRole("button", { name: "+20%" }));
    expect(editText().value).toBe(
      "Rarity: RARE\nDoom Bite\nSteel Ring\nQuality: 20\n+10 to Strength",
    );
    expect(screen.getByLabelText<HTMLInputElement>("Item quality").value).toBe("20");

    fireEvent.change(screen.getByLabelText("Item quality"), { target: { value: "45" } });
    expect(editText().value).toContain("Quality: 30\n");

    fireEvent.change(screen.getByLabelText("Item quality"), { target: { value: "0" } });
    expect(editText().value).toBe(RING.raw);
  });

  it("toggles Corrupted", () => {
    openEditor();
    const toggle = screen.getByRole<HTMLInputElement>("checkbox", { name: "Corrupted" });
    expect(toggle.checked).toBe(false);
    fireEvent.click(toggle);
    expect(editText().value).toBe(`${RING.raw}\nCorrupted`);
    expect(toggle.checked).toBe(true);
    fireEvent.click(toggle);
    expect(editText().value).toBe(RING.raw);
  });

  it("adds a quick mod before Corrupted and saves the text", async () => {
    const onSave = openEditor();
    fireEvent.click(screen.getByRole("checkbox", { name: "Corrupted" }));
    fireEvent.change(screen.getByLabelText("Quick mod"), {
      target: { value: "+40% to Fire Resistance" },
    });
    expect(editText().value).toBe(`${RING.raw}\n+40% to Fire Resistance\nCorrupted`);
    expect(screen.getByLabelText<HTMLSelectElement>("Quick mod").value).toBe("");

    fireEvent.click(screen.getByRole("button", { name: "Save item" }));
    await waitFor(() => {
      expect(onSave).toHaveBeenCalledExactlyOnceWith(
        "Ring 1",
        `${RING.raw}\n+40% to Fire Resistance\nCorrupted`,
      );
    });
  });
});

describe(useGameList, () => {
  it("waits for loaded data, then loads the list", async () => {
    const list = vi.fn<ListFn>().mockResolvedValue(["a"]);
    const { result, rerender } = renderHook(
      ({ loaded }) => useGameList(list, "poe1", { enabled: true, loaded }),
      { initialProps: { loaded: false } },
    );
    expect(result.current).toMatchObject({ items: [], status: "unloaded" });
    expect(list).not.toHaveBeenCalled();

    rerender({ loaded: true });
    expect(result.current.status).toBe("loading");
    await waitFor(() => {
      expect(result.current).toMatchObject({ items: ["a"], status: "ready" });
    });
    expect(list).toHaveBeenCalledExactlyOnceWith("poe1");
  });

  it("reports a failure instead of an empty list", async () => {
    const list = vi.fn<ListFn>().mockRejectedValue(new Error("ipc down"));
    const { result } = renderHook(() => useGameList(list, "poe1", { enabled: true, loaded: true }));
    await waitFor(() => {
      expect(result.current.status).toBe("error");
    });
    expect(result.current.error).toBe("ipc down");
  });

  it("does not load while disabled", () => {
    const list = vi.fn<ListFn>().mockResolvedValue([]);
    const { result } = renderHook(() =>
      useGameList(list, "poe1", { enabled: false, loaded: true }),
    );
    expect(result.current.status).toBe("loading");
    expect(list).not.toHaveBeenCalled();
  });
});

describe("base item picker states", () => {
  it.each([
    { alerts: 0, error: undefined, status: "unloaded", text: "Load game data to list base items." },
    { alerts: 0, error: undefined, status: "loading", text: "Loading base items..." },
    { alerts: 0, error: undefined, status: "ready", text: "No base items found." },
    { alerts: 1, error: "ipc down", status: "error", text: "Could not load base items: ipc down" },
  ] as const)("shows the $status state", ({ alerts, error, status, text }) => {
    picker({ error, items: [], status });
    expect(screen.queryByText(text)?.textContent).toBe(text);
    expect(screen.queryAllByRole("alert")).toHaveLength(alerts);
  });

  it("offers no Unique rarity", () => {
    picker({ error: undefined, items: [], status: "ready" });
    const options = [...screen.getByLabelText<HTMLSelectElement>("New item rarity").options];
    expect(options.map((option) => option.value)).toStrictEqual(["Rare", "Magic", "Normal"]);
  });
});

describe("tree reload", () => {
  it("fetches the tree again when the spec switch changes the tree version", async () => {
    const client = createMockClient();
    const getTree = vi.spyOn(client, "getTreeViewportData");
    render(createElement(App, { client }));
    await screen.findByText("Game data: Not Loaded");
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    openTab("Tree");
    const base = await currentBuild(client);
    expect(base.tree_version).toBe("3_30");
    const before = getTree.mock.calls.length;

    vi.spyOn(client, "setActiveSpec").mockResolvedValue({
      ...base,
      active_spec: 2,
      tree_version: "3_31",
    });
    fireEvent.change(screen.getByLabelText("Tree Spec"), { target: { value: "2" } });
    await waitFor(() => {
      expect(getTree).toHaveBeenCalledTimes(before + 1);
    });

    // Same version again: no new fetch.
    vi.spyOn(client, "setActiveSpec").mockResolvedValue({
      ...base,
      active_spec: 1,
      tree_version: "3_31",
    });
    fireEvent.change(screen.getByLabelText("Tree Spec"), { target: { value: "1" } });
    await waitFor(() => {
      expect(screen.getByLabelText<HTMLSelectElement>("Tree Spec").value).toBe("1");
    });
    expect(getTree).toHaveBeenCalledTimes(before + 1);
  });
});
