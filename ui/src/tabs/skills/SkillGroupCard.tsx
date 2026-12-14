// Selected skill group details pane: header controls, imbued support, gem list, and add gem form.

import type {
  AddGemInput,
  Game,
  SkillGroupView,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "../../backend/types";
import type { ComponentProps, JSX } from "react";
import { AddGemForm } from "./AddGemForm";
import { GemList } from "./gem-row/GemList";
import type { GemRow } from "./gem-row/GemRow";
import { ImbuedSupportField } from "./ImbuedSupportField";
import { SkillGroupActions } from "./controls/SkillGroupActions";
import { SkillGroupControls } from "./controls/SkillGroupControls";
import { SkillGroupTitle } from "./group-header/SkillGroupTitle";
import { socketGroupDisplayLabel } from "./list/group-row-format";

interface SkillGroupCardProps {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  /** Whether the build has been evaluated. */
  readonly evaluated?: boolean | undefined;
  readonly game: Game;
  readonly gems: ComponentProps<typeof AddGemForm>["gems"];
  readonly ranker: ComponentProps<typeof AddGemForm>["ranker"];
  /** Whether another group in the same slot already holds an imbued support. */
  readonly slotImbuedElsewhere: boolean;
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
  readonly onRemoveGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly onUpdateGem: (input: UpdateGemInput) => Promise<boolean>;
  readonly onSetGemSkillPart: ComponentProps<typeof GemRow>["onSetGemSkillPart"];
  /** The edits of the build planner notes of the gems. */
  readonly noteEdits?: ComponentProps<typeof GemList>["noteEdits"];
}

function groupStateClass(enabled: boolean): string {
  if (enabled) {
    return "ok";
  }
  return "warn";
}

/** The detail pane for the selected skill group. */
function SkillGroupCard({
  group,
  groupIndex,
  evaluated = true,
  game,
  gems,
  ranker,
  slotImbuedElsewhere,
  onToggleGroup,
  onToggleGem,
  onSetFullDps,
  onSetImbuedSupport,
  onOptimiseSockets,
  onUpdateGroup,
  onAddGem,
  onRemoveGem,
  onUpdateGem,
  onSetGemSkillPart,
  noteEdits,
}: SkillGroupCardProps): JSX.Element {
  const title = socketGroupDisplayLabel(group, evaluated);
  return (
    <article className={`skill-group ${groupStateClass(group.enabled)}`}>
      <div className="skill-group-header">
        <SkillGroupTitle
          group={group}
          groupIndex={groupIndex}
          title={title}
          onToggleGroup={onToggleGroup}
        />
        <SkillGroupActions
          group={group}
          groupIndex={groupIndex}
          groupTitle={title}
          onSetFullDps={onSetFullDps}
          onOptimiseSockets={onOptimiseSockets}
        />
      </div>
      <SkillGroupControls
        key={`label:${group.label ?? ""}`}
        game={game}
        group={group}
        groupIndex={groupIndex}
        groupTitle={title}
        onUpdateGroup={onUpdateGroup}
      />
      {game === "poe1" && group.slot !== null && group.source === null && (
        <ImbuedSupportField
          groupIndex={groupIndex}
          groupTitle={title}
          imbuedSupport={group.imbued_support}
          blocked={slotImbuedElsewhere}
          gems={gems}
          onSetImbuedSupport={onSetImbuedSupport}
        />
      )}
      <GemList
        game={game}
        gems={group.gems}
        groupIndex={groupIndex}
        onToggleGem={onToggleGem}
        onUpdateGem={onUpdateGem}
        onSetGemSkillPart={onSetGemSkillPart}
        onRemoveGem={onRemoveGem}
        noteEdits={noteEdits}
      />
      {(group.granted_by === null || game === "poe2") && (
        <AddGemForm
          groupIndex={groupIndex}
          groupTitle={title}
          gems={gems}
          ranker={ranker}
          onAddGem={onAddGem}
        />
      )}
    </article>
  );
}

export { SkillGroupCard };
