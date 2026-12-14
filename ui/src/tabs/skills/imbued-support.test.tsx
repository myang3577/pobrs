// Null mirrors the Rust `Option` values of the IPC payload.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { ImbuedSupportField } from "./ImbuedSupportField";
import { SkillGroupCard } from "./SkillGroupCard";
import type { SkillGroupView } from "../../backend/types";
import { hasImbuedElsewhere } from "./imbued-slot";
import { noGemStates } from "../../testing/fixtures/gems";
import { stubRanker } from "../../testing/test-support";

function group(slot: string | null, imbuedSupport: string | null): SkillGroupView {
  return {
    active_skill_gems: [],
    active_skill_part_counts: [],
    active_skills: [],
    display_label: "<No active skills>",
    enabled: true,
    gems: [],
    granted_by: null,
    group_count: null,
    imbued_support: imbuedSupport,
    include_in_full_dps: false,
    is_persistent_buff: false,
    label: null,
    main_active_skill: 1,
    main_active_skill_calcs: 1,
    optimise_sockets: "hidden",
    slot,
    source: null,
    spirit_reservation_active: null,
    spirit_reserved_flat: null,
    spirit_reserved_percent: null,
    weapon_sets: null,
  };
}

describe(hasImbuedElsewhere, () => {
  it("blocks a group without one when another group in its slot has one", () => {
    const groups = [group("Helmet", "Arrogance Support"), group("Helmet", null)];
    expect(hasImbuedElsewhere(groups, 1)).toBe(true);
  });

  it("does not block the holder, other slots, or groups without a slot", () => {
    const groups = [
      group("Helmet", "Arrogance Support"),
      group("Helmet", null),
      group("Boots", null),
      group(null, null),
    ];
    expect(hasImbuedElsewhere(groups, 0)).toBe(false);
    expect(hasImbuedElsewhere(groups, 2)).toBe(false);
    expect(hasImbuedElsewhere(groups, 3)).toBe(false);
    expect(hasImbuedElsewhere(groups, 9)).toBe(false);
  });
});

const NO_GEMS = { error: undefined, items: [], status: "ready" } as const;

function renderField(blocked: boolean): void {
  render(
    <ImbuedSupportField
      groupIndex={0}
      groupTitle="Aura"
      imbuedSupport={null}
      blocked={blocked}
      gems={NO_GEMS}
      onSetImbuedSupport={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
    />,
  );
}

describe(ImbuedSupportField, () => {
  it("is editable when the slot has no other imbued support", () => {
    renderField(false);
    expect(screen.getByLabelText<HTMLInputElement>("Imbued support of Aura").disabled).toBe(false);
  });

  it("disables the input and Set when another group holds the imbued support", () => {
    renderField(true);
    expect(screen.getByLabelText<HTMLInputElement>("Imbued support of Aura").disabled).toBe(true);
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Set imbued support of Aura" })
        .disabled,
    ).toBe(true);
  });
});

const USER_GROUP: SkillGroupView = { ...group("Helmet", null), label: "Granted" };
const ITEM_GROUP: SkillGroupView = { ...USER_GROUP, source: "Item:3:Skull" };

function renderCard(view: SkillGroupView): void {
  const action = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  render(
    <SkillGroupCard
      group={view}
      groupIndex={0}
      game="poe1"
      gems={NO_GEMS}
      ranker={stubRanker("poe1")}
      slotImbuedElsewhere={false}
      onToggleGroup={action}
      onSetMain={action}
      loadGemStates={noGemStates}
      onToggleGem={action}
      onSetFullDps={action}
      onSetImbuedSupport={action}
      onRemoveGroup={action}
      onOptimiseSockets={action}
      onUpdateGroup={action}
      onAddGem={action}
      onRemoveGem={action}
      onUpdateGem={action}
      onSetGemSkillPart={action}
    />,
  );
}

describe(SkillGroupCard, () => {
  it("hides the imbued support control for a group from an item", () => {
    renderCard(ITEM_GROUP);
    expect(screen.queryByLabelText("Imbued support of Granted")).toBeNull();
  });

  it("shows the imbued support control for a group without a source", () => {
    renderCard(USER_GROUP);
    expect(screen.getByLabelText("Imbued support of Granted")).toBeDefined();
  });
});
