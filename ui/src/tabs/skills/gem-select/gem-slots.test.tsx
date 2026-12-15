// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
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

  it("keeps the focus in the gem box of a slot when its gem is added or replaced", async () => {
    await renderLoadedPoe1();
    openTab("Skills");
    const box = screen.getByRole("combobox", { name: "Gem name for Main" });
    act(() => {
      box.focus();
    });
    fireEvent.change(box, { target: { value: "Fireball" } });
    await screen.findByRole("option", { name: "Fireball" });
    fireEvent.keyDown(box, { key: "Enter" });
    const added = await screen.findByRole("combobox", { name: "Gem name of Fireball" });
    expect(added).toBe(box);
    expect(document.activeElement).toBe(box);

    fireEvent.change(box, { target: { value: "Arc" } });
    await screen.findByRole("option", { name: "Arc" });
    fireEvent.keyDown(box, { key: "Enter" });
    const replaced = await screen.findByRole("combobox", { name: "Gem name of Arc" });
    expect(replaced).toBe(box);
    expect(document.activeElement).toBe(box);
    expect(box.getAttribute("aria-expanded")).toBe("false");
  });

  it("draws the open gem list over the page, so the group detail does not clip it", async () => {
    await renderLoadedPoe1();
    openTab("Skills");
    const box = screen.getByRole("combobox", { name: "Gem name for Main" });
    fireEvent.focus(box);
    const list = await screen.findByRole("listbox", { name: "Gem name for Main gems" });
    expect(list.closest(".skills-detail")).toBeNull();
    expect(list.closest(".anchored-layer")?.parentElement).toBe(document.body);
    fireEvent.change(box, { target: { value: "Fireball" } });
    await screen.findByRole("option", { name: "Fireball" });
    fireEvent.keyDown(box, { key: "ArrowDown" });
    expect(within(list).getByRole("option", { selected: true }).textContent).toBe("Fireball");
  });
});
