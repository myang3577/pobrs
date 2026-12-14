// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Game, GemView, UpdateGemInput } from "../../../backend/types";
import { GemCorruptionSelect } from "./GemCorruptionSelect";
import { GemCountField } from "./GemCountField";
import { GemEnabledToggle } from "./GemEnabledToggle";
import { GemLevelQualityField } from "./GemLevelQualityField";
import { GemNameCell } from "../gem-select/GemNameCell";
import { GemQualityField } from "./quality/GemQualityField";
import type { GemSlotSource } from "../gem-select/GemNameCell";
import type { JSX } from "react";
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
  readonly gem: GemView;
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

/** Opens the note editor of the gem, when the gem has a note. */
function noteOpener(
  onEditNote: GemRowProps["onEditNote"],
  groupIndex: number,
  gemIndex: number,
): (() => void) | undefined {
  if (onEditNote === undefined) {
    return undefined;
  }
  return () => {
    onEditNote(groupIndex, gemIndex);
  };
}

/** The `x` of the gem, which removes it (`Remove this gem.`). */
function renderRemoveCell({ gem, gemIndex, groupIndex, onRemoveGem }: GemRowProps): JSX.Element {
  return (
    <td>
      <button
        type="button"
        className="gem-delete"
        aria-label={`Remove gem ${gem.name_spec}`}
        title="Remove this gem."
        disabled={gem.is_granted}
        onClick={() => {
          void onRemoveGem(groupIndex, gemIndex);
        }}
      >
        x
      </button>
    </td>
  );
}

function columnCount(game: Game): number {
  if (game === "poe2") {
    return POE2_COLUMNS;
  }
  return POE1_COLUMNS;
}

function rowClass(gem: GemView): string | undefined {
  if (gem.enabled) {
    return undefined;
  }
  return "warn";
}

/**
 * One gem of the selected group, in the upstream columns: `x`, `Gem name:`, `Level:`, `Quality:`,
 * `Enabled:`, `Count:`, `Corrupt:` (`PoE` 2), and the error of the gem. The skills of a Vaal gem
 * have their check boxes on a row below.
 */
function GemRow(props: GemRowProps): JSX.Element {
  const { game, gem, groupIndex, gemIndex, onUpdateGem } = props;
  const level = gem.level ?? GEM_LEVEL_MIN;
  const quality = gem.quality ?? GEM_QUALITY_DEFAULT;
  const base = { gemIndex, groupIndex };
  return (
    <>
      <tr className={rowClass(gem)}>
        {renderRemoveCell(props)}
        <GemNameCell
          source={props.source}
          gem={gem}
          label={`Gem name of ${gem.name_spec}`}
          groupIndex={groupIndex}
          gemIndex={gemIndex}
          highlighted={props.highlighted}
          onHover={props.onHover}
          onHoverEnd={props.onHoverEnd}
          onRemove={() => {
            void props.onRemoveGem(groupIndex, gemIndex);
          }}
          onNote={noteOpener(props.onEditNote, groupIndex, gemIndex)}
        />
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
      </tr>
      {gem.vaal_skills.length > NO_SKILLS && (
        <tr>
          <td colSpan={columnCount(game)}>
            <VaalSkillToggles
              skills={gem.vaal_skills}
              onUpdate={async (update) => onUpdateGem({ ...base, ...update })}
            />
          </td>
        </tr>
      )}
    </>
  );
}

export { GemRow };
