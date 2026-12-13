import type { JSX } from "react";
import { PreviewPassiveGroup } from "./PreviewPassiveGroup";
import type { PreviewPassiveListsData } from "./preview-passives";

const EMPTY = 0;

interface PreviewPassiveListsProps {
  readonly lists: PreviewPassiveListsData;
}

/** Allocated keystones, ascendancy notables, and notables shown above the read-only tree. */
function PreviewPassiveLists({ lists }: PreviewPassiveListsProps): JSX.Element | undefined {
  const total = lists.keystones.length + lists.ascendancyNotables.length + lists.notables.length;
  if (total === EMPTY) {
    return undefined;
  }
  return (
    <div className="preview-passive-lists">
      <PreviewPassiveGroup entries={lists.keystones} kind="keystone" title="Keystones" />
      <PreviewPassiveGroup
        entries={lists.ascendancyNotables}
        kind="ascendancy"
        title="Ascendancy Notables"
      />
      <PreviewPassiveGroup entries={lists.notables} kind="notable" title="Notables" />
    </div>
  );
}

export { PreviewPassiveLists };
