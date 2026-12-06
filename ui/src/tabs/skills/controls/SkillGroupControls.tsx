// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null mirrors Rust Option<T> IPC parameters; count limits read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  Game,
  GemOption,
  SkillGroupView,
  UpdateSkillGroupInput,
} from "../../../backend/types";
import { useRef, useState } from "react";
import { ConfigNumberInput } from "../../config/ConfigNumberInput";
import type { JSX } from "react";
import { SlotSelect } from "../../items/SlotSelect";
import { activeSkillOptions } from "./active-skills";
import { socketableSlotsForGame } from "../../../header/game-metadata";

const GROUP_COUNT_MIN = 0;
const GROUP_COUNT_MAX = 999;

interface SkillGroupControlsProps {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly game: Game;
  readonly gemCatalog: readonly GemOption[];
  readonly onUpdateGroup: (input: UpdateSkillGroupInput) => Promise<boolean>;
}

function slotOptionsForGroup(game: Game, currentSlot: string | null): readonly string[] {
  const base = socketableSlotsForGame(game);
  if (currentSlot !== null && !base.includes(currentSlot)) {
    return [...base, currentSlot];
  }
  return base;
}

function normalizeText(raw: string): string | null {
  const trimmed = raw.trim();
  if (trimmed === "") {
    return null;
  }
  return trimmed;
}

function formatGroupCount(count: number | null): string {
  if (count === null) {
    return "";
  }
  return String(count);
}

/** Inline metadata and calculation controls for one skill group. */
function SkillGroupControls({
  group,
  groupIndex,
  groupTitle,
  game,
  gemCatalog,
  onUpdateGroup,
}: SkillGroupControlsProps): JSX.Element {
  const savedLabel = group.label ?? "";
  const [labelDraft, setLabelDraft] = useState(savedLabel);
  const pendingLabelRef = useRef<string | null | undefined>(undefined);
  const slots = slotOptionsForGroup(game, group.slot);
  const activeOptions = activeSkillOptions(group, gemCatalog);
  const groupCountText = formatGroupCount(group.group_count);

  async function commitLabel(): Promise<void> {
    const next = normalizeText(labelDraft);
    setLabelDraft(next ?? "");
    if (next === group.label || pendingLabelRef.current === next) {
      return;
    }
    pendingLabelRef.current = next;
    const ok = await onUpdateGroup({ groupIndex, label: next });
    pendingLabelRef.current = undefined;
    if (!ok) {
      setLabelDraft(savedLabel);
    }
  }

  return (
    <div className="skill-group-controls">
      <label className="gem-field">
        Label{" "}
        <input
          type="text"
          aria-label={`Label of ${groupTitle}`}
          className="group-label-input"
          value={labelDraft}
          placeholder="Optional label"
          onChange={(event) => {
            setLabelDraft(event.target.value);
          }}
          onBlur={() => {
            void commitLabel();
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              void commitLabel();
            }
          }}
        />
      </label>
      <SlotSelect
        label="Slot"
        ariaLabel={`Slot of ${groupTitle}`}
        className="gem-field"
        emptyLabel="None"
        value={group.slot ?? ""}
        slots={slots}
        disabled={group.source !== null}
        onChange={(nextSlot) => {
          void onUpdateGroup({ groupIndex, slot: normalizeText(nextSlot) });
        }}
      />
      <label className="gem-field">
        Count{" "}
        <ConfigNumberInput
          key={`group-count:${groupCountText}`}
          name={`Group count of ${groupTitle}`}
          className="gem-number"
          value={groupCountText}
          min={GROUP_COUNT_MIN}
          max={GROUP_COUNT_MAX}
          integer
          placeholder="Auto"
          onCommit={async (next) => onUpdateGroup({ groupCount: next, groupIndex })}
          onClear={async () => onUpdateGroup({ groupCount: null, groupIndex })}
        />
      </label>
      {activeOptions.length > 1 && (
        <label className="gem-field">
          Active{" "}
          <select
            aria-label={`Main active skill of ${groupTitle}`}
            value={group.main_active_skill}
            onChange={(event) => {
              void onUpdateGroup({ groupIndex, mainActiveSkill: Number(event.target.value) });
            }}
          >
            {activeOptions.map((option) => (
              <option key={option.index} value={option.index}>
                {option.index}: {option.label}
              </option>
            ))}
          </select>
        </label>
      )}
    </div>
  );
}

export { SkillGroupControls };
