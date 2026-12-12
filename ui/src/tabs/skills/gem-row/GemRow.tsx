// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop, react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, GemView, UpdateGemInput } from "../../../backend/types";
import type { JSX, MouseEventHandler } from "react";
import { GemCalcFields } from "./GemCalcFields";
import { GemHoverPreview } from "../../../assets/ui-art/GemHoverPreview";
import { GemIcon } from "../../../assets/ui-art/GemIcon";
import { GemOwnFields } from "./GemOwnFields";
import { gemColorClass } from "../../../assets/ui-art/gem-tooltip/gem-tooltip-format";
import { statusBadge } from "../../../shared/status-badge";
import { useState } from "react";

const GEM_LEVEL_MIN = 1;
const GEM_QUALITY_MIN = 0;

/** Selects the 1-based skill part of a gem. Resolves to whether the edit worked. */
type SetGemSkillPart = (
  groupIndex: number,
  gemIndex: number,
  skillPart: number,
) => Promise<boolean>;

interface GemRowProps {
  readonly game: Game;
  readonly gem: GemView;
  readonly groupIndex: number;
  readonly gemIndex: number;
  readonly onToggleGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly onUpdateGem: (input: UpdateGemInput) => Promise<boolean>;
  readonly onSetGemSkillPart: SetGemSkillPart;
  readonly onRemoveGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  /**
   * Opens the editor of the build planner note of the gem, on Shift + right-click
   * (`GemSelectControl.lua:796`). Only `PoE` 2 gems have one.
   */
  readonly onEditNote?: ((groupIndex: number, gemIndex: number) => void) | undefined;
}

/** Opens the note editor on Shift + right-click, when the gem has a note. */
function noteMenu(
  onEditNote: GemRowProps["onEditNote"],
  groupIndex: number,
  gemIndex: number,
): MouseEventHandler | undefined {
  if (onEditNote === undefined) {
    return undefined;
  }
  return (event) => {
    if (event.shiftKey) {
      event.preventDefault();
      onEditNote(groupIndex, gemIndex);
    }
  };
}

/** One gem with enable toggle, level/quality/count/mine/stage/part controls, and Remove button. */
function GemRow({
  game,
  gem,
  groupIndex,
  gemIndex,
  onToggleGem,
  onUpdateGem,
  onSetGemSkillPart,
  onRemoveGem,
  onEditNote,
}: GemRowProps): JSX.Element {
  const [hovered, setHovered] = useState(false);
  const level = gem.level ?? GEM_LEVEL_MIN;
  const quality = gem.quality ?? GEM_QUALITY_MIN;
  const skillId = gem.skill_id ?? undefined;
  const nameClass = gemColorClass(gem.color);
  function showPreview(): void {
    setHovered(true);
  }
  function hidePreview(): void {
    setHovered(false);
  }
  const handleNoteMenu = noteMenu(onEditNote, groupIndex, gemIndex);
  return (
    <li className={statusBadge(gem.enabled, "", "").className}>
      {/* Focus on the checkbox, or on the name of a granted gem, shows the preview too. */}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions */}
      <label
        className="check"
        onMouseEnter={showPreview}
        onMouseLeave={hidePreview}
        onContextMenu={handleNoteMenu}
      >
        <input
          type="checkbox"
          checked={gem.enabled}
          disabled={gem.is_granted}
          aria-label={`Enable gem ${gem.name_spec}`}
          onChange={() => {
            void onToggleGem(groupIndex, gemIndex);
          }}
          onFocus={showPreview}
          onBlur={hidePreview}
        />{" "}
        <GemIcon nameSpec={gem.name_spec} skillId={skillId} />
        {!gem.is_granted && <span className={nameClass}>{gem.name_spec}</span>}
      </label>
      {gem.is_granted && (
        <button
          type="button"
          className={`gem-name ${nameClass}`}
          onMouseEnter={showPreview}
          onMouseLeave={hidePreview}
          onFocus={showPreview}
          onBlur={hidePreview}
        >
          {gem.name_spec}
        </button>
      )}{" "}
      <span className="gem-fields">
        <GemOwnFields
          gem={gem}
          level={level}
          quality={quality}
          onUpdate={async (update) => onUpdateGem({ gemIndex, groupIndex, ...update })}
        />
        <GemCalcFields
          game={game}
          gem={gem}
          groupIndex={groupIndex}
          gemIndex={gemIndex}
          onUpdateGem={onUpdateGem}
          onSetGemSkillPart={onSetGemSkillPart}
        />
      </span>
      {!gem.enabled && <span className="muted"> (disabled)</span>}{" "}
      {!gem.is_granted && (
        <button
          type="button"
          className="gem-remove"
          aria-label={`Remove gem ${gem.name_spec}`}
          onClick={() => {
            void onRemoveGem(groupIndex, gemIndex);
          }}
        >
          Remove
        </button>
      )}
      {hovered && (
        <GemHoverPreview
          nameSpec={gem.name_spec}
          skillId={skillId}
          level={level}
          quality={quality}
          socket={{ gem_index: gemIndex, group_index: groupIndex }}
        />
      )}
    </li>
  );
}

export { GemRow };
