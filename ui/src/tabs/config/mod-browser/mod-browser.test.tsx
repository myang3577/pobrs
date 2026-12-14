// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

import { describe, expect, it, vi } from "vitest";
import { filterBrowserMods, fuzzyScore } from "./mod-search";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { MOD_BROWSER_HELP } from "./ModBrowserHelp";
import type { ModBrowserEntry } from "../../../backend/types";
import { ModBrowserModal } from "./ModBrowserModal";
import { NO_MATCH_TEXT } from "./ModBrowserList";

const SAMPLE_MODS: readonly ModBrowserEntry[] = [
  { sources: ["Crafted mod", "Item mod"], text: "Adds 10 to 20 Fire Damage to Attacks" },
  { sources: ["Notable Node"], text: "15% increased Critical Strike Chance" },
  { sources: ["Item mod", "Notable Node"], text: "20% increased Fire Damage" },
  { sources: ["Mastery Node", "Notable Node"], text: "+50 to maximum Life" },
  { sources: ["Veiled mod"], text: "+25% to Critical Strike Multiplier" },
];

function renderBrowser(): {
  readonly onAdd: ReturnType<typeof vi.fn<(text: string) => void>>;
  readonly onClose: ReturnType<typeof vi.fn<() => void>>;
} {
  const onAdd = vi.fn<(text: string) => void>();
  const onClose = vi.fn<() => void>();
  const listModBrowserEntries = vi
    .fn<() => Promise<readonly ModBrowserEntry[]>>()
    .mockResolvedValue(SAMPLE_MODS);
  render(
    <ModBrowserModal
      game="poe1"
      loaded
      listModBrowserEntries={listModBrowserEntries}
      onAdd={onAdd}
      onClose={onClose}
    />,
  );
  return { onAdd, onClose };
}

describe("mod Browser search scoring", () => {
  it("ranks substring matches before multi-word matches before split-prefix matches", () => {
    expect(fuzzyScore("20% increased Fire Damage", "fire damage", ["fire", "damage"])).toBe(1);
    expect(
      fuzzyScore("Adds 10 to 20 Fire Damage to Attacks", "fire attacks", ["fire", "attacks"]),
    ).toBe(2);
    expect(fuzzyScore("+50 to maximum Life", "maxlife", ["maxlife"])).toBe(3);
    expect(fuzzyScore("+50 to maximum Life", "chaos", ["chaos"])).toBe(0);
  });

  it("filters entries by rank while keeping original alphabetical order within each rank", () => {
    const entries: readonly ModBrowserEntry[] = [
      { sources: ["Item mod"], text: "10% increased Attack Speed" },
      { sources: ["Item mod"], text: "10% increased Critical Strike Chance" },
      { sources: ["Item mod"], text: "20% increased Fire Damage" },
      { sources: ["Item mod"], text: "+50 to maximum Life" },
    ];
    expect(filterBrowserMods(entries, "maxlife").map((entry) => entry.text)).toStrictEqual([
      "+50 to maximum Life",
    ]);
    expect(filterBrowserMods(entries, "chance critical").map((entry) => entry.text)).toStrictEqual([
      "10% increased Critical Strike Chance",
    ]);
    expect(filterBrowserMods(entries, "nonexistent")).toStrictEqual([]);
  });
});

describe(ModBrowserModal, () => {
  it("focuses search and shows source and help tooltips on hover", async () => {
    renderBrowser();
    const dialog = screen.getByRole("dialog", { name: "Mod Browser" });
    const search = within(dialog).getByLabelText<HTMLInputElement>("Search:");
    expect(document.activeElement).toBe(search);
    expect(within(dialog).queryByRole("button", { name: "Clear search" })).toBeNull();

    const lifeOption = await within(dialog).findByRole("option", { name: "+50 to maximum Life" });
    fireEvent.mouseEnter(lifeOption);
    expect(within(dialog).getByRole("tooltip").textContent).toBe("Mastery NodeNotable Node");

    fireEvent.mouseLeave(within(dialog).getByRole("listbox", { name: "Modifiers" }));
    fireEvent.mouseEnter(within(dialog).getByRole("button", { name: "Mod Browser help" }));
    expect(within(dialog).getByRole("tooltip").textContent).toBe(MOD_BROWSER_HELP);
  });

  it("has no native title tooltip over the custom tooltips", async () => {
    renderBrowser();
    const dialog = screen.getByRole("dialog", { name: "Mod Browser" });
    const lifeOption = await within(dialog).findByRole("option", { name: "+50 to maximum Life" });
    const help = within(dialog).getByRole("button", { name: "Mod Browser help" });
    expect(lifeOption.hasAttribute("title")).toBe(false);
    expect(help.hasAttribute("title")).toBe(false);
  });

  it("handles no-match state, search clear, and keyboard navigation", async () => {
    const { onAdd, onClose } = renderBrowser();
    const dialog = screen.getByRole("dialog", { name: "Mod Browser" });
    const search = within(dialog).getByLabelText<HTMLInputElement>("Search:");
    await within(dialog).findByRole("option", { name: "+50 to maximum Life" });

    fireEvent.change(search, { target: { value: "zzzzz" } });
    expect([
      within(dialog).getByText(NO_MATCH_TEXT).textContent,
      within(dialog).getByRole<HTMLButtonElement>("button", { name: "Add" }).disabled,
    ]).toStrictEqual([NO_MATCH_TEXT, true]);

    fireEvent.click(within(dialog).getByRole("button", { name: "Clear search" }));
    expect([search.value, document.activeElement === search]).toStrictEqual(["", true]);

    fireEvent.keyDown(search, { key: "ArrowDown" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Add" }));
    expect(onAdd).toHaveBeenCalledExactlyOnceWith("15% increased Critical Strike Chance");
    expect(onClose).toHaveBeenCalledExactlyOnceWith();
  });

  it("adds on double-click and closes without adding on Cancel", async () => {
    const first = renderBrowser();
    const option = await screen.findByRole("option", { name: "20% increased Fire Damage" });
    fireEvent.doubleClick(option);
    expect(first.onAdd).toHaveBeenCalledExactlyOnceWith("20% increased Fire Damage");
    expect(first.onClose).toHaveBeenCalledExactlyOnceWith();
  });

  it("closes without adding on Cancel", async () => {
    const { onAdd, onClose } = renderBrowser();
    await screen.findByRole("option", { name: "20% increased Fire Damage" });
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onAdd).not.toHaveBeenCalled();
    expect(onClose).toHaveBeenCalledExactlyOnceWith();
  });
});
