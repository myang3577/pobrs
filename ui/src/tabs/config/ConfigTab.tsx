// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

import { configSearchMatches, visibleGeneralInputs } from "./general/config-search";
import type { BuildEdits } from "../../state/use-build-edits";
import type { BuildView } from "../../backend/types";
import { ConfigSearchBox } from "./general/ConfigSearchBox";
import { ConfigSections } from "./ConfigSections";
import { GeneralOptions } from "./general/GeneralOptions";
import type { JSX } from "react";
import { SetSelector } from "../sets/SetSelector";
import type { TabDrafts } from "../../state/use-tab-drafts";
import { dedicatedInputsFor } from "./config-options";
import { useState } from "react";

interface ConfigTabProps {
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
  /** Increments when New, Import, or Load replaces the build. */
  readonly buildGeneration: number;
  readonly drafts: TabDrafts;
}

const FIRST_SET = 1;

/** Config set selector, search, config sections, and remaining config inputs. */
function ConfigTab({ build, edits, buildGeneration, drafts }: ConfigTabProps): JSX.Element {
  const [query, setQuery] = useState("");
  const game = build?.game ?? "poe1";
  const config = build?.config ?? [];
  const dedicated = dedicatedInputsFor(game);
  const generalInputs = visibleGeneralInputs(config, dedicated, query);
  const matches = configSearchMatches(game, query, generalInputs);
  return (
    <section aria-label="Config" className="tab-panel">
      <SetSelector
        kind="config_set"
        label="Config Set"
        sets={build?.config_sets ?? []}
        active={build?.active_config_set ?? FIRST_SET}
        onSelect={edits.handleSetActiveConfigSet}
        onCreate={edits.handleCreateSet}
        onDuplicate={edits.handleDuplicateSet}
        onRename={edits.handleRenameSet}
        onDelete={edits.handleDeleteSet}
      />
      <ConfigSearchBox query={query} anyMatch={matches.any} onChange={setQuery} />
      <ConfigSections
        build={build}
        edits={edits}
        buildGeneration={buildGeneration}
        customModsDraft={drafts.customMods}
        query={query}
        matches={matches}
      />
      <GeneralOptions
        inputs={generalInputs}
        hasInputs={config.some((input) => !dedicated.has(input.name))}
        disabled={build === undefined}
        onChange={edits.handleSetConfig}
        onRemove={edits.handleRemoveConfig}
      />
    </section>
  );
}

export { ConfigTab };
