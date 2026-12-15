// Node IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { currentBuild, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { Game } from "../../../backend/types";
import { ResetTreeControl } from "./ResetTreeControl";
import { createElement } from "react";
import { installFakeCanvas } from "../../../testing/fake-canvas";
import { selectTreeSpec } from "../../../tabs/sets/set-test-support";

interface Handlers {
  readonly onReset: ReturnType<typeof vi.fn<() => void>>;
  readonly onRemoveTattoos: ReturnType<typeof vi.fn<() => void>>;
}

function renderControl(game: Game): Handlers {
  const handlers = { onRemoveTattoos: vi.fn<() => void>(), onReset: vi.fn<() => void>() };
  render(createElement(ResetTreeControl, { game, ...handlers }));
  return handlers;
}

function buttonNames(popup: HTMLElement): readonly string[] {
  return within(popup)
    .getAllByRole("button")
    .map((button) => button.textContent);
}

describe(ResetTreeControl, () => {
  it("opens the PoE 1 Reset Tree/Tattoos popup of upstream", () => {
    const handlers = renderControl("poe1");
    fireEvent.click(screen.getByRole("button", { name: "Reset Tree/Tattoos" }));
    const popup = screen.getByRole("dialog", { name: "Reset Tree/Tattoos" });
    expect(
      within(popup).getByText(
        "Warning: resetting your passive tree or removing all tattoos cannot be undone.",
      ),
    ).toBeDefined();
    expect(buttonNames(popup)).toStrictEqual(["Reset Tree", "Remove All Tattoos", "Cancel"]);

    fireEvent.click(within(popup).getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(handlers.onReset).not.toHaveBeenCalled();
  });

  it("removes all tattoos from the PoE 1 popup", () => {
    const handlers = renderControl("poe1");
    fireEvent.click(screen.getByRole("button", { name: "Reset Tree/Tattoos" }));
    fireEvent.click(screen.getByRole("button", { name: "Remove All Tattoos" }));
    expect(handlers.onRemoveTattoos).toHaveBeenCalledExactlyOnceWith();
    expect(handlers.onReset).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("opens the PoE 2 Reset Tree popup of upstream", () => {
    const handlers = renderControl("poe2");
    fireEvent.click(screen.getByRole("button", { name: "Reset Tree" }));
    const popup = screen.getByRole("dialog", { name: "Reset Tree" });
    expect(
      within(popup).getByText("Warning: resetting your passive tree cannot be undone."),
    ).toBeDefined();
    expect(buttonNames(popup)).toStrictEqual(["Reset", "Cancel"]);

    fireEvent.click(within(popup).getByRole("button", { name: "Reset" }));
    expect(handlers.onReset).toHaveBeenCalledExactlyOnceWith();
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("tree reset", () => {
  it("resets the tree from the popup, and undo restores it", async () => {
    installFakeCanvas();
    const client = await renderLoadedPoe1();
    openTab("Tree");
    const before = await currentBuild(client);
    fireEvent.click(await screen.findByRole("button", { name: "Reset Tree/Tattoos" }));
    fireEvent.click(screen.getByRole("button", { name: "Reset Tree" }));
    await vi.waitFor(async () => {
      const reset = await currentBuild(client);
      expect(reset.allocated_nodes).toStrictEqual([1]);
    });
    const restored = await client.undoBuild();
    expect(restored.allocated_nodes).toStrictEqual(before.allocated_nodes);
  });

  it("dismisses the reset confirmation when switching tree specs", async () => {
    installFakeCanvas();
    await renderLoadedPoe1();
    openTab("Tree");
    const name = "Reset Tree/Tattoos";
    fireEvent.click(await screen.findByRole("button", { name }));
    expect(screen.getByRole("dialog", { name })).toBeDefined();

    selectTreeSpec("second");
    await vi.waitFor(() => {
      expect(screen.queryByRole("dialog", { name })).toBeNull();
    });
    expect(screen.getByRole("button", { name })).toBeDefined();
  });
});
