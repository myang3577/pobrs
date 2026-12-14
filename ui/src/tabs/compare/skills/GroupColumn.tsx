// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, ItemView, SkillGroupView } from "../../../backend/types";
import type { GemEntry } from "./group-matching";
import { GemList } from "./GemList";
import type { JSX } from "react";
import { SlotIcon } from "../../../assets/ui-art/SlotIcon";
import type { SupportHighlight } from "./use-support-highlight";

interface GroupColumnProps {
  readonly game: Game;
  readonly groups: readonly SkillGroupView[];
  readonly items: readonly ItemView[];
  /** 0-based position of the group. `undefined` leaves the column empty. */
  readonly index: number | undefined;
  readonly gems: readonly GemEntry[];
  /** `Primary` or `Compared`. */
  readonly side: "Compared" | "Primary";
  readonly highlight: SupportHighlight;
}

/** `DisplayLabel (Slot)`, matching upstream `CompareTab:DrawSkills`. */
function groupHeading(group: SkillGroupView): string {
  if (group.slot === null || group.slot === "") {
    return group.display_label;
  }
  return `${group.display_label} (${group.slot})`;
}

/** The non-empty slot of a group and the item equipped in it, if any. */
function slotDetails(
  group: SkillGroupView,
  items: readonly ItemView[],
): { readonly slot: string; readonly item: ItemView | undefined } | undefined {
  const { slot } = group;
  if (slot === null || slot === "") {
    return undefined;
  }
  return { item: items.find((entry) => entry.slot === slot), slot };
}

/** The name and the aligned gems of one group of a pair. */
function GroupColumn({
  game,
  groups,
  items,
  index,
  gems,
  side,
  highlight,
}: GroupColumnProps): JSX.Element {
  const group = groups.at(index ?? groups.length);
  if (group === undefined || index === undefined) {
    return <div />;
  }
  const label = groupHeading(group);
  const equipped = slotDetails(group, items);
  function hover(entry: GemEntry): void {
    if (group !== undefined && index !== undefined) {
      highlight.handleHover({
        entries: gems,
        entry,
        group,
        groupIndex: index,
        primary: side === "Primary",
      });
    }
  }
  return (
    <div data-enabled={group.enabled}>
      <h4 className="compare-group-heading">
        {game === "poe1" && (
          // Upstream PoE 1 indents every heading by the icon box, with or without an icon.
          <span className="compare-group-heading-icon">
            {equipped !== undefined && <SlotIcon slot={equipped.slot} item={equipped.item} />}
          </span>
        )}
        {label}
      </h4>
      <GemList
        game={game}
        gems={gems}
        label={`${side} gems of ${label}`}
        highlighted={highlight.highlighted}
        onHover={hover}
        onHoverEnd={highlight.handleHoverEnd}
      />
    </div>
  );
}

export { GroupColumn };
