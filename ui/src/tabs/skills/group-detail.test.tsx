import { describe, expect, it, vi } from "vitest";
import { plainGem, plainGroup } from "../../testing/fixtures/gems";
import type { SkillGroupView } from "../../backend/types";
import { renderSkillGroupCard } from "../../testing/fixtures/skill-group-card";
import { screen } from "@testing-library/react";

function granted(source: string, name: string): SkillGroupView {
  return {
    ...plainGroup("Granted", [{ ...plainGem("Doom Blast"), is_granted: true }]),
    granted_by: { name },
    slot: "Helmet",
    source,
  };
}

describe("item sockets row", () => {
  it("shows the sockets of the slot item with Optimise Sockets right of them", () => {
    const group: SkillGroupView = {
      ...plainGroup("Main", [plainGem("Cleave")]),
      item_sockets: { kind: "sockets", line: "R=G  B" },
      optimise_sockets: "enabled",
      slot: "Helmet",
    };
    renderSkillGroupCard(group, { game: "poe1" });
    const button = screen.getByRole("button", { name: "Optimise sockets of Main" });
    expect(button.parentElement?.textContent).toContain("Item sockets: R=G  B");
  });

  it("says when the slot item cannot have sockets", () => {
    const group: SkillGroupView = {
      ...plainGroup("Main", [plainGem("Cleave")]),
      item_sockets: { kind: "cannot_have_sockets" },
      slot: "Amulet",
    };
    renderSkillGroupCard(group, { game: "poe1" });
    expect(screen.getByText("Item sockets: This item cannot have sockets")).toBeDefined();
    expect(screen.queryByRole("button", { name: "Optimise sockets of Main" })).toBeNull();
  });
});

describe("source note", () => {
  it("names the skill and the item, and hides the gem slots in PoE 1", async () => {
    renderSkillGroupCard(granted("Item:4:Doom Crown", "Doom Crown"), { game: "poe1" });
    const note = await screen.findByText(/This is a special group created for the 'Doom Blast'/u);
    expect(note.textContent).toContain("which is being provided by 'Doom Crown'.");
    expect(note.textContent).toContain("it will disappear if you un-equip the item.");
    expect(note.textContent).toContain("any other group socketed into 'Doom Crown'");
    expect(screen.queryByRole("table")).toBeNull();
  });

  it("drops the support paragraph for a passive or a skill without supports", async () => {
    renderSkillGroupCard(granted("Tree:12:Profane Bloom", "Profane Bloom"), { game: "poe1" });
    const note = await screen.findByText(/un-allocate the node\./u);
    expect(note.textContent).not.toContain("socketed into");
  });

  it("drops the support paragraph when the item skill takes no supports", async () => {
    const states = { active_skills: [], gems: [], no_supports: true } as const;
    renderSkillGroupCard(granted("Item:4:Doom Crown", "Doom Crown"), { game: "poe1", states });
    await vi.waitFor(() => {
      expect(screen.getByText(/un-equip the item\./u).textContent).not.toContain("socketed into");
    });
  });

  it("lists the explosion sources in both games and has no note for Config", async () => {
    const states = { active_skills: [], explode_sources: ["Inpulsa's Broken Heart"], gems: [] };
    renderSkillGroupCard(granted("Explode", "Enemy explosions"), { game: "poe2", states });
    const note = await screen.findByText(/enemy explosion effect/u);
    await vi.waitFor(() => {
      expect(note.textContent).toContain("\tInpulsa's Broken Heart");
    });
    expect(screen.queryByRole("table")).toBeNull();
  });

  it("shows the support slots of a PoE 2 item group without a note", () => {
    renderSkillGroupCard(granted("Item:4:Doom Crown", "Doom Crown"), { game: "poe2" });
    expect(screen.queryByText(/special group/u)).toBeNull();
    expect(screen.getByRole("table")).toBeDefined();
  });

  it("has no note for a Config group", () => {
    renderSkillGroupCard(granted("Config", "Custom Modifiers"), { game: "poe1" });
    expect(screen.queryByText(/special group/u)).toBeNull();
  });
});
