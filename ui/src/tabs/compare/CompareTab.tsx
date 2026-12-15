// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BuildView, ComparedBuilds, ComparedEdit } from "../../backend/types";
import { COMPARE_VIEWS } from "./compare-views";
import { CompareBuildBar } from "./bars/CompareBuildBar";
import { CompareSetBar } from "./bars/CompareSetBar";
import { CompareSkillBar } from "./bars/CompareSkillBar";
import type { CompareViewName } from "./compare-views";
import type { CompareViewProps } from "./compare-view-props";
import { CompareViewTabs } from "./bars/CompareViewTabs";
import type { JSX } from "react";
import type { Workbench } from "../../state/use-workbench";
import { useCompareViewState } from "./compare-view-props";
import { useComparedBuilds } from "./use-compared-builds";
import { useState } from "react";

interface CompareTabProps {
  /** The active build. */
  readonly build: BuildView | undefined;
  readonly workbench: Workbench;
}

const ACCOUNT_SEPARATOR = " - ";
const NOT_FOUND = -1;

/** Strips a leading `"AccountName - "` prefix, matching upstream `GetShortBuildName`. */
function shortBuildName(name: string): string {
  const index = name.indexOf(ACCOUNT_SEPARATOR);
  if (index !== NOT_FOUND) {
    return name.slice(index + ACCOUNT_SEPARATOR.length);
  }
  return name;
}

/** The name of the active build: its saved file name, or "Your Build" (`GetShortBuildName`). */
function primaryLabel(build: BuildView): string {
  const name = build.active_build_name;
  if (name === null) {
    return "Your Build";
  }
  const base = (name.split("/").pop() ?? name).replace(/\.xml$/u, "");
  return shortBuildName(base);
}

type ViewData = Omit<CompareViewProps, "onEditCompared" | "viewState" | "workbench">;

/** What the views show, when a build and a compared build exist. */
function viewData(
  build: BuildView | undefined,
  view: ComparedBuilds | undefined,
): ViewData | undefined {
  const index = view?.active ?? undefined;
  const compared = view?.build ?? undefined;
  const diff = view?.diff ?? undefined;
  if (build === undefined || index === undefined || compared === undefined || diff === undefined) {
    return undefined;
  }
  return {
    compared,
    comparedLabel: view?.labels[index] ?? "",
    diff,
    index,
    primary: build,
    primaryLabel: primaryLabel(build),
  };
}

/** The Compare tab of upstream `CompareTab.lua`. */
function CompareTab({ build, workbench }: CompareTabProps): JSX.Element {
  const { compare } = workbench;
  const { error, run, show, view } = useComparedBuilds(compare, workbench.buildRevision);
  const [shown, setShown] = useState<CompareViewName>("Summary");
  const viewState = useCompareViewState();
  const data = viewData(build, view);
  async function onEditCompared(edit: ComparedEdit): Promise<boolean> {
    if (data === undefined) {
      return false;
    }
    const { index } = data;
    return run(async () => compare.editComparedBuild(index, edit));
  }
  const View = COMPARE_VIEWS[shown];
  return (
    <section aria-label="Compare" className="tab-panel compare-tab">
      <CompareBuildBar build={build} view={view} workbench={workbench} run={run} show={show} />
      {error !== "" && (
        <p role="alert" className="banner error">
          {error}
        </p>
      )}
      {data === undefined && (
        <div className="compare-empty">
          <p>No comparison build loaded.</p>
          <p className="muted">Click Import... above to import a build to compare against.</p>
        </div>
      )}
      {data !== undefined && (
        <>
          <CompareSetBar
            build={data.compared}
            onSelect={(selection) => {
              void onEditCompared({ kind: "sets", selection });
            }}
          />
          <CompareSkillBar build={data.compared} onEdit={onEditCompared} />
          <CompareViewTabs view={shown} onChange={setShown} />
          <View
            compared={data.compared}
            comparedLabel={data.comparedLabel}
            diff={data.diff}
            index={data.index}
            primary={data.primary}
            primaryLabel={data.primaryLabel}
            viewState={viewState}
            workbench={workbench}
            onEditCompared={onEditCompared}
          />
        </>
      )}
    </section>
  );
}

export { CompareTab };
