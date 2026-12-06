// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { BOSS_INPUT, ENEMY_LEVEL_INPUT, dedicatedInputsFor } from "./config-options";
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

/** Enemy preset, combat options, quests, custom modifier blocks, and remaining config inputs. */
function ConfigTab({ build, edits }: ConfigTabProps): JSX.Element {
  const game = build?.game ?? "poe1";
  const config = build?.config ?? [];
  const dedicated = dedicatedInputsFor(game);
  const rows = config.filter((input) => !dedicated.has(input.name));
  const disabled = build === undefined;
  const customModBlocks = build?.custom_mod_blocks ?? [];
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
        onRemove={edits.handleRemoveConfig}
      />
      {build?.game === "poe1" && (
        <CharacterChoices build={build} onChange={edits.handleSetCharacterChoices} />
      )}
      <CombatToggles
        game={game}
        config={config}
        disabled={disabled}
        onChange={edits.handleSetConfig}
        onRemove={edits.handleRemoveConfig}
      />
      <CustomModifiers
        key={JSON.stringify(customModBlocks)}
        saved={customModBlocks}
        disabled={disabled}
        onApply={edits.handleSetCustomModBlocks}
      />
      <h3>Other config options</h3>
      {rows.length === 0 && <p className="muted">No other config options set.</p>}
      <table>
        <tbody>
          {rows.map((input) => (
            <tr key={input.name}>
              <th scope="row">{input.name}</th>
              <td>
                <ConfigValueEditor
                  key={`${input.name}:${input.value}`}
                  input={input}
                  onChange={edits.handleSetConfig}
                />
              </td>
              <td>
                <button
                  type="button"
                  disabled={disabled}
                  aria-label={`Remove ${input.name}`}
                  onClick={() => {
                    void edits.handleRemoveConfig(input.name);
                  }}
                >
                  Remove
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

export { ConfigTab };
