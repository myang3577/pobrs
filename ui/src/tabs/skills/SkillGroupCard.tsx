// The selected skill group: its settings, item sockets, source note, imbued support, and gems.

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import "./skill-group.css";
import type {
  AddGemInput,
  Game,
  GemOption,
  ReplaceGemInput,
  SkillGroupView,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "../../backend/types";
import type { ComponentProps, JSX } from "react";
import { GemList } from "./gem-row/GemList";
import type { GemSlotSource } from "./gem-select/GemNameCell";
import { GroupItemSockets } from "./controls/GroupItemSockets";
import { GroupSourceNote } from "./gem-row/GroupSourceNote";
import { ImbuedSupportField } from "./imbued/ImbuedSupportField";
import type { LoadGemStates } from "./gem-row/use-group-gem-states";
import { SkillGroupControls } from "./controls/SkillGroupControls";
import { socketGroupDisplayLabel } from "./list/group-row-format";
import { useGroupGemStates } from "./gem-row/use-group-gem-states";

const EXPLODE_SOURCE = "Explode";
const FIRST_REVISION = 0;

interface SkillGroupCardProps {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  /** Whether the build has been evaluated. */
  readonly evaluated?: boolean | undefined;
  readonly game: Game;
  readonly gems: GemSlotSource["gems"];
  readonly ranker: GemSlotSource["ranker"];
  /** Whether another group in the same slot already holds an imbued support. */
  readonly slotImbuedElsewhere: boolean;
  /** Loads the gem states of a group, for the source note and the support highlight. */
  readonly loadGemStates?: LoadGemStates | undefined;
  /** Changes with each build edit. */
  readonly buildRevision?: number | undefined;
  readonly onToggleGroup: (groupIndex: number) => Promise<boolean>;
  readonly onToggleGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly onSetFullDps: (groupIndex: number, includeInFullDps: boolean) => Promise<boolean>;
  readonly onSetImbuedSupport: (
    groupIndex: number,
    imbuedSupport: string | null,
  ) => Promise<boolean>;
  readonly onOptimiseSockets: (groupIndex: number) => Promise<boolean>;
  readonly onUpdateGroup: (input: UpdateSkillGroupInput) => Promise<boolean>;
  readonly onAddGem: (input: AddGemInput) => Promise<boolean>;
  readonly onReplaceGem: (input: ReplaceGemInput) => Promise<boolean>;
  readonly onRemoveGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly onUpdateGem: (input: UpdateGemInput) => Promise<boolean>;
  /** The edits of the build planner notes of the gems. */
  readonly noteEdits?: ComponentProps<typeof GemList>["noteEdits"];
}

function groupStateClass(enabled: boolean): string {
  if (enabled) {
    return "ok";
  }
  return "warn";
}

/**
 * Whether the group shows its gem slots. A `PoE` 1 group that an item or a passive grants shows
 * only its note. A `PoE` 2 granted group takes supports, except the enemy explosion group.
 */
function showsGems(game: Game, group: SkillGroupView): boolean {
  if (game === "poe2") {
    return group.source !== EXPLODE_SOURCE;
  }
  return group.source === null;
}

/** The edit that choosing `gem` in slot `gemIndex` makes: the slot after the last gem adds it. */
async function chooseGem(
  props: SkillGroupCardProps,
  gemIndex: number,
  gem: GemOption,
): Promise<boolean> {
  const pick = {
    gemId: gem.gem_id,
    groupIndex: props.groupIndex,
    nameSpec: gem.name,
    skillId: gem.skill_id,
  };
  if (gemIndex >= props.group.gems.length) {
    return props.onAddGem(pick);
  }
  return props.onReplaceGem({ ...pick, gemIndex });
}

/** The detail pane for the selected skill group, in the upstream order of its rows. */
function SkillGroupCard(props: SkillGroupCardProps): JSX.Element {
  const { group, groupIndex, evaluated = true, game } = props;
  const title = socketGroupDisplayLabel(group, evaluated);
  const states = useGroupGemStates(
    props.loadGemStates,
    groupIndex,
    props.buildRevision ?? FIRST_REVISION,
  );
  const gemSlots = showsGems(game, group);
  return (
    <article className={`skill-group ${groupStateClass(group.enabled)}`}>
      <SkillGroupControls
        game={game}
        group={group}
        groupIndex={groupIndex}
        groupTitle={title}
        onUpdateGroup={props.onUpdateGroup}
        onToggleGroup={props.onToggleGroup}
        onSetFullDps={props.onSetFullDps}
      />
      {game === "poe1" && (
        <GroupItemSockets
          group={group}
          groupIndex={groupIndex}
          groupTitle={title}
          onOptimiseSockets={props.onOptimiseSockets}
        />
      )}
      <GroupSourceNote game={game} group={group} states={states} />
      {game === "poe1" && group.source === null && (
        <ImbuedSupportField
          groupIndex={groupIndex}
          groupTitle={title}
          imbuedSupport={group.imbued_support}
          disabled={group.slot === null || props.slotImbuedElsewhere}
          gems={props.gems}
          onSetImbuedSupport={props.onSetImbuedSupport}
        />
      )}
      {gemSlots && (
        <GemList
          game={game}
          source={{
            gems: props.gems,
            onChooseGem: async (gemIndex, gem) => chooseGem(props, gemIndex, gem),
            ranker: props.ranker,
          }}
          groupTitle={title}
          gems={group.gems}
          groupIndex={groupIndex}
          socketMatches={group.socket_matches}
          states={states}
          onToggleGem={props.onToggleGem}
          onUpdateGem={props.onUpdateGem}
          onRemoveGem={props.onRemoveGem}
          noteEdits={props.noteEdits}
        />
      )}
    </article>
  );
}

export { SkillGroupCard };
