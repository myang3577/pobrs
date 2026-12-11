// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type { BuildView, LoadoutSelection } from "../../../backend/types";
import { POE1_XML, createDeferred, evaluatedBuild } from "../../../testing/test-support";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { LoadoutModal } from "./LoadoutModal";

const STORAGE_KEY = "pobrs.loadoutPresets.poe1.unsaved";
const SAVED_UNTITLED_KEY = "pobrs.loadoutPresets.poe1.saved.Untitled";

type Apply = (selection: LoadoutSelection) => Promise<boolean>;

function withBuild(build: BuildView, patch: Partial<BuildView>): BuildView {
  return { ...build, ...patch };
}

function presets(): HTMLElement {
  return screen.getByRole("region", { name: "Loadout presets" });
}

function presetForm(): HTMLFormElement {
  const form = screen.getByRole("textbox", { name: "Preset name" }).closest("form");
  if (form === null) {
    throw new Error("expected preset form");
  }
  return form;
}

function pick(label: string, value: string): void {
  fireEvent.change(screen.getByRole("combobox", { name: label }), { target: { value } });
}

function applyButton(): HTMLButtonElement {
  const button = screen.getByRole("button", { name: "Apply Loadout" });
  if (!(button instanceof HTMLButtonElement)) {
    throw new TypeError("Apply Loadout is not a button");
  }
  return button;
}

function itemSetValue(): string {
  const picker = screen.getByRole("combobox", { name: "Item Set" });
  if (!(picker instanceof HTMLSelectElement)) {
    throw new TypeError("Item Set is not a select");
  }
  return picker.value;
}

function readJsonKey(key: string): unknown {
  const raw = localStorage.getItem(key);
  if (raw === null) {
    return null;
  }
  return JSON.parse(raw);
}

function storedPresets(): unknown {
  return readJsonKey(STORAGE_KEY);
}

/** Renders the modal for the demo build, which has two sets of each kind. */
async function renderModal(onApply: Apply): Promise<void> {
  const build = await evaluatedBuild(POE1_XML);
  render(<LoadoutModal build={build} onApply={onApply} onClose={vi.fn<() => void>()} />);
}

afterEach(() => {
  localStorage.clear();
});

describe("loadout modal", () => {
  it("applies the changed sets in one call and keeps the others", async () => {
    const onApply = vi.fn<Apply>().mockResolvedValue(true);
    await renderModal(onApply);

    expect(applyButton().disabled).toBe(true);
    pick("Tree Spec", "2");
    pick("Config Set", "2");
    expect(applyButton().disabled).toBe(false);
    fireEvent.click(applyButton());

    expect(onApply).toHaveBeenCalledExactlyOnceWith({
      config_set: 2,
      item_set: null,
      skill_set: null,
      tree_spec: 2,
    });
  });

  it("ignores a second click while a switch runs", async () => {
    const pending = createDeferred<boolean>();
    const onApply = vi.fn<Apply>().mockReturnValue(pending.promise);
    await renderModal(onApply);

    pick("Item Set", "2");
    fireEvent.click(applyButton());
    fireEvent.click(applyButton());
    expect(applyButton().disabled).toBe(true);
    pending.resolve(false);
    await vi.waitFor(() => {
      expect(applyButton().disabled).toBe(false);
    });
    expect(screen.getByRole("alert").textContent).toBe("Could not apply the loadout.");
    expect(onApply).toHaveBeenCalledExactlyOnceWith({
      config_set: null,
      item_set: 2,
      skill_set: null,
      tree_spec: null,
    });
  });

  it("saves, applies, and deletes a named preset", async () => {
    const onApply = vi.fn<Apply>().mockResolvedValue(true);
    await renderModal(onApply);

    pick("Skill Set", "2");
    fireEvent.change(screen.getByRole("textbox", { name: "Preset name" }), {
      target: { value: " Bossing " },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save Preset" }));
    expect(storedPresets()).toStrictEqual([
      { config_set: 1, item_set: 1, name: "Bossing", skill_set: 2, tree_spec: 1 },
    ]);

    fireEvent.click(screen.getByRole("button", { name: "Apply preset Bossing" }));
    expect(onApply).toHaveBeenCalledExactlyOnceWith({
      config_set: null,
      item_set: null,
      skill_set: 2,
      tree_spec: null,
    });

    fireEvent.click(screen.getByRole("button", { name: "Delete preset Bossing" }));
    expect(screen.getByText("No saved presets.")).toBeInstanceOf(HTMLElement);
    expect(within(presets()).queryByRole("list")).toBeNull();
    expect(storedPresets()).toStrictEqual([]);
  });

  it("disables a preset with a missing set and reports a storage failure", async () => {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify([
        { config_set: 7, item_set: 1, name: "Old", skill_set: 1, tree_spec: 1 },
        { broken: true },
      ]),
    );
    await renderModal(vi.fn<Apply>());

    const old = screen.getByRole("button", { name: "Apply preset Old" });
    expect(old.getAttribute("title")).toBe("A set of this preset no longer exists.");
    expect(old).toHaveProperty("disabled", true);

    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("QuotaExceededError");
    });
    fireEvent.change(screen.getByRole("textbox", { name: "Preset name" }), {
      target: { value: "Mapping" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save Preset" }));
    expect(screen.getByRole("alert").textContent).toBe("Could not store the loadout presets.");
    expect(screen.queryByText("Mapping")).toBeNull();
  });

  it("isolates unsaved builds from a saved build named Untitled without re-reading storage", async () => {
    const unsaved = await evaluatedBuild(POE1_XML);
    const savedUntitled = withBuild(unsaved, { active_build_name: "Untitled" });
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify([
        { config_set: 1, item_set: 2, name: "DraftSet", skill_set: 1, tree_spec: 1 },
      ]),
    );
    localStorage.setItem(
      SAVED_UNTITLED_KEY,
      JSON.stringify([
        { config_set: 2, item_set: 1, name: "SavedSet", skill_set: 1, tree_spec: 1 },
      ]),
    );

    const onApply = vi.fn<Apply>().mockResolvedValue(true);
    const onClose = vi.fn<() => void>();
    const { rerender } = render(
      <LoadoutModal build={unsaved} onApply={onApply} onClose={onClose} />,
    );
    expect({
      draftVisible: screen.queryByText("DraftSet") !== null,
      savedVisible: screen.queryByText("SavedSet") !== null,
    }).toStrictEqual({ draftVisible: true, savedVisible: false });

    const getItemSpy = vi.spyOn(Storage.prototype, "getItem");
    rerender(<LoadoutModal build={savedUntitled} onApply={onApply} onClose={onClose} />);
    expect({
      draftVisible: screen.queryByText("DraftSet") !== null,
      savedVisible: screen.queryByText("SavedSet") !== null,
    }).toStrictEqual({ draftVisible: false, savedVisible: true });
    expect(getItemSpy).toHaveBeenCalledExactlyOnceWith(SAVED_UNTITLED_KEY);

    rerender(<LoadoutModal build={savedUntitled} onApply={onApply} onClose={onClose} />);
    expect(getItemSpy).toHaveBeenCalledExactlyOnceWith(SAVED_UNTITLED_KEY);
    getItemSpy.mockRestore();
  });

  it("clamps stale draft IDs when the build updates and disables apply when sets do not fit", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const onApply = vi.fn<Apply>().mockResolvedValue(true);
    const onClose = vi.fn<() => void>();
    const { rerender } = render(<LoadoutModal build={build} onApply={onApply} onClose={onClose} />);

    pick("Item Set", "2");
    expect(applyButton().disabled).toBe(false);

    const shrunk = withBuild(build, { active_item_set: 1, item_sets: build.item_sets.slice(0, 1) });
    rerender(<LoadoutModal build={shrunk} onApply={onApply} onClose={onClose} />);
    const afterShrink = { disabled: applyButton().disabled, value: itemSetValue() };

    // Restoring set 2 later must not resurrect the stale draft ID.
    rerender(<LoadoutModal build={build} onApply={onApply} onClose={onClose} />);
    const afterRestore = { disabled: applyButton().disabled, value: itemSetValue() };

    const emptySets = withBuild(shrunk, { item_sets: [] });
    rerender(<LoadoutModal build={emptySets} onApply={onApply} onClose={onClose} />);
    expect({ afterRestore, afterShrink, emptyDisabled: applyButton().disabled }).toStrictEqual({
      afterRestore: { disabled: true, value: "1" },
      afterShrink: { disabled: true, value: "1" },
      emptyDisabled: true,
    });
  });

  it("filters malformed presets, deduplicates names, and blocks blank form submission", async () => {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify([
        { config_set: 1, item_set: 1, name: "   ", skill_set: 1, tree_spec: 1 },
        { config_set: 1, item_set: 0, name: "ZeroId", skill_set: 1, tree_spec: 1 },
        { config_set: 1, item_set: 1, name: "NegId", skill_set: -1, tree_spec: 1 },
        { config_set: 1, item_set: 2, name: " Mapping ", skill_set: 1, tree_spec: 1 },
        { config_set: 2, item_set: 1, name: "Mapping", skill_set: 2, tree_spec: 2 },
      ]),
    );
    const onApply = vi.fn<Apply>().mockResolvedValue(true);
    await renderModal(onApply);

    expect(within(presets()).getAllByRole("listitem")).toHaveLength(1);
    expect({
      mappingVisible: screen.queryByText("Mapping") !== null,
      negVisible: screen.queryByText("NegId") !== null,
      zeroVisible: screen.queryByText("ZeroId") !== null,
    }).toStrictEqual({ mappingVisible: true, negVisible: false, zeroVisible: false });

    const input = screen.getByRole("textbox", { name: "Preset name" });
    fireEvent.change(input, { target: { value: "   " } });
    const setItemSpy = vi.spyOn(Storage.prototype, "setItem");
    fireEvent.submit(presetForm());
    expect(setItemSpy).not.toHaveBeenCalled();
    setItemSpy.mockRestore();
  });
});
