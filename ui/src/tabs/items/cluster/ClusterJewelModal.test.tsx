// Test fixtures mirror Rust Option<T> null payloads and synchronous mock IPC callbacks.
/* oxlint-disable eslint/max-statements, typescript/prefer-readonly-parameter-types */
/* oxlint-disable typescript/require-await, unicorn/no-null, vitest/max-expects */

import type {
  ClusterJewelAffixPool,
  ClusterJewelCatalog,
  ClusterJewelCraftSpec,
  TreeJewelSocketView,
} from "../../../backend/types";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  mockClusterJewelAffixes,
  mockClusterJewelCatalog,
} from "../../../backend/mock-build/items/cluster";
import { ClusterJewelModal } from "./ClusterJewelModal";

const SOCKETS: readonly TreeJewelSocketView[] = [
  { item_id: null, item_title: null, node_id: 2491, node_name: "Outer Jewel Socket" },
  { item_id: null, item_title: null, node_id: 10_532, node_name: "Medium Jewel Socket" },
  { item_id: null, item_title: null, node_id: 2311, node_name: "Small Jewel Socket" },
  { item_id: 10, item_title: "Brood Eye", node_id: 36_634, node_name: "Marauder Jewel Socket" },
];

type CraftSpy = ReturnType<
  typeof vi.fn<(spec: ClusterJewelCraftSpec) => Promise<string | undefined>>
>;

function renderClusterModal(craftError?: string): {
  readonly dialog: HTMLElement;
  readonly onClose: ReturnType<typeof vi.fn<() => void>>;
  readonly onCraft: CraftSpy;
} {
  const clusterJewelCatalog = vi
    .fn<() => Promise<ClusterJewelCatalog>>()
    .mockResolvedValue(mockClusterJewelCatalog("poe1"));
  const clusterJewelAffixes = vi
    .fn<(baseName: string, skillId: string) => Promise<ClusterJewelAffixPool>>()
    .mockImplementation(async (baseName, skillId) =>
      mockClusterJewelAffixes("poe1", baseName, skillId),
    );
  const onCraft = vi
    .fn<(spec: ClusterJewelCraftSpec) => Promise<string | undefined>>()
    .mockResolvedValue(craftError);
  const onClose = vi.fn<() => void>();

  render(
    <ClusterJewelModal
      clusterJewelCatalog={clusterJewelCatalog}
      clusterJewelAffixes={clusterJewelAffixes}
      jewelSockets={SOCKETS}
      onCraft={onCraft}
      onClose={onClose}
    />,
  );
  return {
    dialog: screen.getByRole("dialog", { name: "Craft Cluster Jewel" }),
    onClose,
    onCraft,
  };
}

function socketOptionValues(select: Readonly<HTMLSelectElement>): readonly string[] {
  return [...select.options].map((option) => option.value);
}

describe(ClusterJewelModal, () => {
  it("crafts a Large Cluster Jewel with notables, extra affix, sockets, and tree socket target", async () => {
    const { dialog, onClose, onCraft } = renderClusterModal();

    const sizeSelect =
      await within(dialog).findByLabelText<HTMLSelectElement>("Cluster jewel size");
    expect(sizeSelect.value).toBe("Large Cluster Jewel");

    fireEvent.change(within(dialog).getByLabelText("Enchantment skill"), {
      target: { value: "affliction_physical_damage" },
    });
    const notableList = await within(dialog).findByRole("list", { name: "Cluster jewel notables" });
    expect(within(dialog).getByLabelText("Selected enchantment text").textContent).toContain(
      "12% increased Physical Damage",
    );

    fireEvent.click(within(notableList).getByRole("button", { name: /Force Multiplier/u }));
    fireEvent.click(within(notableList).getByRole("button", { name: /Furious Assault/u }));
    fireEvent.click(within(dialog).getByRole("button", { name: /Small-passive affixes/u }));
    const extraList = within(dialog).getByRole("list", { name: "Cluster small passive affixes" });
    fireEvent.change(
      within(extraList).getByLabelText(
        "Tier for Added Small Passive Skills have 35% increased effect",
      ),
      { target: { value: "AfflictionJewelSmallPassivesEffect2" } },
    );
    fireEvent.click(
      within(extraList).getByRole("button", {
        name: "Add extra affix Added Small Passive Skills have 35% increased effect",
      }),
    );

    fireEvent.change(within(dialog).getByLabelText("Passive skill count"), {
      target: { value: "9" },
    });
    fireEvent.change(within(dialog).getByLabelText("Socket into"), {
      target: { value: "2491" },
    });
    fireEvent.change(within(dialog).getByLabelText("Cluster jewel name"), {
      target: { value: "Dusk Shard" },
    });

    expect(within(dialog).getByLabelText("Cluster jewel preview").textContent).toMatch(
      /Dusk Shard.*Adds 9 Passive Skills.*Force Multiplier/u,
    );

    await act(async () => {
      fireEvent.click(within(dialog).getByRole("button", { name: "Craft Cluster Jewel" }));
      await Promise.resolve();
    });

    expect(onCraft).toHaveBeenCalledWith({
      base_name: "Large Cluster Jewel",
      equip_socket_node_id: 2491,
      extra_affix_ids: ["AfflictionJewelSmallPassivesEffect2"],
      item_level: 84,
      name: "Dusk Shard",
      notables: ["AfflictionNotableForceMultiplier", "AfflictionNotableFuriousAssault"],
      passive_count: 9,
      skill_id: "affliction_physical_damage",
      sockets: 2,
    });
    expect(onClose).toHaveBeenCalledWith();
  });

  it("clamps passive count and sockets when switching to Small Cluster Jewel and enforces notable limit", async () => {
    const { dialog } = renderClusterModal();

    const sizeSelect = await within(dialog).findByLabelText("Cluster jewel size");
    fireEvent.change(sizeSelect, { target: { value: "Small Cluster Jewel" } });

    expect(within(dialog).getByLabelText<HTMLInputElement>("Passive skill count").value).toBe("2");
    expect(within(dialog).getByLabelText<HTMLSelectElement>("Jewel sockets").value).toBe("0");

    fireEvent.change(within(dialog).getByLabelText("Search enchantment skill"), {
      target: { value: "Life" },
    });
    const notableList = await within(dialog).findByRole("list", { name: "Cluster jewel notables" });
    fireEvent.click(within(notableList).getByRole("button", { name: /Fettle/u }));

    const secondNotable = within(notableList).getByRole<HTMLButtonElement>("button", {
      name: /Surging Vitality/u,
    });
    expect(secondNotable.disabled).toBe(true);

    fireEvent.click(within(dialog).getByRole("button", { name: "Remove notable Fettle" }));
    expect(secondNotable.disabled).toBe(false);
  });

  it("shows an inline alert and stays open when crafting fails", async () => {
    const { dialog, onClose } = renderClusterModal("socket 2491 is not allocated");

    await within(dialog).findByLabelText("Cluster jewel size");
    await within(dialog).findByRole("list", { name: "Cluster jewel notables" });

    await act(async () => {
      fireEvent.click(within(dialog).getByRole("button", { name: "Craft Cluster Jewel" }));
      await Promise.resolve();
    });

    expect(within(dialog).getByRole("alert").textContent).toContain("socket 2491 is not allocated");
    expect(onClose).not.toHaveBeenCalled();
  });

  it("filters destination sockets by cluster size and clears invalid selection on size change", async () => {
    const { dialog, onCraft } = renderClusterModal();
    const sizeSelect = await within(dialog).findByLabelText("Cluster jewel size");
    await within(dialog).findByRole("list", { name: "Cluster jewel notables" });

    const socketSelect = within(dialog).getByLabelText<HTMLSelectElement>("Socket into");

    // Large only allows Large expansion sockets (excludes basic, Medium, and Small sockets).
    expect(socketOptionValues(socketSelect)).toStrictEqual(["", "2491"]);

    fireEvent.change(sizeSelect, { target: { value: "Medium Cluster Jewel" } });
    await within(dialog).findByRole("list", { name: "Cluster jewel notables" });
    expect(socketOptionValues(socketSelect)).toStrictEqual(["", "2491", "10532"]);

    fireEvent.change(socketSelect, { target: { value: "10532" } });
    expect(socketSelect.value).toBe("10532");

    fireEvent.change(sizeSelect, { target: { value: "Small Cluster Jewel" } });
    await within(dialog).findByRole("list", { name: "Cluster jewel notables" });
    expect(socketOptionValues(socketSelect)).toStrictEqual(["", "2491", "10532", "2311"]);
    expect(socketSelect.value).toBe("10532");

    fireEvent.change(sizeSelect, { target: { value: "Large Cluster Jewel" } });
    await within(dialog).findByRole("list", { name: "Cluster jewel notables" });
    expect(socketSelect.value).toBe("");

    await act(async () => {
      fireEvent.click(within(dialog).getByRole("button", { name: "Craft Cluster Jewel" }));
      await Promise.resolve();
    });
    expect(onCraft).toHaveBeenCalledWith(expect.objectContaining({ equip_socket_node_id: null }));
  });
});
