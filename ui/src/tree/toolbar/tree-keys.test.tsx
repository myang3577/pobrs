// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Pan distances of zero read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { PAN_STEP, handleTreeKey } from "./tree-keys";
import { describe, expect, it } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import { nodePoint, openTab, renderLoadedPoe1 } from "../../testing/test-support";
import type { KeyboardEvent } from "react";
import type { TreeKeyActions } from "./tree-keys";

/** Actions that log their name and arguments. */
function loggedActions(log: string[]): TreeKeyActions {
  return {
    onEscape: () => {
      log.push("escape");
    },
    onFocusSearch: () => {
      log.push("search");
    },
    onPan: (dx, dy) => {
      log.push(`pan ${dx} ${dy}`);
    },
    onReset: () => {
      log.push("reset");
    },
    onZoomIn: () => {
      log.push("in");
    },
    onZoomOut: () => {
      log.push("out");
    },
  };
}

/** Presses `key` on a canvas. Returns whether the default action was prevented. */
function press(key: string, actions: TreeKeyActions, init: object = {}): boolean {
  const target = document.createElement("canvas");
  let prevented = false;
  const event = {
    altKey: false,
    ctrlKey: false,
    currentTarget: target,
    key,
    metaKey: false,
    preventDefault: (): void => {
      prevented = true;
    },
    target,
    ...init,
  };
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion
  handleTreeKey(event as unknown as KeyboardEvent<HTMLElement>, actions);
  return prevented;
}

describe("tree key mapping", () => {
  it("maps arrows, zoom, reset, search, and Escape keys to their actions", () => {
    const log: string[] = [];
    const actions = loggedActions(log);
    const keys = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "+", "=", "-", "0", "/"];
    const prevented = [...keys, "Escape"].map((key) => press(key, actions));

    expect(prevented.every(Boolean)).toBe(true);
    expect(log).toStrictEqual([
      `pan ${PAN_STEP} 0`,
      `pan ${-PAN_STEP} 0`,
      `pan 0 ${PAN_STEP}`,
      `pan 0 ${-PAN_STEP}`,
      "in",
      "in",
      "out",
      "reset",
      "search",
      "escape",
    ]);
  });

  it("ignores other keys, modified keys, and keys from other elements", () => {
    const log: string[] = [];
    const actions = loggedActions(log);
    const prevented = [
      press("a", actions),
      press("0", actions, { metaKey: true }),
      press("0", actions, { ctrlKey: true }),
      press("0", actions, { target: document.createElement("input") }),
    ];

    expect(prevented).toStrictEqual([false, false, false, false]);
    expect(log).toStrictEqual([]);
  });
});

describe("tree canvas keyboard navigation", () => {
  it("pans, zooms, and resets the view from the focused canvas", async () => {
    await renderLoadedPoe1();
    openTab("Tree");
    const canvas = await screen.findByLabelText("Passive tree");
    const point = await nodePoint("keystone");
    fireEvent.mouseMove(canvas, point);
    await screen.findByRole("tooltip");

    canvas.focus();
    fireEvent.keyDown(canvas, { key: "ArrowRight" });
    fireEvent.mouseMove(canvas, point);
    const afterPan = screen.queryByRole("tooltip");
    fireEvent.keyDown(canvas, { key: "0" });
    fireEvent.mouseMove(canvas, point);
    await screen.findByRole("tooltip");
    fireEvent.keyDown(canvas, { key: "+" });
    fireEvent.keyDown(canvas, { key: "+" });
    fireEvent.mouseMove(canvas, point);

    expect(canvas.tabIndex).toBe(0);
    expect(afterPan).toBeNull();
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("focuses the search with / and clears it with Escape, without stealing typed keys", async () => {
    await renderLoadedPoe1();
    openTab("Tree");
    const canvas = await screen.findByLabelText("Passive tree");
    const search = screen.getByLabelText<HTMLInputElement>("Search nodes");

    canvas.focus();
    fireEvent.keyDown(canvas, { key: "/" });
    const focused = document.activeElement;
    fireEvent.change(search, { target: { value: "life" } });
    const typed = ["0", "/", "Escape"].map((key) => fireEvent.keyDown(search, { key }));
    const kept = search.value;
    canvas.focus();
    const escaped = fireEvent.keyDown(canvas, { key: "Escape" });

    expect(focused).toBe(search);
    expect(typed).toStrictEqual([true, true, true]);
    expect(kept).toBe("life");
    expect(escaped).toBe(false);
    expect(search.value).toBe("");
  });

  it("closes an open mastery selector with Escape on the focused canvas", async () => {
    await renderLoadedPoe1();
    openTab("Tree");
    const canvas = await screen.findByLabelText("Passive tree");
    const point = await nodePoint("mastery");
    fireEvent.mouseDown(canvas, { ...point, button: 0 });
    fireEvent.mouseUp(canvas, { ...point, button: 0 });
    await screen.findByRole("complementary", { name: "Mastery effects for mastery 9" });

    canvas.focus();
    fireEvent.keyDown(canvas, { key: "Escape" });

    expect(document.activeElement).toBe(canvas);
    expect(screen.queryByRole("complementary", { name: /Mastery effects/u })).toBeNull();
  });
});
