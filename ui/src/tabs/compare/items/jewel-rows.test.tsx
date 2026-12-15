import type { ItemRow, ItemSide } from "./item-rows";
import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import type { BuildView } from "../../../backend/types";
import { ItemName } from "./ItemName";
import { VALID_BUILD_VIEW } from "../../../testing/fixtures/build-view";
import { jewelRows } from "./item-rows";
import { parseBuildView } from "../../../backend/validate/build-view";

const JEWEL = { id: 3, raw: "Rarity: RARE\nBrood Eye\nCobalt Jewel", title: "Brood Eye" };

function buildWith(fields: Partial<BuildView>): BuildView {
  return { ...parseBuildView(VALID_BUILD_VIEW, "get_build_view"), ...fields };
}

function primarySide(row: ItemRow | undefined): ItemSide {
  const side = row?.primary;
  if (side === undefined) {
    throw new Error("no jewel of the active build");
  }
  return side;
}

describe("tree jewel rows of the Items comparison", () => {
  it("lists a jewel in an unallocated socket with the warning of upstream", () => {
    const socket = { item_id: 3, item_title: "Brood Eye", node_id: 9, node_name: "Jewel Socket" };
    const primary = buildWith({
      jewel_items: [JEWEL],
      jewel_sockets: [],
      unallocated_jewel_sockets: [socket],
    });
    const compared = buildWith({ jewel_items: [JEWEL], jewel_sockets: [socket] });
    const [row] = jewelRows(primary, compared);
    expect({
      compared: row?.compared?.unallocated,
      label: row?.label,
      primary: row?.primary?.unallocated,
    }).toStrictEqual({ compared: false, label: "Socket #1", primary: true });

    render(
      <ItemName
        side={primarySide(row)}
        onPreview={vi.fn<(side: ItemSide, anchor: HTMLElement) => void>()}
        onHide={vi.fn<() => void>()}
      />,
    );
    expect(screen.getByRole("button").textContent).toBe("Brood Eye  (tree missing allocated node)");
  });
});
