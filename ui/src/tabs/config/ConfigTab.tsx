// Inline props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

import type { BuildView, Game } from "../../backend/types";
import { gameListNotice, noticeRole, useGameList } from "../use-game-list";
import type { BuildEdits } from "../../state/edits/use-build-edits";
import { ConfigCatalog } from "./catalog/ConfigCatalog";
import type { ConfigSection } from "../../backend/types/config";
import type { JSX } from "react";
import { SetSelector } from "../sets/SetSelector";
import type { TabDrafts } from "../../state/use-tab-drafts";

interface ConfigTabProps {
  readonly build: BuildView | undefined;
  readonly game: Game;
  /** Whether the data of the game is loaded. */
  readonly loaded: boolean;
  readonly edits: BuildEdits;
  /** Increments when New, Import, or Load replaces the build. */
  readonly buildGeneration: number;
  readonly drafts: TabDrafts;
  readonly listConfigOptions: (game: Game) => Promise<readonly ConfigSection[]>;
}

const FIRST_SET = 1;

/** Config set selector and the config options of the game. */
function ConfigTab(props: ConfigTabProps): JSX.Element {
  const { build, game, loaded, edits, buildGeneration, drafts, listConfigOptions } = props;
  const sections = useGameList(listConfigOptions, game, {
    enabled: build !== undefined,
    loaded,
  });
  const notice = gameListNotice(sections, "config options");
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
        onMove={edits.handleMoveSet}
      />
      {notice !== undefined && (
        <p className="muted" role={noticeRole(sections)}>
          {notice}
        </p>
      )}
      {build?.game === game && sections.status !== "loading" && (
        <ConfigCatalog
          build={build}
          sections={sections.items}
          edits={edits}
          buildGeneration={buildGeneration}
          drafts={drafts}
        />
      )}
    </section>
  );
}

export { ConfigTab };
