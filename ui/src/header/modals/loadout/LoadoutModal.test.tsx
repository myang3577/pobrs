// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import { POE1_XML, createDeferred, evaluatedBuild } from "../../../testing/test-support";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { LoadoutModal } from "./LoadoutModal";
import type { LoadoutSelection } from "../../../backend/types";

const STORAGE_KEY = "pobrs.loadoutPresets.poe1.Untitled";

type Apply = (selection: LoadoutSelection) => Promise<boolean>;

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

function storedPresets(): unknown {
  return JSON.parse(String(localStorage.getItem(STORAGE_KEY)));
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
});
