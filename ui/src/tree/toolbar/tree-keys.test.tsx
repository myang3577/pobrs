// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Pan distances of zero and null ascendancy names mirror IPC payloads.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { PAN_STEP, handleDocumentTreeKey, handleTreeKey } from "./tree-keys";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import { nodePoint, openTab, renderLoadedPoe1 } from "../../testing/test-support";
import type { KeyboardEvent } from "react";
import type { TreeKeyActions } from "./tree-keys";
import type { TreeNodeView } from "../../backend/types";
import { formatPassiveNodeText } from "./node-copy";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Actions that log their name and arguments. */
function loggedActions(log: string[], hasHoveredNode = true): TreeKeyActions {
  return {
    onCopyHoveredNode: () => {
      if (!hasHoveredNode) {
        return false;
      }
      log.push("copy");
      return true;
    },
    onEscape: () => {
      log.push("escape");
    },
    onFocusSearch: () => {
      log.push("search");
    },
    onManageSpecs: () => {
      log.push("manage");
    },
    onPan: (dx, dy) => {
      log.push(`pan ${dx} ${dy}`);
    },
    onReset: () => {
      log.push("reset");
    },
    onStepSpec: (step) => {
      log.push(`spec ${step}`);
    },
    onTogglePower: () => {
      log.push("power");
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
  it("maps arrows, zoom, PageUp/PageDown, P, reset, search, and Escape keys to their actions", () => {
    const log: string[] = [];
    const actions = loggedActions(log);
    const keys = [
      "ArrowLeft",
      "ArrowRight",
      "ArrowUp",
      "ArrowDown",
      "+",
      "=",
      "-",
      "PageUp",
      "PageDown",
      "p",
      "P",
      "0",
      "/",
    ];
    const prevented = [...keys, "Escape"].map((key) => press(key, actions));

    expect(prevented.every(Boolean)).toBe(true);
    expect(log).toStrictEqual([
      `pan ${PAN_STEP} 0`,
      `pan ${-PAN_STEP} 0`,
      "spec -1",
      "spec 1",
      "in",
      "in",
      "out",
      "in",
      "out",
      "power",
      "power",
      "reset",
      "search",
      "escape",
    ]);
  });

  it("focuses the search with Ctrl+F and opens the spec manager with Ctrl+M, like upstream", () => {
    const log: string[] = [];
    const actions = loggedActions(log);
    const prevented = [
      press("f", actions, { ctrlKey: true }),
      press("F", actions, { metaKey: true }),
      press("m", actions, { ctrlKey: true }),
      press("m", actions, { ctrlKey: true, shiftKey: true }),
      press("ArrowUp", actions, { shiftKey: true }),
    ];
    const bodyEvent = new KeyboardEvent("keydown", { cancelable: true, ctrlKey: true, key: "m" });
    Object.defineProperty(bodyEvent, "target", { value: document.body });
    handleDocumentTreeKey(bodyEvent, actions);
    const downEvent = new KeyboardEvent("keydown", { cancelable: true, key: "ArrowDown" });
    Object.defineProperty(downEvent, "target", { value: document.body });
    handleDocumentTreeKey(downEvent, actions);

    expect(prevented).toStrictEqual([true, true, true, false, false]);
    expect(log).toStrictEqual(["search", "search", "manage", "manage", "spec 1"]);
  });

  it("handles Ctrl+C and Cmd+C when hovering a node and passes through otherwise", () => {
    const log: string[] = [];
    const withHover = loggedActions(log, true);
    const noHover = loggedActions(log, false);
    const results = [
      press("c", withHover, { ctrlKey: true }),
      press("C", withHover, { metaKey: true }),
      press("c", noHover, { ctrlKey: true }),
      press("c", withHover, { ctrlKey: true, shiftKey: true }),
    ];

    expect(results).toStrictEqual([true, true, false, false]);
    expect(log).toStrictEqual(["copy", "copy"]);
  });

  it("ignores document shortcuts inside text inputs and formats passive node text", () => {
    const log: string[] = [];
    const actions = loggedActions(log);
    const input = document.createElement("input");
    const inputEvent = new KeyboardEvent("keydown", { cancelable: true, key: "p" });
    Object.defineProperty(inputEvent, "target", { value: input });
    handleDocumentTreeKey(inputEvent, actions);
    const bodyEvent = new KeyboardEvent("keydown", { cancelable: true, key: "p" });
    Object.defineProperty(bodyEvent, "target", { value: document.body });
    handleDocumentTreeKey(bodyEvent, actions);

    const sample: TreeNodeView = {
      ascendancy: false,
      ascendancy_name: null,
      granted_skills: [],
      id: 10,
      kind: "notable",
      mastery_effects: [],
      name: "Heart of Oak",
      recipe: ["SepiaOil", "AmberOil"],
      reminder_text: ["(Life regeneration applies continuously)"],
      stats: ["+10% to maximum Life"],
      threshold_attributes: [],
      unsupported_lines: [],
      x: 0,
      y: 0,
    };
    expect(log).toStrictEqual(["power"]);
    expect(formatPassiveNodeText(sample)).toBe(
      "Heart of Oak\n+10% to maximum Life\nRecipe: SepiaOil, AmberOil\n(Life regeneration applies continuously)",
    );
  });

  it("ignores other keys, modified keys, repeated P presses, and keys from other elements", () => {
    const log: string[] = [];
    const actions = loggedActions(log);
    const repeatedDoc = new KeyboardEvent("keydown", { cancelable: true, key: "p", repeat: true });
    Object.defineProperty(repeatedDoc, "target", { value: document.body });
    handleDocumentTreeKey(repeatedDoc, actions);
    const prevented = [
      press("a", actions),
      press("p", actions, { repeat: true }),
      press("0", actions, { metaKey: true }),
      press("0", actions, { ctrlKey: true }),
      press("0", actions, { target: document.createElement("input") }),
    ];

    expect(prevented).toStrictEqual([false, false, false, false, false]);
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

  it("toggles node power with P and copies hovered node text with Ctrl+C", async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue();
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText },
    });
    await renderLoadedPoe1();
    openTab("Tree");
    const canvas = await screen.findByLabelText("Passive tree");
    const powerSelect = screen.getByLabelText<HTMLSelectElement>("Power");
    const point = await nodePoint("keystone");

    canvas.focus();
    fireEvent.keyDown(canvas, { key: "p" });
    expect(powerSelect.value).toBe("offence_defence");
    fireEvent.keyDown(canvas, { key: "p" });
    expect(powerSelect.value).toBe("off");

    fireEvent.mouseMove(canvas, point);
    await screen.findByRole("tooltip");
    fireEvent.keyDown(canvas, { ctrlKey: true, key: "c" });
    expect(writeText.mock.calls).toStrictEqual([["keystone 6\nkeystone stat line"]]);
  });
});
