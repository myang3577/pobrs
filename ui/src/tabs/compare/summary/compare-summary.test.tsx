// The first row and the first compared build read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-object-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildView,
  IpcClient,
  ItemView,
  TreeGraphView,
  TreeNodeView,
} from "../../../backend/types";
import { demoBuild, demoTree } from "../../../backend/mock-demo";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import type { PowerColumn } from "./power-rows";
import { PowerTable } from "./PowerTable";
import type { SidebarRow } from "../../../backend/types/calcs";
import { summaryBlocks } from "./summary-rows";

const OTHER_XML = '<PathOfBuilding><Build level="42"/></PathOfBuilding>';

async function compareWithImport(client: IpcClient): Promise<void> {
  await client.addComparedBuild(OTHER_XML, "Rival");
  openTab("Compare");
  await screen.findByRole("table", { name: "Compared stats" });
}

function makeSidebarRow(key: string, label: string, text: string): SidebarRow {
  return {
    breakdown: null,
    color: null,
    key,
    label,
    lower_is_better: false,
    negative: false,
    note: null,
    scale: 1,
    skill_part: null,
    source: null,
    text,
  };
}

function requireDemoTooltipFixtures(
  compared: BuildView,
  tree: TreeGraphView,
): { readonly node: TreeNodeView; readonly item: ItemView } {
  const node = tree.nodes.find((candidate) => candidate.stats.length > 0);
  const [item] = compared.items;
  if (node === undefined || item === undefined) {
    throw new Error("expected demo node and item");
  }
  return { item, node };
}

function rowElement(button: HTMLElement): HTMLElement {
  const row = button.closest("tr");
  if (row === null) {
    throw new Error("expected table row");
  }
  return row;
}

describe("compare summary", () => {
  it("shows the stats of both builds under their names", async () => {
    const client = await renderLoadedPoe1();
    await compareWithImport(client);
    const table = screen.getByRole("table", { name: "Compared stats" });
    const headers = within(table)
      .getAllByRole("columnheader")
      .map((cell) => cell.textContent);
    expect(headers).toStrictEqual(["Stat", "Your Build", "Rival", "Difference"]);
    expect(within(table).getAllByRole("rowheader", { name: /Life/u })[0]).toBeInstanceOf(
      HTMLElement,
    );
  });

  it("keeps table headers rendered during idle and empty states and adds the metric tooltip", async () => {
    const client = await renderLoadedPoe1();
    const report = vi.spyOn(client, "comparePowerReport");
    await compareWithImport(client);
    const metricSelect = screen.getByLabelText("Power report metric");
    expect(metricSelect.closest("label")?.getAttribute("title")).toBe(
      "Select a metric to calculate power report",
    );
    const powerTable = screen.getByRole("table", { name: "Compare power report" });
    expect(
      within(powerTable)
        .getAllByRole("columnheader")
        .map((cell) => cell.textContent),
    ).toStrictEqual(["Category", "Name", "", "Points", "Per Point"]);
    expect(
      within(powerTable).getByText("Select a metric above to generate the power report."),
    ).toBeInstanceOf(HTMLElement);

    fireEvent.change(metricSelect, { target: { value: "Life" } });
    await within(powerTable).findByText("No differences found.");
    expect(
      within(powerTable)
        .getAllByRole("columnheader")
        .map((cell) => cell.textContent),
    ).toStrictEqual(["Category", "Name", "Life", "Points", "Per Point"]);
    expect(report).toHaveBeenLastCalledWith(0, "Life", {
      config: true,
      items: true,
      skill_gems: true,
      support_gems: true,
      tree: true,
    });
    fireEvent.click(screen.getByRole("checkbox", { name: "Tree:" }));
    await vi.waitFor(() => {
      expect(report).toHaveBeenLastCalledWith(0, "Life", expect.objectContaining({ tree: false }));
    });
  });

  it("preserves stat block boundaries and shows - for absent label-only stats", () => {
    const base = demoBuild("poe1", true);
    const primary = {
      ...base,
      sidebar: {
        ...base.sidebar,
        player: [
          {
            blocks: [
              [makeSidebarRow("Life", "Life", "100")],
              [makeSidebarRow("Armour", "Armour", "50")],
            ],
            title: "Defences",
          },
        ],
      },
      stats: { Armour: 50, Life: 100 },
    };
    const compared = {
      ...base,
      sidebar: {
        ...base.sidebar,
        player: [
          {
            blocks: [
              [makeSidebarRow("Life", "Life", "120")],
              [makeSidebarRow("ChaosImmune", "Chaos Resistance", "Immune")],
            ],
            title: "Defences",
          },
        ],
      },
      stats: { Life: 120 },
    };
    const blocks = summaryBlocks(primary, compared);
    expect(blocks).toHaveLength(3);
    expect(blocks[1]?.[0]).toMatchObject({ comparedText: "0", key: "Armour", primaryText: "50" });
    expect(blocks[2]?.[0]).toMatchObject({
      comparedText: "Immune",
      delta: undefined,
      key: "ChaosImmune",
      primaryText: "-",
    });
  });

  it("shows passive node and item card tooltips when hovering or focusing power report rows", () => {
    const compared = demoBuild("poe1", true);
    const tree = demoTree("poe1");
    const { item, node } = requireDemoTooltipFixtures(compared, tree);
    const itemLabel = `${item.title}, ${item.slot}`;
    const onSort = vi.fn<(column: PowerColumn) => void>();
    render(
      <PowerTable
        status="ready"
        rows={[
          {
            category: "tree",
            impact: 20,
            item_id: null,
            name: node.name,
            node_id: node.id,
            per_point: 20,
            percent: 5,
            points: 1,
            rarity: null,
          },
          {
            category: "item",
            impact: 35,
            item_id: item.id,
            name: itemLabel,
            node_id: null,
            per_point: null,
            percent: 8,
            points: null,
            rarity: "RARE",
          },
        ]}
        statLabel="Life"
        format={{ before: 400, lowerIsBetter: false, scale: 1 }}
        column="impact"
        onSort={onSort}
        compared={compared}
        tree={tree}
      />,
    );
    const nodeButton = screen.getByRole("button", { name: node.name });
    fireEvent.focus(nodeButton);
    const nodeTip = screen.getByRole("tooltip", { name: node.name });
    expect(nodeTip.textContent).toContain(node.stats[0]);
    fireEvent.blur(nodeButton);
    expect(screen.queryByRole("tooltip", { name: node.name })).toBeNull();

    const itemRow = rowElement(screen.getByRole("button", { name: itemLabel }));
    fireEvent.mouseEnter(itemRow);
    const itemTip = screen.getByRole("tooltip", { name: itemLabel });
    expect(itemTip.textContent).toContain("Doom Bite");
    expect(itemTip.textContent).toContain("Steel Ring");
    fireEvent.mouseLeave(itemRow);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});
