// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null values mirror Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { AscendancyView, BuildView, SetBuildHeaderInput } from "../../backend/types";
import type { BuildEdits } from "../../state/edits/use-build-edits";
import { ClassPortrait } from "../../assets/ui-art/ClassPortrait";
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
}

function banditOf({ bandit }: BuildView): string | null {
  if (bandit === "Alira" || bandit === "Kraityn" || bandit === "Oak") {
    return bandit;
  }
  return null;
}

/**
 * Class portrait, point counts, Level, Class, Ascendancy, and bloodline selectors, and loadouts.
 */
function BuildHeaderControls(props: BuildHeaderControlsProps): JSX.Element {
  const { build, edits, ascendancies = NO_ASCENDANCIES } = props;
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
      <ClassPortrait ascendClassName={build.ascend_class_name} className={className} />
      <PointSummary counts={build.allocation_counts} />
      <LevelControl build={build} onSetLevel={setLevel} />
      <ClassSelects build={build} className={className} edits={edits} ascendancies={ascendancies} />
      <LoadoutButton build={build} onApply={edits.handleSwitchLoadout} />
    </div>
  );
}

export { BuildHeaderControls };
