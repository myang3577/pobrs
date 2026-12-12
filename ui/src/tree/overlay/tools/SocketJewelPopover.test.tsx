// Test fixtures use numeric coordinates and JSON null payloads.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

import type { JewelItemView, TreeGraphView, TreeJewelSocketView } from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { SocketJewelPopover } from "./SocketJewelPopover";
import { TreeCanvas } from "../../TreeCanvas";
import { createElement } from "react";

const SOCKET_NODE = {
  ascendancy: false,
  ascendancy_name: null,
  granted_skills: [],
  id: 7,
  kind: "socket" as const,
  mastery_effects: [],
  name: "Jewel Socket",
  stats: [],
  threshold_attributes: [],
  unsupported_lines: [],
  x: 0,
  y: 0,
};

const UNALLOCATED_SOCKET = {
  ...SOCKET_NODE,
  id: 8,
  name: "Outer Socket",
  x: 200,
  y: 0,
};

const JEWELS: readonly JewelItemView[] = [
  { id: 10, raw: "Rarity: RARE\nViper Gaze\nCrimson Jewel", title: "Viper Gaze, Crimson Jewel" },
  { id: 11, raw: "Rarity: RARE\nSoul Eye\nCobalt Jewel", title: "Soul Eye, Cobalt Jewel" },
];

const SOCKETS: readonly TreeJewelSocketView[] = [
  { item_id: 10, item_title: "Viper Gaze, Crimson Jewel", node_id: 7, node_name: "Jewel Socket" },
];

const GRAPH: TreeGraphView = {
  edges: [[7, 8]],
  nodes: [SOCKET_NODE, UNALLOCATED_SOCKET],
  version: "3_30",
};

describe(SocketJewelPopover, () => {
  it("lists jewels, marks the active jewel, and selects or empties the socket", () => {
    const onSelectJewel = vi.fn<(nodeId: number, itemId: number | null) => void>();
    const onClose = vi.fn<() => void>();

    render(
      createElement(SocketJewelPopover, {
        activeItemId: 10,
        activeItemTitle: "Viper Gaze, Crimson Jewel",
        containerSize: { height: 600, width: 800 },
        items: JEWELS,
        onClose,
        onSelectJewel,
        target: { node: SOCKET_NODE, point: { x: 100, y: 100 } },
      }),
    );

    const popover = screen.getByRole("complementary", { name: "Jewel socket Jewel Socket" });
    expect(
      within(popover)
        .getByRole("button", { name: "Viper Gaze, Crimson Jewel" })
        .getAttribute("aria-pressed"),
    ).toBe("true");

    fireEvent.click(within(popover).getByRole("button", { name: "Soul Eye, Cobalt Jewel" }));
    fireEvent.click(within(popover).getByRole("button", { name: "Empty socket" }));
    expect(onSelectJewel.mock.calls).toStrictEqual([
      [7, 11],
      [7, null],
    ]);
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it("closes on Escape and outside mouse down", () => {
    const onClose = vi.fn<() => void>();
    render(
      createElement(SocketJewelPopover, {
        activeItemId: null,
        containerSize: { height: 600, width: 800 },
        items: JEWELS,
        onClose,
        onSelectJewel: vi.fn<() => void>(),
        target: { node: SOCKET_NODE, point: { x: 100, y: 100 } },
      }),
    );

    fireEvent.keyDown(document, { key: "Escape" });
    fireEvent.mouseDown(document.body);
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it("opens on right-click of an allocated socket in TreeCanvas and ignores unallocated sockets", () => {
    const onSetTreeJewel = vi.fn<(nodeId: number, itemId: number | null) => void>();

    render(
      createElement(TreeCanvas, {
        allocated: [7],
        game: "poe1",
        hasBuild: true,
        jewelItems: JEWELS,
        jewelSockets: SOCKETS,
        onSetTreeJewel,
        onToggleNode: vi.fn<() => void>(),
        tree: GRAPH,
      }),
    );

    const canvas = screen.getByLabelText("Passive tree");
    // Default stage size in jsdom is 800x600; fitTransform centers [0, 200] at x=400 with scale=2.
    // Node 7 (x=0) maps to x=200, y=300; Node 8 (x=200) maps to x=600, y=300.
    const unallocEvent = new MouseEvent("contextmenu", {
      bubbles: true,
      cancelable: true,
      clientX: 600,
      clientY: 300,
    });
    canvas.dispatchEvent(unallocEvent);
    expect(unallocEvent.defaultPrevented).toBe(false);
    expect(screen.queryByRole("complementary", { name: /Jewel socket/u })).toBeNull();

    const allocEvent = new MouseEvent("contextmenu", {
      bubbles: true,
      cancelable: true,
      clientX: 200,
      clientY: 300,
    });
    fireEvent(canvas, allocEvent);
    expect(allocEvent.defaultPrevented).toBe(true);

    const popover = screen.getByRole("complementary", { name: "Jewel socket Jewel Socket" });
    fireEvent.click(within(popover).getByRole("button", { name: "Empty socket" }));
    expect(onSetTreeJewel).toHaveBeenCalledWith(7, null);
    expect(screen.queryByRole("complementary", { name: /Jewel socket/u })).toBeNull();
  });

  it("zooms on macOS Ctrl+click and ignores contextmenu-during-press, so sockets stay allocated", () => {
    const onToggleNode = vi.fn<() => void>();
    render(
      createElement(TreeCanvas, {
        allocated: [7],
        game: "poe1",
        hasBuild: true,
        jewelItems: JEWELS,
        jewelSockets: SOCKETS,
        onSetTreeJewel: vi.fn<() => void>(),
        onToggleNode,
        tree: GRAPH,
      }),
    );

    const canvas = screen.getByLabelText("Passive tree");
    // MacOS Ctrl+click sequence: left mousedown + contextmenu + mouseup with ctrlKey.
    fireEvent.mouseDown(canvas, { button: 0, clientX: 200, clientY: 300, ctrlKey: true });
    fireEvent.contextMenu(canvas, { clientX: 200, clientY: 300, ctrlKey: true });
    fireEvent.mouseUp(canvas, { button: 0, clientX: 200, clientY: 300, ctrlKey: true });
    expect(onToggleNode).not.toHaveBeenCalled();
    // Like upstream, a Ctrl-click zooms; it opens no jewel picker.
    expect(screen.queryByRole("complementary", { name: "Jewel socket Jewel Socket" })).toBeNull();

    // Webview sequence where contextmenu fires between plain button-0 mousedown and mouseup.
    fireEvent.mouseDown(canvas, { button: 0, clientX: 200, clientY: 300 });
    fireEvent.contextMenu(canvas, { clientX: 200, clientY: 300 });
    fireEvent.mouseUp(canvas, { button: 0, clientX: 200, clientY: 300 });
    expect(onToggleNode).not.toHaveBeenCalled();
  });

  it("closes the open socket popover when wheel zoom moves the viewport", () => {
    render(
      createElement(TreeCanvas, {
        allocated: [7],
        game: "poe1",
        hasBuild: true,
        jewelItems: JEWELS,
        jewelSockets: SOCKETS,
        onSetTreeJewel: vi.fn<() => void>(),
        onToggleNode: vi.fn<() => void>(),
        tree: GRAPH,
      }),
    );

    const canvas = screen.getByLabelText("Passive tree");
    fireEvent.contextMenu(canvas, { clientX: 200, clientY: 300 });
    expect(screen.getByRole("complementary", { name: "Jewel socket Jewel Socket" })).toBeInstanceOf(
      HTMLElement,
    );

    fireEvent.wheel(canvas, { clientX: 200, clientY: 300, deltaY: -120 });
    expect(screen.queryByRole("complementary", { name: /Jewel socket/u })).toBeNull();
  });
});
