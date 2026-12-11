// Inline props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

// The first config set is 1.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { BOSS_INPUT, ENEMY_LEVEL_INPUT } from "./config-options";
import type { BuildEdits } from "../../state/use-build-edits";
import type { BuildView } from "../../backend/types";
import { CharacterChoices } from "./CharacterChoices";
import { CombatToggles } from "./CombatToggles";
import type { ConfigSearchMatches } from "./general/config-search";
import { CustomModifiers } from "./CustomModifiers";
import { EnemyPreset } from "./EnemyPreset";
import type { JSX } from "react";
import type { TabDrafts } from "../../state/use-tab-drafts";
import { customModsScope } from "../../state/use-tab-drafts";

interface ConfigSectionsProps {
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
  readonly buildGeneration: number;
  readonly customModsDraft: TabDrafts["customMods"];
  readonly query: string;
  readonly matches: ConfigSearchMatches;
}

/** Enemy preset, character choices, combat options, quests, and custom modifier blocks. */
function ConfigSections({
  build,
  edits,
  buildGeneration,
  customModsDraft,
  query,
  matches,
}: ConfigSectionsProps): JSX.Element {
  const game = build?.game ?? "poe1";
  const config = build?.config ?? [];
  const disabled = build === undefined;
  const byName = new Map(config.map((input) => [input.name, input.value]));
  const customModBlocks = build?.custom_mod_blocks ?? [];
  const savedBlocks = `${build?.active_config_set ?? 1}|${JSON.stringify(customModBlocks)}`;
  return (
    <>
      {matches.enemy && (
        <EnemyPreset
          boss={byName.get(BOSS_INPUT)}
          level={byName.get(ENEMY_LEVEL_INPUT)}
          disabled={disabled}
          onChange={edits.handleSetConfig}
          onRemove={edits.handleRemoveConfig}
        />
      )}
      {build?.game === "poe1" && matches.character && (
        <CharacterChoices build={build} onChange={edits.handleSetCharacterChoices} />
      )}
      <CombatToggles
        game={game}
        values={byName}
        disabled={disabled}
        query={query}
        onChange={edits.handleSetConfig}
        onRemove={edits.handleRemoveConfig}
      />
      {/* Without a build of the active game, the draft of the other game's build stays kept. */}
      {matches.customMods && build !== undefined && (
        <CustomModifiers
          key={savedBlocks}
          saved={customModBlocks}
          draftSlot={customModsDraft}
          draftScope={customModsScope(buildGeneration, build)}
          onApply={edits.handleSetCustomModBlocks}
        />
      )}
    </>
  );
}

export { ConfigSections };
