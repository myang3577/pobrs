// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable unicorn/no-null */
import type {
  AffixQuery,
  ApplyAffixRequest,
  ItemAffixPool,
  ItemCraftState,
} from "../../../../../backend/types";
import { AffixPicker } from "./AffixPicker";
import { render } from "@testing-library/react";
import { vi } from "vitest";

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
  sources: ["explicit", "master"],
  suffix_count: 1,
  total_groups: 3,
  truncated: false,
};

type ApplyMock = ReturnType<
  typeof vi.fn<(itemId: number, request: ApplyAffixRequest) => Promise<boolean>>
>;

function renderPicker(
  options: {
    readonly availableItemAffixes?: (itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>;
    readonly craft?: Partial<ItemCraftState>;
    readonly open?: boolean;
  } = {},
): {
  readonly availableItemAffixes: (itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>;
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
        loaded
        buildRevision={1}
        itemId={1}
        craftState={makeCraftState(craft)}
        disabled={false}
        open={options.open}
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

export { SAMPLE_POOL, renderPicker };
