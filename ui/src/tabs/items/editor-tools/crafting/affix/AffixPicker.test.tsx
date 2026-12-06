// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

// Test mocks use standard Vitest callback signatures.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AffixQuery,
  ApplyAffixRequest,
  ItemAffixPool,
  ItemCraftState,
} from "../../../../../backend/types";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { AffixPicker } from "./AffixPicker";
import { createDeferred } from "../../../../../testing/test-support";

function makeCraftState(overrides: Partial<ItemCraftState> = {}): ItemCraftState {
  return {
    anoint: null,
    base_name: "Steel Ring",
    can_anoint: false,
    can_catalyst: true,
    can_influence: true,
    can_socket: false,
    catalyst: null,
    catalyst_quality: null,
    corrupted: false,
    influences: [],
    mirrored: false,
    mods: [{ tag: "explicit", text: "+15 to Strength" }],
    name: "Doom Bite",
    quality: 0,
    rarity: "RARE",
    sockets: "",
    synthesised: false,
    twice_corrupted: false,
    ...overrides,
  };
}

const SAMPLE_POOL: ItemAffixPool = {
  active_groups: ["Strength"],
  base_name: "Steel Ring",
  groups: [
    {
      affix_type: "prefix",
      display_label: "+(100-109) to maximum Life",
      group: "IncreasedLife",
      mod_tags: ["resource", "life"],
      source: "explicit",
      tiers: [
        {
          affix_name: "Athlete's",
          id: "IncreasedLife9",
          level: 84,
          lines: ["+(100-109) to maximum Life"],
          weight: 1000,
        },
        {
          affix_name: "Virile",
          id: "IncreasedLife8",
          level: 64,
          lines: ["+(70-79) to maximum Life"],
          weight: 1000,
        },
      ],
    },
    {
      affix_type: "prefix",
      display_label: "+(45-55) to maximum Life",
      group: "IncreasedLife",
      mod_tags: ["resource", "life"],
      source: "master",
      tiers: [
        {
          affix_name: "Upgraded",
          id: "MasterLife3",
          level: 50,
          lines: ["+(45-55) to maximum Life"],
          weight: 1,
        },
      ],
    },
    {
      affix_type: "suffix",
      display_label: "+(43-50) to Strength",
      group: "Strength",
      mod_tags: ["attribute"],
      source: "explicit",
      tiers: [
        {
          affix_name: "of the Titan",
          id: "Strength8",
          level: 84,
          lines: ["+(43-50) to Strength"],
          weight: 1000,
        },
      ],
    },
  ],
  item_id: 1,
  item_level: 84,
  max_prefixes: 3,
  max_suffixes: 3,
  prefix_count: 0,
  suffix_count: 1,
  total_groups: 3,
  truncated: false,
};

type FetchMock = ReturnType<
  typeof vi.fn<(itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>>
>;
type ApplyMock = ReturnType<
  typeof vi.fn<(itemId: number, request: ApplyAffixRequest) => Promise<boolean>>
>;

function renderPicker(
  options: {
    readonly availableItemAffixes?: FetchMock;
    readonly craft?: Partial<ItemCraftState>;
    readonly open?: boolean;
  } = {},
): {
  readonly availableItemAffixes: FetchMock;
  readonly onApplyAffix: ApplyMock;
  readonly rerenderCraft: (craft: Partial<ItemCraftState>) => void;
} {
  const availableItemAffixes =
    options.availableItemAffixes ??
    vi
      .fn<(itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>>()
      .mockResolvedValue(SAMPLE_POOL);
  const onApplyAffix = vi
    .fn<(itemId: number, request: ApplyAffixRequest) => Promise<boolean>>()
    .mockResolvedValue(true);
  function buildElement(craft?: Partial<ItemCraftState>): ReturnType<typeof AffixPicker> {
    return (
      <AffixPicker
        game="poe1"
        loaded
        buildRevision={1}
        itemId={1}
        craftState={makeCraftState(craft)}
        disabled={false}
        open={options.open}
        debounceMs={0}
        availableItemAffixes={availableItemAffixes}
        onApplyAffix={onApplyAffix}
      />
    );
  }
  const view = render(buildElement(options.craft));
  return {
    availableItemAffixes,
    onApplyAffix,
    rerenderCraft: (craft) => {
      view.rerender(buildElement(craft));
    },
  };
}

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
    expect(availableItemAffixes).toHaveBeenLastCalledWith(1, {
      affix_type: "prefix",
      search: "life",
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

  it("gates affix pool crafting on Unique, Corrupted, and Mirrored items", () => {
    const { availableItemAffixes, rerenderCraft } = renderPicker({ craft: { rarity: "UNIQUE" } });
    expect(screen.queryByRole("button", { name: "Add Affix" })).toBeNull();
    expect(screen.getByRole("status").textContent).toMatch(/Unique items/u);

    rerenderCraft({ corrupted: true });
    expect(screen.getByRole("status").textContent).toMatch(/Corrupted items/u);

    rerenderCraft({ mirrored: true });
    expect(screen.getByRole("status").textContent).toMatch(/Mirrored items/u);
    expect(availableItemAffixes).not.toHaveBeenCalled();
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
