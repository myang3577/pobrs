// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { currentBuild, nodePoint, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";

const KEYSTONE_NODE = 6;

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

function picker(name: string): HTMLElement {
  return screen.getByRole("complementary", { name: `Tattoos for ${name}` });
}

function optionNames(panel: HTMLElement): readonly (string | null | undefined)[] {
  return within(panel)
    .getAllByRole("listitem")
    .map((item) => item.querySelector("strong")?.textContent);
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

describe("poe 1 tattoos", () => {
  it("puts a tattoo on a node, replaces it, and removes it", async () => {
    const { canvas, client, keystone } = await openTree();
    fireEvent.contextMenu(canvas, keystone);
    const panel = picker("keystone 6");
    expect(panel.textContent).toContain("Tattoos: 0/50");
    expect(within(panel).queryByRole("button", { name: "Reset node" })).toBeNull();
    fireEvent.click(within(panel).getByRole("button", { name: /^Acrobatics/u }));
    await expectTattoos(client, ["Acrobatics"]);
    expect(screen.queryByRole("complementary", { name: /^Tattoos/u })).toBeNull();

    fireEvent.mouseMove(canvas, keystone);
    await vi.waitFor(() => {
      const tooltip = screen.getByRole("tooltip").textContent;
      expect(tooltip).toContain("+30 to maximum Life");
      expect(tooltip).toContain("Tip: Right click to edit the tattoo for this node");
    });

    fireEvent.contextMenu(canvas, keystone);
    const replaced = picker("Acrobatics");
    expect(replaced.textContent).toContain("Tattoos: 1/50");
    fireEvent.click(within(replaced).getByRole("button", { name: /^Blood Magic/u }));
    await expectTattoos(client, ["Blood Magic"]);

    fireEvent.contextMenu(canvas, keystone);
    fireEvent.click(within(picker("Blood Magic")).getByRole("button", { name: "Reset node" }));
    await expectTattoos(client, []);
    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await expectTattoos(client, ["Blood Magic"]);
  });

  it("filters the tattoos and hides the legacy ones", async () => {
    const { canvas, keystone } = await openTree();
    fireEvent.contextMenu(canvas, keystone);
    const panel = picker("keystone 6");
    expect(optionNames(panel)).toStrictEqual(["Acrobatics", "Blood Magic"]);
    fireEvent.click(within(panel).getByLabelText("Show legacy tattoos"));
    expect(optionNames(panel)).toStrictEqual(["Acrobatics", "Blood Magic", "Old Keystone"]);
    fireEvent.change(within(panel).getByLabelText("Filter tattoos"), {
      target: { value: "+60 to" },
    });
    expect(optionNames(panel)).toStrictEqual(["Blood Magic"]);
  });

  it("offers runegrafts on a mastery until it is allocated", async () => {
    const { canvas, client } = await openTree();
    const mastery = await nodePoint("mastery");
    fireEvent.contextMenu(canvas, mastery);
    expect(optionNames(picker("mastery 9"))).toStrictEqual(["Runegraft of the Fortress"]);

    fireEvent.mouseDown(canvas, mastery);
    fireEvent.mouseUp(canvas, mastery);
    const effects = await screen.findByRole("complementary", { name: /^Mastery effects/u });
    fireEvent.click(within(effects).getByRole("button", { name: "Close" }));
    fireEvent.contextMenu(canvas, mastery);
    expect(
      screen.getByRole("complementary", { name: "Mastery effects for mastery 9" }),
    ).toBeInstanceOf(HTMLElement);
    expect(screen.queryByRole("complementary", { name: /^Tattoos/u })).toBeNull();
    await expectTattoos(client, []);
  });

  it("shows the stat change of a tattoo on an allocated node", async () => {
    const { canvas, client, keystone } = await openTree();
    fireEvent.mouseDown(canvas, keystone);
    fireEvent.mouseUp(canvas, keystone);
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.allocated_nodes).toContain(KEYSTONE_NODE);
    });
    fireEvent.contextMenu(canvas, keystone);
    fireEvent.mouseEnter(
      within(picker("keystone 6")).getByRole("button", { name: /^Acrobatics/u }),
    );
    await expect(screen.findByText("+30 Total Life")).resolves.toBeInstanceOf(HTMLElement);
  });

  it("removes all tattoos from the Reset Tree/Tattoos popup", async () => {
    const { canvas, client, keystone } = await openTree();
    fireEvent.contextMenu(canvas, keystone);
    fireEvent.click(within(picker("keystone 6")).getByRole("button", { name: /^Acrobatics/u }));
    await expectTattoos(client, ["Acrobatics"]);
    fireEvent.click(screen.getByRole("button", { name: "Reset Tree/Tattoos" }));
    const popup = screen.getByRole("dialog", { name: "Reset Tree/Tattoos" });
    fireEvent.click(within(popup).getByRole("button", { name: "Remove All Tattoos" }));
    await expectTattoos(client, []);
    expect(screen.queryByRole("dialog", { name: "Reset Tree/Tattoos" })).toBeNull();
  });
});
