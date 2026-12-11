// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Test mocks use standard Vitest callback signatures.

import type { AffixQuery, ItemAffixPool } from "../../../../../backend/types";
import { SAMPLE_POOL, renderPicker } from "./affix-picker-fixture";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { AffixPicker } from "./AffixPicker";
import { createDeferred } from "../../../../../testing/test-support";

describe(AffixPicker, () => {
  it("opens, displays slot counters, tier labels, and On item badge", async () => {
    renderPicker();

    fireEvent.click(screen.getByRole("button", { name: "Add Affix" }));
    const list = await screen.findByRole("list", { name: "Available affixes" });

    expect(screen.getByLabelText("Affix slot counts").textContent).toMatch(
      /Prefixes 0 \/ 3.*Suffixes 1 \/ 3.*iLvl 84/u,
    );

    const rows = within(list).getAllByRole("listitem");
    expect(rows).toHaveLength(3);
    expect(rows[2]?.textContent).toContain("On item");

    const lifeTierSelect = screen.getByLabelText("Tier for +(100-109) to maximum Life");
    expect(lifeTierSelect.textContent).toContain(
      "T1 (iLvl 84) · Athlete's · +(100-109) to maximum Life",
    );
  });

  it("applies selected explicit tiers with fractured toggle and bench crafts as crafted", async () => {
    const { onApplyAffix } = renderPicker({ open: true });
    await screen.findByRole("list", { name: "Available affixes" });

    fireEvent.change(screen.getByLabelText("Tier for +(100-109) to maximum Life"), {
      target: { value: "IncreasedLife8" },
    });
    fireEvent.click(screen.getByRole("checkbox", { name: "Fractured" }));

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Add +(100-109) to maximum Life" }));
      await Promise.resolve();
    });
    expect(onApplyAffix).toHaveBeenCalledWith(1, {
      affix_id: "IncreasedLife8",
      tag: "fractured",
    });

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Add +(45-55) to maximum Life" }));
      await Promise.resolve();
    });
    expect(onApplyAffix).toHaveBeenCalledWith(1, { affix_id: "MasterLife3" });
  });

  it("filters by affix type and search while cancelling stale responses", async () => {
    const first = createDeferred<ItemAffixPool>();
    const second = createDeferred<ItemAffixPool>();
    const availableItemAffixes = vi
      .fn<(itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>>()
      .mockResolvedValueOnce(SAMPLE_POOL)
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    renderPicker({ availableItemAffixes, open: true });

    await screen.findByRole("list", { name: "Available affixes" });
    fireEvent.change(screen.getByLabelText("Affix type"), { target: { value: "prefix" } });
    expect(screen.getByText("Updating...")).toBeDefined();

    fireEvent.change(screen.getByLabelText("Search affixes"), { target: { value: "life" } });
    await vi.waitFor(() => {
      expect(availableItemAffixes).toHaveBeenLastCalledWith(1, {
        affix_type: "prefix",
        search: "life",
      });
    });

    await act(async () => {
      second.resolve({ ...SAMPLE_POOL, groups: SAMPLE_POOL.groups.slice(0, 1), total_groups: 1 });
      await Promise.resolve();
    });
    expect(screen.getByRole("list", { name: "Available affixes" }).textContent).toContain(
      "+(100-109) to maximum Life",
    );

    await act(async () => {
      first.resolve({ ...SAMPLE_POOL, groups: SAMPLE_POOL.groups.slice(2, 3), total_groups: 1 });
      await Promise.resolve();
    });
    expect(screen.getByRole("list", { name: "Available affixes" }).textContent).not.toContain(
      "+(43-50) to Strength",
    );
  });

  it("gates affix crafting on Mirrored items only", () => {
    const { availableItemAffixes, rerenderCraft } = renderPicker({
      craft: { corrupted: true, rarity: "UNIQUE" },
    });
    expect(screen.getByRole("button", { name: "Add Affix" })).toBeDefined();

    rerenderCraft({ mirrored: true });
    expect(screen.queryByRole("button", { name: "Add Affix" })).toBeNull();
    expect(screen.getByRole("status").textContent).toMatch(/Mirrored items/u);
    expect(availableItemAffixes).not.toHaveBeenCalled();
  });

  it("lists the modifiers of a chosen source", async () => {
    const corruption: ItemAffixPool = {
      ...SAMPLE_POOL,
      groups: [
        {
          affix_type: "corrupted",
          display_label: "Culling Strike",
          // The group of an explicit modifier on the item does not block a corruption.
          group: "Strength",
          mod_tags: [],
          source: "corrupted",
          tiers: [
            { affix_name: "", id: "Vaal1", level: 1, lines: ["Culling Strike"], weight: 1000 },
          ],
        },
      ],
      sources: ["explicit", "corrupted"],
    };
    const fetchMock = vi
      .fn<(itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>>()
      .mockResolvedValue(corruption);
    const { onApplyAffix } = renderPicker({ availableItemAffixes: fetchMock, open: true });
    await screen.findByRole("list", { name: "Available affixes" });

    fireEvent.change(screen.getByLabelText("Affix source"), { target: { value: "corrupted" } });
    await vi.waitFor(() => {
      expect(fetchMock).toHaveBeenLastCalledWith(1, { source: "corrupted" });
    });
    expect(screen.queryByRole("checkbox", { name: "Fractured" })).toBeNull();
    expect(screen.queryByText("On item")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Add Culling Strike" }));
    expect(onApplyAffix).toHaveBeenCalledWith(1, { affix_id: "Vaal1" });
  });

  it("disables Add for active groups and full slots while allowing Normal items to promote", async () => {
    const fetchMock = vi
      .fn<(itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>>()
      .mockResolvedValueOnce(SAMPLE_POOL)
      .mockResolvedValueOnce({ ...SAMPLE_POOL, prefix_count: 3 })
      .mockResolvedValueOnce({
        ...SAMPLE_POOL,
        active_groups: [],
        max_prefixes: 0,
        max_suffixes: 0,
        suffix_count: 0,
      });
    const { rerenderCraft } = renderPicker({ availableItemAffixes: fetchMock, open: true });
    await screen.findByRole("list", { name: "Available affixes" });

    const strBtn = screen.getByRole<HTMLButtonElement>("button", {
      name: "Add +(43-50) to Strength",
    });
    const lifeBtn = screen.getByRole<HTMLButtonElement>("button", {
      name: "Add +(100-109) to maximum Life",
    });
    expect([strBtn.disabled, lifeBtn.disabled]).toStrictEqual([true, false]);

    fireEvent.change(screen.getByLabelText("Affix type"), { target: { value: "prefix" } });
    await vi.waitFor(() => {
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: "Add +(100-109) to maximum Life" })
          .disabled,
      ).toBe(true);
    });

    rerenderCraft({ mods: [], rarity: "NORMAL" });
    fireEvent.change(screen.getByLabelText("Affix type"), { target: { value: "" } });
    await vi.waitFor(() => {
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: "Add +(100-109) to maximum Life" })
          .disabled,
      ).toBe(false);
    });
  });
});
