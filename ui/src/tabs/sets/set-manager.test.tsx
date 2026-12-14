import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { BuildSetControls } from "./BuildSetControls";
import { BuildSetSelector } from "./BuildSetSelector";
import { SetManager } from "./manager/SetManager";
import type { SetOperations } from "./manager/set-prompts";
import { createElement } from "react";
import { createMockClient } from "../../backend/mock-backend";
import { createSetEdits } from "./set-edits";
import { dragSet } from "./set-test-support";

const DEFAULT = { id: 1, title: "A" };
const SETS = [DEFAULT, { id: 7, title: "B" }, { id: 3, title: "C" }];
const SECOND_POSITION = 2;
const THIRD_POSITION = 3;

function button(name: string): HTMLElement {
  return screen.getByRole("button", { name });
}

function manager(name: string): HTMLElement {
  return screen.getByRole("dialog", { name });
}

function renderSets(kind: "skill_set" | "config_set", label: string): void {
  const edit = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  const edits = createSetEdits(createMockClient(), edit);
  render(
    createElement(BuildSetControls, {
      active: DEFAULT.id,
      edits,
      kind,
      label,
      onSelect: edit,
      sets: SETS,
    }),
  );
  fireEvent.click(button("Manage..."));
}

describe("set managers", () => {
  it("keeps Manage available when the skill set dropdown is disabled", () => {
    render(
      createElement(BuildSetSelector, {
        active: DEFAULT.id,
        disabled: true,
        label: "Skill set:",
        onManage: vi.fn<() => void>(),
        onSelect: vi.fn<() => Promise<boolean>>(),
        sets: [DEFAULT],
      }),
    );
    expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "Skill set:" }).disabled).toBe(
      true,
    );
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Manage..." }).disabled).toBe(
      false,
    );
  });

  it("asks for a name before creating and copying skill sets", () => {
    expect.hasAssertions();
    renderSets("skill_set", "Skill set:");
    const list = manager("Manage Skill Sets");
    expect(
      within(list)
        .getAllByRole("button")
        .map((entry) => entry.textContent),
    ).toStrictEqual(["Copy", "Delete", "New", "Rename", "Done"]);
    fireEvent.click(button("New"));
    expect(screen.getByLabelText<HTMLInputElement>("Enter name for new skill set:").value).toBe(
      "New Skill Set",
    );
    fireEvent.click(button("Cancel"));
    fireEvent.click(within(manager("Manage Skill Sets")).getByRole("option", { name: "B" }));
    fireEvent.click(button("Copy"));
    expect(screen.getByLabelText<HTMLInputElement>("Enter name for this skill set:").value).toBe(
      "B",
    );
  });

  it("opens config rename and delete prompts from the selected row's keys", () => {
    renderSets("config_set", "Config Set");
    const list = manager("Manage Config Sets");
    fireEvent.keyDown(within(list).getByRole("option", { name: "B" }), { key: "F2" });
    expect(manager("Rename Config Set")).toBeDefined();
    fireEvent.click(button("Cancel"));
    const reopened = manager("Manage Config Sets");
    fireEvent.keyDown(within(reopened).getByRole("option", { name: "B" }), { key: "Delete" });
    expect(screen.getByText("Are you sure you want to delete 'B'?")).toBeDefined();
  });

  it("moves sets by their list positions even when their IDs are out of order", () => {
    const done = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    const onMove = vi.fn<SetOperations["onMove"]>().mockResolvedValue(true);
    render(
      createElement(SetManager, {
        manager: {
          active: DEFAULT.id,
          handleClose: vi.fn<() => void>(),
          kind: "skill_set",
          onSelect: done,
          operations: { onCreate: done, onDelete: done, onDuplicate: done, onMove, onRename: done },
          sets: SETS,
        },
      }),
    );
    const source = screen.getByRole("option", { name: "B" });
    const target = screen.getByRole("option", { name: "C" });
    dragSet(source, target);
    expect(onMove).toHaveBeenCalledWith("skill_set", SECOND_POSITION, THIRD_POSITION);
  });
});
