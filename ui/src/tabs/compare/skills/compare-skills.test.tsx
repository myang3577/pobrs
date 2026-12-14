// Test bodies read as one sequence of user steps. Indexes read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-object-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, GameAssetManifest, SkillGroupView } from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { AssetManifestProvider } from "../../../assets/ui-art/AssetManifestProvider";
import { GroupColumn } from "./GroupColumn";
import type { JSX } from "react";
import { compareWithChanged } from "../test-helpers";
import { demoBuild } from "../../../backend/mock-demo";
import { renderLoadedPoe1 } from "../../../testing/test-support";

const ADDED = { groupIndex: 0, level: 18, nameSpec: "Added Fire Damage", quality: 5 };

const POE1_MANIFEST: GameAssetManifest = {
  ascendancy_portraits: {},
  extra_images: [],
  game: "poe1",
  gem_backgrounds: {},
  gem_icons: {},
  tree_sprites: {},
  tree_version: "3_30",
  ui_icons: { icon_helmet: "ui/icon_helmet.png" },
  upstream_commit: "abc123",
};

function openSkills(): void {
  const views = screen.getByRole("tablist", { name: "Compare views" });
  fireEvent.click(within(views).getByRole("tab", { name: "Skills" }));
}

function firstList(name: RegExp): HTMLElement {
  const [list] = screen.getAllByRole("list", { name });
  if (list === undefined) {
    throw new Error(`no list ${name.source}`);
  }
  return list;
}

/** The texts of the highlighted gems of `list`. */
function highlighted(list: HTMLElement): (string | null)[] {
  return within(list)
    .getAllByRole("listitem")
    .filter((item) => item.dataset["highlighted"] === "true")
    .map((item) => item.textContent);
}

function firstListText(name: RegExp): string {
  const [list] = screen.getAllByRole("list", { name });
  return list?.textContent ?? "";
}

function firstDemoGroup(build: BuildView): SkillGroupView {
  const [group] = build.skills;
  if (group === undefined) {
    throw new Error("expected demo group");
  }
  return group;
}

describe("skills view of the compare tab", () => {
  it("shows the groups of both builds side by side with the gem differences", async () => {
    const client = await renderLoadedPoe1();
    await compareWithChanged(client, async (changed) => changed.addGem(ADDED));
    openSkills();
    expect(firstListText(/^Primary gems of /u)).toContain("- Added Fire Damage");
    expect(firstListText(/^Compared gems of /u)).toContain("+ Added Fire Damage 18/5");
  });

  it("highlights the gems that a hovered support supports, in its own group", async () => {
    const client = await renderLoadedPoe1();
    // The demo build has its support disabled. The compared build enables it.
    await compareWithChanged(client, async (changed) => changed.toggleGem(0, 1));
    openSkills();
    const list = firstList(/^Compared gems of /u);
    const support = within(list).getByRole("button", { name: "Melee Physical Damage" });
    fireEvent.mouseEnter(support);
    await vi.waitFor(() => {
      expect(support.closest("li")?.dataset["highlighted"]).toBe("true");
    });
    expect(highlighted(list)).toStrictEqual(["Cleave 20/20", "Melee Physical Damage 20/0"]);
    expect(highlighted(firstList(/^Primary gems of /u))).toStrictEqual([]);
    fireEvent.mouseLeave(support);
    expect(support.closest("li")?.dataset["highlighted"]).toBe("false");
  });

  it("shows slot icons in PoE 1, display labels in headings, and omits PoE 2 support levels", () => {
    const poe1 = demoBuild("poe1", true);
    const poe1Group = firstDemoGroup(poe1);
    const unlabeled = {
      ...poe1Group,
      active_skills: ["Vaal Fireball", "Fireball", "Arc"],
      display_label: "Vaal Fireball, Arc",
      label: null,
      slot: "Helmet",
    };
    const highlight = {
      handleHover: vi.fn<() => void>(),
      handleHoverEnd: vi.fn<() => void>(),
      highlighted: new Set<never>(),
    };
    const gems = poe1Group.gems.map((gem) => ({
      gem,
      name: gem.name_spec,
      status: "common" as const,
    }));
    function renderFor(game: "poe1" | "poe2"): JSX.Element {
      return (
        <AssetManifestProvider game={game} manifest={{ ...POE1_MANIFEST, game }}>
          <GroupColumn
            game={game}
            groups={[unlabeled]}
            items={poe1.items}
            index={0}
            gems={gems}
            side="Primary"
            highlight={highlight}
          />
        </AssetManifestProvider>
      );
    }
    const { container, rerender } = render(renderFor("poe1"));
    expect({
      hasIcon: container.querySelector(".compare-group-heading .slot-silhouette-icon") !== null,
      heading: screen.getByRole("heading").textContent,
      text: screen.getByRole("list").textContent,
    }).toStrictEqual({
      hasIcon: true,
      heading: "Vaal Fireball, Arc (Helmet)",
      text: "Cleave 20/20Melee Physical Damage 20/0",
    });

    rerender(renderFor("poe2"));
    expect({
      hasIcon: container.querySelector(".compare-group-heading .slot-silhouette-icon") !== null,
      text: screen.getByRole("list").textContent,
    }).toStrictEqual({
      hasIcon: false,
      text: "Cleave 20/20Melee Physical Damage 0",
    });
  });

  it("indents a PoE 1 heading without a slot by the icon box and names a supports-only group", () => {
    const poe1 = demoBuild("poe1", true);
    const supports = {
      ...firstDemoGroup(poe1),
      active_skills: [],
      display_label: "<No active skills>",
      label: null,
      slot: null,
    };
    const highlight = {
      handleHover: vi.fn<() => void>(),
      handleHoverEnd: vi.fn<() => void>(),
      highlighted: new Set<never>(),
    };
    function renderFor(game: "poe1" | "poe2"): JSX.Element {
      return (
        <GroupColumn
          game={game}
          groups={[supports]}
          items={poe1.items}
          index={0}
          gems={[]}
          side="Primary"
          highlight={highlight}
        />
      );
    }
    const { container, rerender } = render(renderFor("poe1"));
    const heading = screen.getByRole("heading");
    expect({
      box: heading.querySelector(".compare-group-heading-icon")?.childElementCount,
      text: heading.textContent,
    }).toStrictEqual({ box: 0, text: "<No active skills>" });

    rerender(renderFor("poe2"));
    expect(container.querySelector(".compare-group-heading-icon")).toBeNull();
  });
});
