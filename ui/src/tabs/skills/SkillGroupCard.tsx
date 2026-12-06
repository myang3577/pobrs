// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AddGemInput,
  Game,
  GemOption,
  SkillGroupView,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "../../backend/types";
import { AddGemForm } from "./AddGemForm";
import type { GameList } from "../use-game-list";
import { GemRow } from "./GemRow";
import { ImbuedSupportField } from "./ImbuedSupportField";
import type { JSX } from "react";
import type { SetGemSkillPart } from "./GemRow";
import { SkillGroupControls } from "./controls/SkillGroupControls";
import { statusBadge } from "../../status-badge";
import { withKeys } from "../with-keys";

function groupTitle(group: SkillGroupView): string {
  return group.label ?? group.gems[0]?.name_spec ?? "Skill group";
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
  readonly game: Game;
  readonly gems: GameList<GemOption>;
  /** Whether another group in the same slot already holds an imbued support. */
  readonly slotImbuedElsewhere: boolean;
  readonly onToggleGroup: (groupIndex: number) => Promise<boolean>;
  readonly onToggleGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly onSetFullDps: (groupIndex: number, includeInFullDps: boolean) => Promise<boolean>;
  readonly onSetImbuedSupport: (
    groupIndex: number,
    imbuedSupport: string | null,
  ) => Promise<boolean>;
  readonly onRemoveGroup: (groupIndex: number) => Promise<boolean>;
  readonly onUpdateGroup: (input: UpdateSkillGroupInput) => Promise<boolean>;
  readonly onAddGem: (input: AddGemInput) => Promise<boolean>;
  readonly onRemoveGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly onUpdateGem: (input: UpdateGemInput) => Promise<boolean>;
  readonly onSetGemSkillPart: SetGemSkillPart;
}

/** One skill group with its gems, Full DPS toggle, Delete Group, and inline Add Gem form. */
function SkillGroupCard({
  group,
  groupIndex,
  game,
  gems,
  slotImbuedElsewhere,
  onToggleGroup,
  onToggleGem,
  onSetFullDps,
  onSetImbuedSupport,
  onRemoveGroup,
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
        <h3>
          <label className="check">
            <input
              type="checkbox"
              checked={group.enabled}
              aria-label={`Enable skill group ${title}`}
              onChange={() => {
                void onToggleGroup(groupIndex);
              }}
            />{" "}
            {title}
          </label>
          <span className={`badge ${badge.className}`}>{badge.label}</span>
          {spirit !== undefined && <span className={spirit.className}>{spirit.label}</span>}
        </h3>
        <div className="skill-group-actions">
          <label className="check">
            <input
              type="checkbox"
              checked={group.include_in_full_dps}
              aria-label={`Include ${title} in Full DPS`}
              onChange={(event) => {
                void onSetFullDps(groupIndex, event.target.checked);
              }}
            />
            Include in Full DPS
          </label>
          <button
            type="button"
            aria-label={`Delete skill group ${title}`}
            onClick={() => {
              void onRemoveGroup(groupIndex);
            }}
          >
            Delete Group
          </button>
        </div>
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
      <AddGemForm groupIndex={groupIndex} groupTitle={title} gems={gems} onAddGem={onAddGem} />
    </article>
  );
}

export { SkillGroupCard };
