// The support highlight of the Skills view: the gem states of the hovered group, and the gems to
// Highlight.

import type { GroupGemStates, SkillGroupView } from "../../../backend/types";
import { useCallback, useEffect, useState } from "react";
import type { GemEntry } from "./group-matching";
import { supportHighlight } from "./support-highlight";

/** The hovered gem: its side, its group, and the entries of that group. */
interface HoveredGem {
  readonly primary: boolean;
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  readonly entries: readonly GemEntry[];
  readonly entry: GemEntry;
}

type LoadStates = (primary: boolean, groupIndex: number) => Promise<GroupGemStates>;

interface LoadedStates {
  readonly group: SkillGroupView;
  readonly states: GroupGemStates;
}

interface SupportHighlight {
  /** The highlighted entries. Empty without a hovered gem. */
  readonly highlighted: ReadonlySet<GemEntry>;
  readonly handleHover: (hovered: HoveredGem) => void;
  readonly handleHoverEnd: () => void;
}

const NONE: ReadonlySet<GemEntry> = new Set();

/** Loads the gem states of the group of `hovered`. */
function useGroupStates(
  hovered: HoveredGem | undefined,
  loadStates: LoadStates,
): LoadedStates | undefined {
  const [loaded, setLoaded] = useState<LoadedStates>();
  const group = hovered?.group;
  const side = hovered?.primary;
  const groupIndex = hovered?.groupIndex;
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      if (group === undefined || side === undefined || groupIndex === undefined) {
        return;
      }
      try {
        const states = await loadStates(side, groupIndex);
        if (current) {
          setLoaded({ group, states });
        }
      } catch {
        // Without the states, no gem is highlighted.
      }
    }
    void load();
    return (): void => {
      current = false;
    };
  }, [group, groupIndex, loadStates, side]);
  return loaded;
}

/** The highlighted entries of `hovered`, once the states of its group loaded. */
function highlightOf(
  hovered: HoveredGem | undefined,
  loaded: LoadedStates | undefined,
): ReadonlySet<GemEntry> {
  if (hovered === undefined || loaded?.group !== hovered.group) {
    return NONE;
  }
  const { entries, entry, group } = hovered;
  return supportHighlight({ entries, groupGems: group.gems }, loaded.states, entry);
}

/** Loads the gem states of the group of the hovered gem, and highlights its support relations. */
function useSupportHighlight(loadStates: LoadStates): SupportHighlight {
  const [hovered, setHovered] = useState<HoveredGem>();
  const loaded = useGroupStates(hovered, loadStates);
  const handleHoverEnd = useCallback(() => {
    setHovered(undefined);
  }, []);
  return { handleHover: setHovered, handleHoverEnd, highlighted: highlightOf(hovered, loaded) };
}

export { useSupportHighlight };
export type { SupportHighlight };
