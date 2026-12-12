// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AddGemInput,
  Game,
  SkillGroupView,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "../../backend/types";
import type { ComponentProps, JSX } from "react";
import { AddGemForm } from "./AddGemForm";
import { GemRow } from "./gem-row/GemRow";
import { ImbuedSupportField } from "./ImbuedSupportField";
import { SkillGroupActions } from "./controls/SkillGroupActions";
import { SkillGroupControls } from "./controls/SkillGroupControls";
import type { SkillGroupOrder } from "./controls/SkillGroupActions";
import { SkillGroupTitle } from "./group-header/SkillGroupTitle";
import { statusBadge } from "../../shared/status-badge";
import { withKeys } from "../with-keys";

function groupTitle(group: SkillGroupView): string {
  // A blank label shows the skill, as upstream's `displayLabel` (`CalcSetup.lua:1990-2001`).
  if (group.label !== null && group.label.trim() !== "") {
    return group.label;
  }
  return group.gems[0]?.name_spec ?? "Skill group";
}

function formatSpiritNumber(value: number): string {
  return Number(value.toFixed(1)).toString();
}

function formatSpiritCost(flat: number, percent: number): string {
  const parts: string[] = [];
  if (flat > 0) {
    parts.push(formatSpiritNumber(flat));
  }
  if (percent > 0) {
    parts.push(`${formatSpiritNumber(percent)}%`);
  }
  if (parts.length === 0) {
    return "0";
  }
  return parts.join(" + ");
}

/** The `PoE` 2 Spirit cost badge of a group. `undefined` for `PoE` 1. */
function spiritReservationBadge(
  game: Game,
  group: SkillGroupView,
): { readonly className: string; readonly label: string } | undefined {
  if (game !== "poe2") {
    return undefined;
  }
  if (!group.enabled || group.spirit_reservation_active === false) {
    return { className: "badge spirit-badge off", label: "Spirit: inactive" };
  }
  if (group.spirit_reserved_flat === null && group.spirit_reserved_percent === null) {
    return { className: "badge spirit-badge muted", label: "Spirit: unavailable" };
  }
  const cost = formatSpiritCost(
    group.spirit_reserved_flat ?? 0,
    group.spirit_reserved_percent ?? 0,
  );
  return { className: "badge spirit-badge", label: `Spirit: ${cost}` };
}

interface SkillGroupCardProps {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  /** Whether this group is the main skill group of the build. */
  readonly isMain?: boolean | undefined;
  /** Reorder and duplicate handlers. Without them, the order buttons do not show. */
  readonly order?: SkillGroupOrder | undefined;
  readonly game: Game;
  readonly gems: ComponentProps<typeof AddGemForm>["gems"];
  readonly ranker: ComponentProps<typeof AddGemForm>["ranker"];
  /** Whether another group in the same slot already holds an imbued support. */
  readonly slotImbuedElsewhere: boolean;
  readonly onToggleGroup: (groupIndex: number) => Promise<boolean>;
  /** Makes the group the main skill group, by its 1-based number. */
  readonly onSetMain: (mainSocketGroup: number) => Promise<boolean>;
  /** Loads the gem states of the hover tooltip of the group. */
  readonly loadGemStates: ComponentProps<typeof SkillGroupTitle>["loadGemStates"];
  readonly onToggleGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly onSetFullDps: (groupIndex: number, includeInFullDps: boolean) => Promise<boolean>;
  readonly onSetImbuedSupport: (
    groupIndex: number,
    imbuedSupport: string | null,
  ) => Promise<boolean>;
  readonly onRemoveGroup: (groupIndex: number) => Promise<boolean>;
  readonly onOptimiseSockets: (groupIndex: number) => Promise<boolean>;
  readonly onUpdateGroup: (input: UpdateSkillGroupInput) => Promise<boolean>;
  readonly onAddGem: (input: AddGemInput) => Promise<boolean>;
  readonly onRemoveGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly onUpdateGem: (input: UpdateGemInput) => Promise<boolean>;
  readonly onSetGemSkillPart: ComponentProps<typeof GemRow>["onSetGemSkillPart"];
}

/**
 * One skill group with its gems, Main badge, order and Full DPS controls, and Add Gem form. The
 * header has the mouse shortcuts of upstream.
 */
function SkillGroupCard({
  group,
  groupIndex,
  isMain = false,
  order,
  game,
  gems,
  ranker,
  slotImbuedElsewhere,
  onToggleGroup,
  onSetMain,
  loadGemStates,
  onToggleGem,
  onSetFullDps,
  onSetImbuedSupport,
  onRemoveGroup,
  onOptimiseSockets,
  onUpdateGroup,
  onAddGem,
  onRemoveGem,
  onUpdateGem,
  onSetGemSkillPart,
}: SkillGroupCardProps): JSX.Element {
  const badge = statusBadge(group.enabled, "Enabled", "Disabled");
  const title = groupTitle(group);
  const spirit = spiritReservationBadge(game, group);
  return (
    <article className={`skill-group ${badge.className}`}>
      <div className="skill-group-header">
        <SkillGroupTitle
          group={group}
          groupIndex={groupIndex}
          title={title}
          isMain={isMain}
          status={badge}
          spirit={spirit}
          buildRevision={ranker.buildRevision}
          loadGemStates={loadGemStates}
          onToggleGroup={onToggleGroup}
          onSetMain={onSetMain}
          onSetFullDps={onSetFullDps}
        />
        <SkillGroupActions
          group={group}
          groupIndex={groupIndex}
          groupTitle={title}
          order={order}
          onSetFullDps={onSetFullDps}
          onRemoveGroup={onRemoveGroup}
          onOptimiseSockets={[onOptimiseSockets].find(() => game === "poe1")}
        />
      </div>
      <SkillGroupControls
        key={`label:${group.label ?? ""}`}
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
      <ul>
        {withKeys(group.gems, (gem) => gem.name_spec).map(({ key, item: gem }, gemIndex) => (
          <GemRow
            key={key}
            game={game}
            gem={gem}
            groupIndex={groupIndex}
            gemIndex={gemIndex}
            onToggleGem={onToggleGem}
            onUpdateGem={onUpdateGem}
            onSetGemSkillPart={onSetGemSkillPart}
            onRemoveGem={onRemoveGem}
          />
        ))}
      </ul>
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
