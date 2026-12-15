// Props carry DOM refs for optional viewport clamping.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, RefObject } from "react";
import { useEffect, useState } from "react";
import type { GroupGemStates } from "../../../backend/types/gems";
import type { SkillGroupView } from "../../../backend/types";
import { ViewportTooltip } from "../../../shared/anchored-layer/ViewportTooltip";
import { groupTooltipLines } from "./group-tooltip";
import { withKeys } from "../../../shared/with-keys";

const NO_LINES = 0;

/** Loads the gem states and the active skills of a group. */
type LoadGemStates = (groupIndex: number) => Promise<GroupGemStates>;

interface SkillGroupTooltipProps {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  /** Changes with each build edit, so the tooltip loads again. */
  readonly buildRevision: number;
  readonly loadGemStates: LoadGemStates;
  /** When set, floats the tooltip beside the anchor and clamps it inside the window. */
  readonly anchorRef?: RefObject<HTMLElement | null> | undefined;
}

/** A finished load. `key` names the group and build revision that it answers. */
interface Loaded {
  readonly key: string;
  readonly states: GroupGemStates | undefined;
}

function wrapTooltip(
  content: JSX.Element,
  anchorRef: RefObject<HTMLElement | null> | undefined,
): JSX.Element {
  if (anchorRef === undefined) {
    return content;
  }
  return (
    <ViewportTooltip anchorRef={anchorRef} className="socket-group-list-tooltip">
      {content}
    </ViewportTooltip>
  );
}

/**
 * The hover tooltip of a skill group: its source, each active skill with the supports that apply,
 * and the gems that do nothing with the reason (`SkillsTab:AddSocketGroupTooltip`). Without game
 * data it shows nothing.
 */
function SkillGroupTooltip({
  group,
  groupIndex,
  buildRevision,
  loadGemStates,
  anchorRef,
}: SkillGroupTooltipProps): JSX.Element | undefined {
  const key = `${groupIndex}:${buildRevision}`;
  const [loaded, setLoaded] = useState<Loaded>();
  useEffect(() => {
    let live = true;
    async function load(): Promise<void> {
      // Without game data or with a failed calculation the tooltip shows nothing.
      const next = await loadGemStates(groupIndex)
        .then((states): Loaded => ({ key, states }))
        .catch((): Loaded => ({ key, states: undefined }));
      if (live) {
        setLoaded(next);
      }
    }
    void load();
    return (): void => {
      live = false;
    };
  }, [groupIndex, key, loadGemStates]);
  if (loaded?.key !== key || loaded.states === undefined) {
    return undefined;
  }
  const lines = groupTooltipLines(group, loaded.states);
  if (lines.length === NO_LINES) {
    return undefined;
  }
  const rows = withKeys(lines, (line) => `${line.kind}:${line.text}`);
  return wrapTooltip(
    <div className="skill-group-tooltip" role="tooltip">
      {rows.map(({ item: line, key: lineKey }: Readonly<(typeof rows)[number]>) => (
        <div
          key={lineKey}
          className={`skill-group-tooltip-${line.kind} gem-color-${line.color ?? "none"}`}
        >
          {line.text}
          {line.corruption !== undefined && (
            <span className="skill-group-tooltip-corruption"> {line.corruption}</span>
          )}
        </div>
      ))}
    </div>,
    anchorRef,
  );
}

export { SkillGroupTooltip };
export type { LoadGemStates };
