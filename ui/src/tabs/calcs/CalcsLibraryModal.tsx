// Inline handlers and IPC props are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BuildView, IpcClient, MonsterLibrary } from "../../backend/types";
import type { JSX } from "react";
import { MonsterLibraryModal } from "../../shared/skill-choices/monster-library/MonsterLibraryModal";

interface CalcsLibraryModalProps {
  readonly library: MonsterLibrary | undefined;
  readonly build: BuildView | undefined;
  readonly listMonsters: IpcClient["listMonsters"] | undefined;
  readonly onSetMonsterLibrary:
    | ((library: MonsterLibrary, ids: readonly string[]) => Promise<string | undefined>)
    | undefined;
  readonly onClose: () => void;
}

function libraryIds(build: BuildView, library: MonsterLibrary): readonly string[] {
  if (library === "beasts") {
    return build.beast_companions;
  }
  return build.spectres;
}

/** Modal host for Spectre Library and Beast Library opened from `View Skill Details`. */
function CalcsLibraryModal({
  library,
  build,
  listMonsters,
  onSetMonsterLibrary,
  onClose,
}: CalcsLibraryModalProps): JSX.Element | undefined {
  if (
    library === undefined ||
    build === undefined ||
    listMonsters === undefined ||
    onSetMonsterLibrary === undefined
  ) {
    return undefined;
  }
  return (
    <MonsterLibraryModal
      game={build.game}
      library={library}
      ids={libraryIds(build, library)}
      listMonsters={listMonsters}
      onSave={async (ids) => onSetMonsterLibrary(library, ids)}
      onClose={onClose}
    />
  );
}

export { CalcsLibraryModal };
