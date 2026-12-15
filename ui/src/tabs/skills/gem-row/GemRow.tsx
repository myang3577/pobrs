// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { Game, GemView, UpdateGemInput } from "../../../backend/types";
import { GemCorruptionSelect } from "./GemCorruptionSelect";
import { GemCountField } from "./GemCountField";
import { GemEnabledToggle } from "./GemEnabledToggle";
import { GemLevelQualityField } from "./GemLevelQualityField";
import { GemNameCell } from "../gem-select/GemNameCell";
import { GemQualityField } from "./quality/GemQualityField";
import type { GemSlotSource } from "../gem-select/GemNameCell";
import type { JSX } from "react";
import { NewGemCells } from "./NewGemCells";
import { VaalSkillToggles } from "./VaalSkillToggles";

const GEM_LEVEL_MIN = 1;
const GEM_LEVEL_MAX = 40;
const GEM_QUALITY_DEFAULT = 0;
const NO_SKILLS = 0;
/** `x`, the name, the level, the quality, `Enabled:`, `Count:`, and the error. */
const POE1_COLUMNS = 7;
/** `Corrupt:` is one more column in `PoE` 2. */
const POE2_COLUMNS = 8;

interface GemRowProps {
  readonly game: Game;
  readonly source: GemSlotSource;
  /** The gem of the slot. `undefined` for the slot after the last gem, which adds a gem. */
  readonly gem: GemView | undefined;
  /** The title of the group, which names the controls of the slot after the last gem. */
  readonly groupTitle: string;
  readonly groupIndex: number;
  readonly gemIndex: number;
  /** Whether the hovered gem supports this gem or this gem supports it. */
  readonly highlighted: boolean;
  /** Whether the gem is in a socket of its color (`PoE` 1). */
  readonly matchesSocket: boolean;
  readonly onHover: (gemIndex: number) => void;
  readonly onHoverEnd: () => void;
  readonly onToggleGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  readonly onUpdateGem: (input: UpdateGemInput) => Promise<boolean>;
  readonly onRemoveGem: (groupIndex: number, gemIndex: number) => Promise<boolean>;
  /**
   * Opens the editor of the build planner note of the gem, on Shift + right-click
   * (`GemSelectControl.lua:796`). Only `PoE` 2 gems have one.
   */
  readonly onEditNote?: ((groupIndex: number, gemIndex: number) => void) | undefined;
}

function noAction(): void {
  // The slot after the last gem has no gem to highlight.
}

/** Opens the note editor of the gem, when the gem has a note. */
function noteOpener({
  gem,
  gemIndex,
  groupIndex,
  onEditNote,
}: GemRowProps): (() => void) | undefined {
  if (onEditNote === undefined || gem === undefined) {
    return undefined;
  }
  return () => {
    onEditNote(groupIndex, gemIndex);
  };
}

/** The `x` of the gem, which removes it (`Remove this gem.`). */
function renderRemoveCell(props: GemRowProps): JSX.Element {
  const { gem, gemIndex, groupIndex, onRemoveGem } = props;
  let label = `Remove the new gem of ${props.groupTitle}`;
  if (gem !== undefined) {
    label = `Remove gem ${gem.name_spec}`;
  }
  return (
    <td>
      <button
        type="button"
        className="gem-delete"
        aria-label={label}
        title="Remove this gem."
        disabled={gem === undefined || gem.is_granted}
        onClick={() => {
          void onRemoveGem(groupIndex, gemIndex);
        }}
      >
        x
      </button>
    </td>
  );
}

interface HoverHandlers {
  readonly handleHover: GemRowProps["onHover"];
  readonly handleHoverEnd: GemRowProps["onHoverEnd"];
}

/** The support highlight of a gem. The slot after the last gem has no gem to highlight. */
function hoverHandlers(props: GemRowProps): HoverHandlers {
  if (props.gem === undefined) {
    return { handleHover: noAction, handleHoverEnd: noAction };
  }
  return { handleHover: props.onHover, handleHoverEnd: props.onHoverEnd };
}

/** The `Gem name:` cell: the gem combobox, which adds the gem of an empty slot. */
function renderNameCell(props: GemRowProps): JSX.Element {
  const { gem, groupIndex, gemIndex } = props;
  const { handleHover, handleHoverEnd } = hoverHandlers(props);
  let label = `Gem name for ${props.groupTitle}`;
  if (gem !== undefined) {
    label = `Gem name of ${gem.name_spec}`;
  }
  return (
    <GemNameCell
      source={props.source}
      gem={gem}
      label={label}
      groupIndex={groupIndex}
      gemIndex={gemIndex}
      highlighted={props.highlighted}
      onHover={handleHover}
      onHoverEnd={handleHoverEnd}
      onRemove={() => {
        void props.onRemoveGem(groupIndex, gemIndex);
      }}
      onNote={noteOpener(props)}
    />
  );
}

/** The cells after `Gem name:` of a slot that has a gem. */
function renderGemCells(props: GemRowProps, gem: GemView): JSX.Element {
  const { game, groupIndex, gemIndex, onUpdateGem } = props;
  const level = gem.level ?? GEM_LEVEL_MIN;
  const quality = gem.quality ?? GEM_QUALITY_DEFAULT;
  const base = { gemIndex, groupIndex };
  return (
    <>
      <td>
        <GemLevelQualityField
          name={`Level of ${gem.name_spec}`}
          value={level}
          fixed={gem.is_granted}
          min={GEM_LEVEL_MIN}
          max={GEM_LEVEL_MAX}
          onCommit={async (next) => onUpdateGem({ ...base, level: next })}
        />
      </td>
      <td>
        <GemQualityField
          game={game}
          gem={gem}
          matchesSocket={props.matchesSocket}
          level={level}
          quality={quality}
          groupIndex={groupIndex}
          gemIndex={gemIndex}
          onCommit={async (next) => onUpdateGem({ ...base, quality: next })}
        />
      </td>
      <td className="gem-enabled-cell">
        <GemEnabledToggle
          gem={gem}
          groupIndex={groupIndex}
          gemIndex={gemIndex}
          onToggleGem={props.onToggleGem}
        />
      </td>
      <td>
        <GemCountField
          game={game}
          gem={gem}
          onCommit={async (next) => onUpdateGem({ ...base, count: next })}
        />
      </td>
      {game === "poe2" && (
        <td>
          {gem.corruption !== null && !gem.is_support && (
            <GemCorruptionSelect
              gemName={gem.name_spec}
              corruption={gem.corruption}
              onChange={(corruption) => {
                void onUpdateGem({ ...base, corruption });
              }}
            />
          )}
        </td>
      )}
      <td className="gem-error">{gem.err_msg}</td>
    </>
  );
}

/** The cells after `Gem name:`. They are empty and disabled until the slot has a gem. */
function renderCells(props: GemRowProps): JSX.Element {
  if (props.gem === undefined) {
    return <NewGemCells game={props.game} groupTitle={props.groupTitle} />;
  }
  return renderGemCells(props, props.gem);
}

function columnCount(game: Game): number {
  if (game === "poe2") {
    return POE2_COLUMNS;
  }
  return POE1_COLUMNS;
}

function rowClass(gem: GemView | undefined): string | undefined {
  if (gem === undefined || gem.enabled) {
    return undefined;
  }
  return "warn";
}

/**
 * One gem slot of the selected group, in the upstream columns: `x`, `Gem name:`, `Level:`,
 * `Quality:`, `Enabled:`, `Count:`, `Corrupt:` (`PoE` 2), and the error of the gem. The slot after
 * the last gem has only its gem combobox. The skills of a Vaal gem have their check boxes on a row
 * below. A slot keeps its gem combobox when its gem changes, so the focus stays in it.
 */
function GemRow(props: GemRowProps): JSX.Element {
  const { game, gem, groupIndex, gemIndex, onUpdateGem } = props;
  return (
    <>
      <tr className={rowClass(gem)}>
        {renderRemoveCell(props)}
        {renderNameCell(props)}
        {renderCells(props)}
      </tr>
      {gem !== undefined && gem.vaal_skills.length > NO_SKILLS && (
        <tr>
          <td colSpan={columnCount(game)}>
            <VaalSkillToggles
              skills={gem.vaal_skills}
              onUpdate={async (update) => onUpdateGem({ gemIndex, groupIndex, ...update })}
            />
          </td>
        </tr>
      )}
    </>
  );
}

export { GemRow };
