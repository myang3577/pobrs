// Null mirrors the Rust `Option` values of the IPC payload.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { ImbuedSupportField } from "./ImbuedSupportField";
import type { Mock } from "vitest";
import { SkillGroupCard } from "../SkillGroupCard";
import type { SkillGroupView } from "../../../backend/types";
import { hasImbuedElsewhere } from "./imbued-slot";
import { renderSkillGroupCard } from "../../../testing/fixtures/skill-group-card";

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
    item_sockets: null,
    label: null,
    main_active_skill: 1,
    main_active_skill_calcs: 1,
    optimise_sockets: "hidden",
    slot,
    socket_matches: [],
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

const SUPPORTS = {
  error: undefined,
  items: [
    {
      can_imbue: true,
      color: "str",
      default_level: 20,
      gem_id: "Metadata/Items/Gems/SupportGemArrogance",
      is_exceptional: false,
      is_support: true,
      level_requirement: 1,
      listing: "listed",
      name: "Arrogance Support",
      skill_id: "SupportArrogance",
      tags: ["support"],
    },
  ],
  status: "ready",
} as const;

function renderField(disabled: boolean, imbuedSupport: string | null = null): Mock {
  const onSet = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  render(
    <ImbuedSupportField
      groupIndex={0}
      groupTitle="Aura"
      imbuedSupport={imbuedSupport}
      disabled={disabled}
      gems={SUPPORTS}
      onSetImbuedSupport={onSet}
    />,
  );
  return onSet;
}

describe(ImbuedSupportField, () => {
  it("sets a support when the user picks one and keeps other text out", async () => {
    const onSet = renderField(false);
    const input = screen.getByLabelText<HTMLInputElement>("Imbued support of Aura");
    expect(input.disabled).toBe(false);
    expect(screen.queryByRole("button", { name: "Set imbued support of Aura" })).toBeNull();

    fireEvent.change(input, { target: { value: "Arrow" } });
    fireEvent.blur(input);
    expect(onSet).not.toHaveBeenCalled();
    expect(input.value).toBe("");

    fireEvent.change(input, { target: { value: "arrogance support" } });
    await vi.waitFor(() => {
      expect(onSet).toHaveBeenCalledExactlyOnceWith(0, "Arrogance Support");
    });
  });

  it("removes the support with x or a blank field", async () => {
    const onSet = renderField(false, "Arrogance Support");
    const remove = screen.getByRole("button", { name: "Remove imbued support of Aura" });
    expect([remove.textContent, remove.title]).toStrictEqual(["x", "Remove this imbued support."]);
    fireEvent.click(remove);
    const input = screen.getByLabelText<HTMLInputElement>("Imbued support of Aura");
    fireEvent.change(input, { target: { value: " " } });
    fireEvent.keyDown(input, { key: "Enter" });
    await vi.waitFor(() => {
      expect(onSet.mock.calls).toStrictEqual([
        [0, null],
        [0, null],
      ]);
    });
  });

  it("is disabled and explains why without a slot or with another imbued support", () => {
    renderField(true);
    const input = screen.getByLabelText<HTMLInputElement>("Imbued support of Aura");
    expect(input.disabled).toBe(true);
    expect(input.title).toContain('"Socketed in" item must be set');
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Remove imbued support of Aura" })
        .disabled,
    ).toBe(true);
  });
});

const USER_GROUP: SkillGroupView = {
  ...group("Helmet", null),
  display_label: "Granted",
  label: "Granted",
};
const ITEM_GROUP: SkillGroupView = { ...USER_GROUP, source: "Item:3:Skull" };

describe(SkillGroupCard, () => {
  it("hides the imbued support control for a group from an item", () => {
    renderSkillGroupCard(ITEM_GROUP);
    expect(screen.queryByLabelText("Imbued support of Granted")).toBeNull();
  });

  it("shows the imbued support control for a group without a source", () => {
    renderSkillGroupCard(USER_GROUP);
    expect(screen.getByText(/Imbued Support:/u)).toBeDefined();
  });

  it("disables the imbued support control for a group without a slot", () => {
    renderSkillGroupCard({ ...USER_GROUP, slot: null });
    expect(screen.getByLabelText<HTMLInputElement>("Imbued support of Granted").disabled).toBe(
      true,
    );
  });
});
