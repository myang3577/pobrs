// Set IDs and positions read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { SetKind } from "../../backend/types";
import { SetSelector } from "./SetSelector";
import { createElement } from "react";

describe("set selector move buttons", () => {
  it("move the active set by its position, not by its ID", () => {
    const onMove = vi.fn<(kind: SetKind, from: number, to: number) => Promise<boolean>>();
    const done = vi.fn<() => Promise<boolean>>();
    render(
      createElement(SetSelector, {
        active: 7,
        kind: "skill_set",
        label: "Skill Set",
        onCreate: done,
        onDelete: done,
        onDuplicate: done,
        onMove,
        onRename: done,
        onSelect: done,
        sets: [
          { id: 1, title: "A" },
          { id: 7, title: "B" },
          { id: 3, title: "C" },
        ],
      }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Move Skill Set up" }));
    fireEvent.click(screen.getByRole("button", { name: "Move Skill Set down" }));
    expect(onMove.mock.calls).toStrictEqual([
      ["skill_set", 2, 1],
      ["skill_set", 2, 3],
    ]);
  });
});
