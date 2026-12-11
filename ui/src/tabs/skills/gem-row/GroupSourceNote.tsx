import type { JSX } from "react";
import type { SkillGroupView } from "../../../backend/types";

interface GroupSourceNoteProps {
  readonly group: SkillGroupView;
}

/** What the user must do to lose the group that `source` grants. */
function lossOf(source: string | null): string {
  if (source?.startsWith("Tree:") === true) {
    return "un-allocate the passive";
  }
  if (source?.startsWith("Item:") === true) {
    return "un-equip the item";
  }
  return "remove its source";
}

/** The item or the passive that grants a skill group. */
function GroupSourceNote({ group }: GroupSourceNoteProps): JSX.Element | undefined {
  const { granted_by: grantedBy, source } = group;
  if (grantedBy === null) {
    return undefined;
  }
  if (!grantedBy.in_use) {
    return <p className="muted">Source: {grantedBy.name}. The build does not use it any more.</p>;
  }
  return (
    <p className="muted">
      Source: {grantedBy.name}. You cannot delete this group, but you lose it when you{" "}
      {lossOf(source)}.
    </p>
  );
}

export { GroupSourceNote };
