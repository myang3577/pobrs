// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// A short ternary picks the placeholder option of an empty list, and 0 is the empty length.
/* oxlint-disable eslint/no-ternary, eslint/no-magic-numbers */

import type { BuildView, ComparedBuilds } from "../../../backend/types";
import { HeaderSelect } from "../../../header/HeaderSelect";
import { ImportCompareModal } from "../import/ImportCompareModal";
import type { JSX } from "react";
import type { Workbench } from "../../../state/use-workbench";
import { useState } from "react";

interface CompareBuildBarProps {
  /** The active build. The import adds builds of its game. */
  readonly build: BuildView | undefined;
  readonly view: ComparedBuilds | undefined;
  readonly workbench: Workbench;
  /** Runs a command that changes the compared builds. */
  readonly run: (action: () => Promise<ComparedBuilds>) => Promise<boolean>;
  /** Shows the result of a command that already ran. */
  readonly show: (view: ComparedBuilds) => void;
}

const NO_BUILDS = [{ label: "", value: "" }];

/** "Compare with:", "Import...", and "Remove" of upstream, and the import popup. */
function CompareBuildBar({ build, view, workbench, run, show }: CompareBuildBarProps): JSX.Element {
  const [importing, setImporting] = useState(false);
  const { compare } = workbench;
  const labels = view?.labels ?? [];
  const active = view?.active ?? undefined;
  const options = labels.map((label, index) => ({ label, value: String(index) }));
  return (
    <div className="compare-bar" role="group" aria-label="Compared builds">
      <HeaderSelect
        label="Compare with:"
        ariaLabel="Compare with"
        disabled={labels.length === 0}
        value={String(active ?? "")}
        options={labels.length === 0 ? NO_BUILDS : options}
        onChange={(value) => {
          void run(async () => compare.selectComparedBuild(Number(value)));
        }}
      />
      <button
        type="button"
        disabled={build === undefined}
        onClick={() => {
          setImporting(true);
        }}
      >
        Import...
      </button>
      <button
        type="button"
        disabled={active === undefined}
        onClick={() => {
          if (active !== undefined) {
            void run(async () => compare.removeComparedBuild(active));
          }
        }}
      >
        Remove
      </button>
      {importing && build !== undefined && (
        <ImportCompareModal
          game={build.game}
          links={workbench}
          savedBuilds={workbench.savedBuilds}
          onAdded={show}
          onAddCode={async (code, label) => compare.addComparedBuild(code, label)}
          onAddSaved={async (name) => compare.addComparedSavedBuild(name)}
          onClose={() => {
            setImporting(false);
          }}
        />
      )}
    </div>
  );
}

export { CompareBuildBar };
