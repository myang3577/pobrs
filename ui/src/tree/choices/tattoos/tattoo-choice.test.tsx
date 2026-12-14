// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { currentBuild, nodePoint, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";
import { tattooCountTooltip } from "./tattoo-count";

const MASTERY_NODE = 9;

type Pointer = Awaited<ReturnType<typeof nodePoint>>;

async function openTree(): Promise<{
  readonly canvas: HTMLElement;
  readonly client: IpcClient;
  readonly keystone: Pointer;
}> {
  const client = await renderLoadedPoe1();
  openTab("Tree");
  const canvas = await screen.findByLabelText("Passive tree");
  return { canvas, client, keystone: await nodePoint("keystone") };
}

const TITLE = "Replace Modifier of Node";

function picker(): HTMLElement {
  return screen.getByRole("dialog", { name: TITLE });
}

function optionNames(panel: HTMLElement): readonly string[] {
  return within(panel)
    .getAllByRole("option")
    .map((option) => option.textContent);
}

/** Selects a tattoo in the `Modifier:` drop-down and clicks Add. */
function addTattoo(name: string): void {
  const panel = picker();
  fireEvent.change(within(panel).getByLabelText("Modifier:"), { target: { value: name } });
  fireEvent.click(within(panel).getByRole("button", { name: "Add" }));
}

async function tattooNames(client: IpcClient): Promise<readonly string[]> {
  const build = await currentBuild(client);
  return build.node_overrides.map((entry) => entry.name);
}

async function expectTattoos(client: IpcClient, names: readonly string[]): Promise<void> {
  await vi.waitFor(async () => {
    await expect(tattooNames(client)).resolves.toStrictEqual(names);
  });
}

/** Opens the popup and removes the tattoo of the node. */
async function resetNode(client: IpcClient, open: () => void): Promise<void> {
  open();
  fireEvent.click(within(picker()).getByRole("button", { name: "Reset Node" }));
  await expectTattoos(client, []);
}

describe("poe 1 tattoos", () => {
  it("puts a tattoo on a node, replaces it, and removes it", async () => {
    const { canvas, client, keystone } = await openTree();
    fireEvent.contextMenu(canvas, keystone);
    const panel = picker();
    expect(within(panel).getByRole("button", { name: "Tattoo Count: 0/50" }).title).toBe("");
    expect(
      within(panel)
        .getAllByRole("button")
        .map((button) => button.textContent),
    ).toStrictEqual(["Add", "Reset Node", "Cancel", "Tattoo Count: 0/50"]);
    expect(panel.textContent).toContain("+30 to maximum Life");
    addTattoo("Acrobatics");
    await expectTattoos(client, ["Acrobatics"]);
    expect(screen.queryByRole("dialog", { name: TITLE })).toBeNull();

    fireEvent.mouseMove(canvas, keystone);
    await vi.waitFor(() => {
      const tooltip = screen.getByRole("tooltip").textContent;
      expect(tooltip).toContain("+30 to maximum Life");
      expect(tooltip).toContain("Tip: Right click to edit the tattoo for this node");
    });

    fireEvent.contextMenu(canvas, keystone);
    const count = within(picker()).getByRole("button", { name: "Tattoo Count: 1/50" });
    expect(count.title).toBe("(1) +30 to maximum Life");
    addTattoo("Blood Magic");
    await expectTattoos(client, ["Blood Magic"]);

    await resetNode(client, () => {
      fireEvent.contextMenu(canvas, keystone);
    });
    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await expectTattoos(client, ["Blood Magic"]);
  });

  it("selects the last tattoo of the node name and lists the legacy tattoos on request", async () => {
    const { canvas, client, keystone } = await openTree();
    fireEvent.contextMenu(canvas, keystone);
    expect(optionNames(picker())).toStrictEqual(["Acrobatics", "Blood Magic"]);
    fireEvent.click(within(picker()).getByLabelText("Show Legacy Tattoos:"));
    expect(optionNames(picker())).toStrictEqual(["Acrobatics", "Blood Magic", "Old Keystone"]);
    addTattoo("Blood Magic");
    await expectTattoos(client, ["Blood Magic"]);
    await resetNode(client, () => {
      fireEvent.contextMenu(canvas, keystone);
    });

    fireEvent.contextMenu(canvas, keystone);
    expect(within(picker()).getByLabelText<HTMLInputElement>("Show Legacy Tattoos:").checked).toBe(
      true,
    );
    expect(within(picker()).getByLabelText<HTMLSelectElement>("Modifier:").value).toBe(
      "Acrobatics",
    );
    fireEvent.click(within(picker()).getByRole("button", { name: "Cancel" }));
    await expectTattoos(client, []);
  });

  it("offers runegrafts on a mastery until it is allocated", async () => {
    const { canvas, client } = await openTree();
    const mastery = await nodePoint("mastery");
    fireEvent.contextMenu(canvas, mastery);
    expect(optionNames(picker())).toStrictEqual(["Runegraft of the Fortress"]);
    fireEvent.click(within(picker()).getByRole("button", { name: "Cancel" }));

    fireEvent.mouseDown(canvas, mastery);
    fireEvent.mouseUp(canvas, mastery);
    const effects = await screen.findByRole("dialog", { name: "mastery 9" });
    fireEvent.click(within(effects).getByRole("button", { name: "+30 to Strength" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.allocated_nodes).toContain(MASTERY_NODE);
    });
    fireEvent.contextMenu(canvas, mastery);
    expect(screen.getByRole("dialog", { name: "mastery 9" })).toBeInstanceOf(HTMLElement);
    expect(screen.queryByRole("dialog", { name: TITLE })).toBeNull();
    await expectTattoos(client, []);
  });

  it("removes all tattoos from the Reset Tree/Tattoos popup", async () => {
    const { canvas, client, keystone } = await openTree();
    fireEvent.contextMenu(canvas, keystone);
    addTattoo("Acrobatics");
    await expectTattoos(client, ["Acrobatics"]);
    fireEvent.click(screen.getByRole("button", { name: "Reset Tree/Tattoos" }));
    const popup = screen.getByRole("dialog", { name: "Reset Tree/Tattoos" });
    fireEvent.click(within(popup).getByRole("button", { name: "Remove All Tattoos" }));
    await expectTattoos(client, []);
    expect(screen.queryByRole("dialog", { name: "Reset Tree/Tattoos" })).toBeNull();
  });
});

describe("tattoo count tooltip", () => {
  it("counts each kind of tattoo without the legacy requirement lines", () => {
    expect(
      tattooCountTooltip([
        ["+30 to maximum Life"],
        ["+30 to maximum Life"],
        ["+5 to Strength", "Limited to 1", "Requires Level 20"],
      ]),
    ).toBe("(2) +30 to maximum Life\n(1) +5 to Strength");
  });
});
