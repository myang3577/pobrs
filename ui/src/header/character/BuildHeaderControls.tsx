// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null values mirror Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type {
  AllocMode,
  AscendancyView,
  BuildView,
  SetBuildHeaderInput,
} from "../../backend/types";
import type { BuildEdits } from "../../state/edits/use-build-edits";
import { ClassSelects } from "./ClassSelects";
import type { JSX } from "react";
import { LevelControl } from "./LevelControl";
import { LoadoutButton } from "../modals/loadout/LoadoutButton";
import { PointSummary } from "../../tree/toolbar/points/PointSummary";
import { classesForGame } from "../game-metadata";

const NO_ASCENDANCIES: readonly AscendancyView[] = [];
const FIRST = 0;

interface BuildHeaderControlsProps {
  readonly build: BuildView;
  readonly edits: BuildEdits;
  /** Ascendancies and bloodlines of the active tree. */
  readonly ascendancies?: readonly AscendancyView[] | undefined;
  /** Active passive allocation mode (`PoE` 2 weapon sets). */
  readonly allocMode?: AllocMode | undefined;
  /** Cycles `PoE` 2 passive allocation mode when the point display is clicked. */
  readonly onCycleAllocMode?: (() => void) | undefined;
}

function banditOf({ bandit }: BuildView): string | null {
  if (bandit === "Alira" || bandit === "Kraityn" || bandit === "Oak") {
    return bandit;
  }
  return null;
}

/**
 * Point counts, Level, Class, Ascendancy, and bloodline selectors, and loadouts.
 */
function BuildHeaderControls(props: BuildHeaderControlsProps): JSX.Element {
  const { build, edits, ascendancies = NO_ASCENDANCIES, allocMode, onCycleAllocMode } = props;
  const className = build.class_name ?? classesForGame(build.game)[FIRST]?.name ?? "";

  async function setLevel(level: SetBuildHeaderInput["level"]): Promise<boolean> {
    return edits.handleSetBuildHeader({
      ascendancyName: build.ascend_class_name,
      bandit: banditOf(build),
      className,
      level,
    });
  }

  return (
    <div className="header-editors" role="group" aria-label="Build header controls">
      <PointSummary
        game={build.game}
        counts={build.allocation_counts}
        allocMode={allocMode}
        onCycleAllocMode={onCycleAllocMode}
      />
      <LevelControl build={build} onSetLevel={setLevel} />
      <ClassSelects build={build} className={className} edits={edits} ascendancies={ascendancies} />
      <LoadoutButton build={build} onApply={edits.handleSwitchLoadout} />
    </div>
  );
}

export { BuildHeaderControls };
