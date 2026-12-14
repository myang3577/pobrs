// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

// The line of a side is a small local component of the lines.
/* oxlint-disable react/no-multi-comp */

import { Fragment } from "react";
import type { JSX } from "react";

type Side = "compared" | "primary";

/** A hovered line whose breakdown shows: the skills of the buffs or of the curses of a side. */
interface EffectHover {
  readonly side: Side;
  /** The breakdown cell, `SkillBuffs` or `SkillDebuffs`. */
  readonly cellId: string;
  readonly anchor: HTMLElement;
}

interface CompareEffectLinesProps {
  /** The text outputs of the calculation of each build, for example `BuffList`. */
  readonly primary: Readonly<Record<string, string>>;
  readonly compared: Readonly<Record<string, string>>;
  readonly onHover: (hover: EffectHover) => void;
  readonly onHoverEnd: () => void;
}

interface EffectLine {
  readonly label: string;
  readonly output: string;
  /** The breakdown that a hover of the line shows. */
  readonly breakdown?: string;
}

/** The info lines of upstream `DrawCalcsSkillHeader`, in order. */
const EFFECT_LINES: readonly EffectLine[] = [
  { breakdown: "SkillBuffs", label: "Aura/Buff Skills", output: "BuffList" },
  { label: "Combat Buffs", output: "CombatList" },
  { breakdown: "SkillDebuffs", label: "Curses/Debuffs", output: "CurseList" },
];
const EMPTY = "";

function SideLine({
  line,
  side,
  text,
  onHover,
  onHoverEnd,
}: Pick<CompareEffectLinesProps, "onHover" | "onHoverEnd"> & {
  readonly line: EffectLine;
  readonly side: Side;
  readonly text: string;
}): JSX.Element {
  const { breakdown } = line;
  if (text === EMPTY) {
    return <span />;
  }
  const content = `${line.label}: ${text}`;
  if (breakdown === undefined) {
    return <span>{content}</span>;
  }
  function show(event: { readonly currentTarget: HTMLElement }): void {
    if (breakdown !== undefined) {
      onHover({ anchor: event.currentTarget, cellId: breakdown, side });
    }
  }
  return (
    <button
      type="button"
      className="hover-label"
      onBlur={onHoverEnd}
      onFocus={show}
      onMouseEnter={show}
      onMouseLeave={onHoverEnd}
    >
      {content}
    </button>
  );
}

/**
 * The buffs, combat buffs, and curses of each build under its skill header, where either build has
 * them. A hover of the buffs or the curses of a build shows the skills that give them.
 */
function CompareEffectLines(props: CompareEffectLinesProps): JSX.Element {
  const { primary, compared, onHover, onHoverEnd } = props;
  const shown = EFFECT_LINES.filter(
    ({ output }) => (primary[output] ?? EMPTY) !== EMPTY || (compared[output] ?? EMPTY) !== EMPTY,
  );
  return (
    <div className="compare-sides compare-calcs-effects">
      {shown.map((line) => (
        <Fragment key={line.output}>
          <SideLine
            line={line}
            side="primary"
            text={primary[line.output] ?? EMPTY}
            onHover={onHover}
            onHoverEnd={onHoverEnd}
          />
          <SideLine
            line={line}
            side="compared"
            text={compared[line.output] ?? EMPTY}
            onHover={onHover}
            onHoverEnd={onHoverEnd}
          />
        </Fragment>
      ))}
    </div>
  );
}

export { CompareEffectLines };
export type { EffectHover };
