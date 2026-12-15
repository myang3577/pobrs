// Inline props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

import type { BuildView, Game, IpcClient } from "../../backend/types";
import { gameListNotice, noticeRole, useGameList } from "../use-game-list";
import type { BuildEdits } from "../../state/edits/use-build-edits";
import { BuildSetControls } from "../sets/BuildSetControls";
import { ConfigCatalog } from "./catalog/ConfigCatalog";
import type { ConfigSection } from "../../backend/types/config";
import type { JSX } from "react";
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
  readonly previewConfigValue: IpcClient["previewConfigValue"];
  readonly previewCustomModBlock: IpcClient["previewCustomModBlock"];
  readonly checkCustomModLines: IpcClient["checkCustomModLines"];
  readonly listModBrowserEntries: IpcClient["listModBrowserEntries"];
  readonly listConfigOptions: (game: Game) => Promise<readonly ConfigSection[]>;
}

const FIRST_SET = 1;

/** Config set selector and the config options of the game. */
function ConfigTab(props: ConfigTabProps): JSX.Element {
  const {
    build,
    game,
    loaded,
    edits,
    buildGeneration,
    drafts,
    listConfigOptions,
    previewConfigValue,
    previewCustomModBlock,
    checkCustomModLines,
    listModBrowserEntries,
  } = props;
  const sections = useGameList(listConfigOptions, game, {
    enabled: build !== undefined,
    loaded,
  });
  const notice = gameListNotice(sections, "config options");
  return (
    <section aria-label="Configuration" className="tab-panel">
      <BuildSetControls
        kind="config_set"
        label="Config set:"
        sets={build?.config_sets ?? []}
        active={build?.active_config_set ?? FIRST_SET}
        onSelect={edits.handleSetActiveConfigSet}
        edits={edits}
      />
      {notice !== undefined && (
        <p className="muted" role={noticeRole(sections)}>
          {notice}
        </p>
      )}
      {build?.game === game && sections.status !== "loading" && (
        <ConfigCatalog
          build={build}
          game={game}
          loaded={loaded}
          sections={sections.items}
          edits={edits}
          buildGeneration={buildGeneration}
          drafts={drafts}
          preview={previewConfigValue}
          previewCustomModBlock={previewCustomModBlock}
          checkCustomModLines={checkCustomModLines}
          listModBrowserEntries={listModBrowserEntries}
        />
      )}
    </section>
  );
}

export { ConfigTab };
