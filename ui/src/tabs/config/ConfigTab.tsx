// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import {
  BOSS_INPUT,
  CUSTOM_MODS_INPUT,
  DEDICATED_INPUTS,
  ENEMY_LEVEL_INPUT,
} from "./config-controls";
import type { BuildView, ConfigView } from "../../backend/types";
import type { BuildEdits } from "../../state/use-build-edits";
import { CharacterChoices } from "./CharacterChoices";
import { CombatToggles } from "./CombatToggles";
import { ConfigValueEditor } from "./ConfigValueEditor";
import { CustomModifiers } from "./CustomModifiers";
import { EnemyPreset } from "./EnemyPreset";
import type { JSX } from "react";
import { SetSelector } from "../sets/SetSelector";

interface ConfigTabProps {
  readonly build: BuildView | undefined;
  readonly edits: BuildEdits;
}

function valueOf(config: readonly ConfigView[], name: string): string | undefined {
  return config.find((input) => input.name === name)?.value;
}

/** Enemy preset, combat toggles, custom modifiers, and the other config inputs of the build. */
function ConfigTab({ build, edits }: ConfigTabProps): JSX.Element {
  const config = build?.config ?? [];
  const rows = config.filter((input) => !DEDICATED_INPUTS.has(input.name));
  const disabled = build === undefined;
  const customMods = valueOf(config, CUSTOM_MODS_INPUT) ?? "";
  return (
    <section aria-label="Config" className="tab-panel">
      <SetSelector
        kind="config_set"
        label="Config Set"
        sets={build?.config_sets ?? []}
        active={build?.active_config_set ?? 1}
        onSelect={edits.handleSetActiveConfigSet}
        onCreate={edits.handleCreateSet}
        onDuplicate={edits.handleDuplicateSet}
        onRename={edits.handleRenameSet}
        onDelete={edits.handleDeleteSet}
      />
      <EnemyPreset
        boss={valueOf(config, BOSS_INPUT)}
        level={valueOf(config, ENEMY_LEVEL_INPUT)}
        disabled={disabled}
        onChange={edits.handleSetConfig}
      />
      {build?.game === "poe1" && (
        <CharacterChoices build={build} onChange={edits.handleSetCharacterChoices} />
      )}
      <CombatToggles config={config} disabled={disabled} onChange={edits.handleSetConfig} />
      <CustomModifiers
        key={customMods}
        saved={customMods}
        disabled={disabled}
        onApply={async (text) =>
          edits.handleSetConfig(CUSTOM_MODS_INPUT, { type: "text", value: text })
        }
      />
      <h3>Other config options</h3>
      {rows.length === 0 && <p className="muted">No other config options set.</p>}
      <table>
        <tbody>
          {rows.map((input) => (
            <tr key={input.name}>
              <th scope="row">{input.name}</th>
              <td>
                <ConfigValueEditor input={input} onChange={edits.handleSetConfig} />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

export { ConfigTab };
