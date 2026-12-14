// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import { openTab, renderLoadedPoe1 } from "../../../testing/test-support";

describe("gem slots of the Skills tab", () => {
  it("adds a gem in the slot after the last gem and replaces a gem in its slot", async () => {
    const client = await renderLoadedPoe1();
    openTab("Skills");
    const addGem = vi.spyOn(client, "addGem");
    const replaceGem = vi.spyOn(client, "replaceGem");
    const added = screen.getByRole("combobox", { name: "Gem name for Main" });
    fireEvent.focus(added);
    fireEvent.change(added, { target: { value: "Fireball" } });
    await screen.findByRole("option", { name: "Fireball" });
    fireEvent.keyDown(added, { key: "Enter" });
    await screen.findByRole("combobox", { name: "Gem name of Fireball" });
    expect(addGem).toHaveBeenCalledExactlyOnceWith({
      gemId: "Gems/Fireball",
      groupIndex: 0,
      nameSpec: "Fireball",
      skillId: "Fireball",
    });
    expect(screen.getByRole("combobox", { name: "Gem name for Main" })).toHaveProperty("value", "");

    const replaced = screen.getByRole("combobox", { name: "Gem name of Fireball" });
    fireEvent.focus(replaced);
    fireEvent.change(replaced, { target: { value: "Arc" } });
    await screen.findByRole("option", { name: "Arc" });
    fireEvent.keyDown(replaced, { key: "Enter" });
    await screen.findByRole("combobox", { name: "Gem name of Arc" });
    expect(replaceGem).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ gemId: "Gems/Arc", gemIndex: 2, groupIndex: 0 }),
    );
  });
});
