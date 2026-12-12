import type { GemEntry } from "./group-matching";
import { GemList } from "./GemList";
import type { JSX } from "react";
import type { SkillGroupView } from "../../../backend/types";

interface GroupColumnProps {
  readonly groups: readonly SkillGroupView[];
  /** 0-based position of the group. `undefined` leaves the column empty. */
  readonly index: number | undefined;
  readonly gems: readonly GemEntry[];
  /** `Primary` or `Compared`. */
  readonly side: string;
}

const FIRST_GROUP = 1;
const NO_GEM = 0;

/** `Label (Slot)`, else the first gem or `Group <n>`, as upstream names a group. */
function groupLabel(group: SkillGroupView, index: number): string {
  const label = group.label?.trim() ?? "";
  const name = [label, group.gems[NO_GEM]?.name_spec ?? ""].find((text) => text !== "");
  const title = name ?? `Group ${index + FIRST_GROUP}`;
  if (group.slot === null || group.slot === "") {
    return title;
  }
  return `${title} (${group.slot})`;
}

/** The name and the aligned gems of one group of a pair. */
function GroupColumn({ groups, index, gems, side }: GroupColumnProps): JSX.Element {
  const group = groups.at(index ?? groups.length);
  if (group === undefined || index === undefined) {
    return <div />;
  }
  const label = groupLabel(group, index);
  return (
    <div data-enabled={group.enabled}>
      <h4>{label}</h4>
      <GemList gems={gems} label={`${side} gems of ${label}`} />
    </div>
  );
}

export { GroupColumn };
