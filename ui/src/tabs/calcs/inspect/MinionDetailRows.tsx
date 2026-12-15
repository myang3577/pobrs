// Inline handlers and DOM events are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Single-option checks read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  MinionChoices,
  MonsterLibrary,
  SkillChoicesUpdate,
} from "../../../backend/types/skill-choices";
import type { Game } from "../../../backend/types";
import { IndexedSelectRow } from "./IndexedSelectRow";
import type { JSX } from "react";
import { searchMatchAttr } from "../sections/lua-pattern";

interface MinionDetailRowsProps {
  readonly game: Game;
  readonly hasMinion: boolean;
  readonly showMinion: boolean;
  readonly minion: MinionChoices | null | undefined;
  readonly search: string;
  readonly onShowMinionChange: (show: boolean) => void;
  readonly onChangeChoice: (update: SkillChoicesUpdate) => Promise<boolean>;
  readonly onOpenLibrary?: ((library: MonsterLibrary) => void) | undefined;
}

interface LibraryRowSpec {
  readonly label: string;
  readonly buttonText: string;
  readonly library: MonsterLibrary;
  readonly search: string;
  readonly onOpenLibrary: (library: MonsterLibrary) => void;
}

const SHOW_MINION_HELP = "Show stats for the minion instead of the player.";
const EMPTY_SPECTRE_OPTIONS = [{ id: "", name: "<No spectres in build>" }] as const;

function minionUpdate(minion: MinionChoices, value: string): SkillChoicesUpdate {
  if (minion.source === "item_sets") {
    return { minion_item_set: Number(value) };
  }
  return { minion: value };
}

function renderMinionSelectRow(
  minion: MinionChoices,
  search: string,
  onChangeChoice: (update: SkillChoicesUpdate) => Promise<boolean>,
): JSX.Element {
  const empty = minion.options.length === 0;
  let options: readonly { readonly id: string; readonly name: string }[] = minion.options;
  if (empty) {
    options = EMPTY_SPECTRE_OPTIONS;
  }
  return (
    <tr>
      <th scope="row" data-search-match={searchMatchAttr("Minion", search)}>
        Minion:
      </th>
      <td>
        <select
          aria-label="Minion"
          className="calcs-select calcs-select-minion"
          disabled={minion.options.length <= 1}
          value={minion.selected ?? ""}
          onChange={(event) => {
            if (!empty) {
              void onChangeChoice(minionUpdate(minion, event.target.value));
            }
          }}
        >
          {options.map((opt) => (
            <option key={opt.id} value={opt.id}>
              {opt.name}
            </option>
          ))}
        </select>
      </td>
    </tr>
  );
}

function renderLibraryRow({
  label,
  buttonText,
  library,
  search,
  onOpenLibrary,
}: LibraryRowSpec): JSX.Element {
  return (
    <tr>
      <th scope="row" data-search-match={searchMatchAttr(label, search)}>
        {label}:
      </th>
      <td>
        <button
          type="button"
          className="calcs-library-btn"
          onClick={() => {
            onOpenLibrary(library);
          }}
        >
          {buttonText}
        </button>
      </td>
    </tr>
  );
}

/**
 * Upstream minion rows inside `View Skill Details` (`CalcsTab.lua:93-125`, PoE 2 `:104-165`):
 * Show Minion Stats, Minion, Spectre Library, Beast Library (PoE 2), Minion Skill,
 * and Minion Skill Stat Set (PoE 2).
 */
function MinionDetailRows({
  game,
  hasMinion,
  showMinion,
  minion,
  search,
  onShowMinionChange,
  onChangeChoice,
  onOpenLibrary,
}: MinionDetailRowsProps): JSX.Element {
  const hasMinionChoices = minion !== null && minion !== undefined;
  const showSpectreLibrary =
    hasMinionChoices &&
    minion.source === "spectres" &&
    onOpenLibrary !== undefined &&
    (game === "poe1" || !showMinion);
  const showBeastLibrary =
    game === "poe2" &&
    hasMinionChoices &&
    minion.source === "beasts" &&
    onOpenLibrary !== undefined &&
    !showMinion;

  return (
    <>
      {hasMinion && (
        <tr>
          <th scope="row" data-search-match={searchMatchAttr("Show Minion Stats", search)}>
            Show Minion Stats:
          </th>
          <td>
            <input
              type="checkbox"
              aria-label="Show Minion Stats"
              title={SHOW_MINION_HELP}
              checked={showMinion}
              onChange={(event) => {
                onShowMinionChange(event.target.checked);
              }}
            />
          </td>
        </tr>
      )}
      {hasMinionChoices && renderMinionSelectRow(minion, search, onChangeChoice)}
      {showSpectreLibrary &&
        renderLibraryRow({
          buttonText: "Manage Spectres...",
          label: "Spectre Library",
          library: "spectres",
          onOpenLibrary,
          search,
        })}
      {showBeastLibrary &&
        renderLibraryRow({
          buttonText: "Manage Beasts...",
          label: "Beast Library",
          library: "beasts",
          onOpenLibrary,
          search,
        })}
      {hasMinionChoices && minion.skills.length > 0 && (
        <IndexedSelectRow
          label="Minion Skill"
          className="calcs-select calcs-select-minion-skill"
          options={minion.skills}
          selected={minion.skill}
          disabled={minion.skills.length <= 1}
          search={search}
          onSelect={(minion_skill) => {
            void onChangeChoice({ minion_skill });
          }}
        />
      )}
      {game === "poe2" && hasMinionChoices && minion.stat_sets.length > 0 && (
        <IndexedSelectRow
          label="Minion Skill Stat Set"
          className="calcs-select calcs-select-minion-skill"
          options={minion.stat_sets}
          selected={minion.stat_set}
          disabled={minion.stat_sets.length <= 1}
          search={search}
          onSelect={(minion_stat_set) => {
            void onChangeChoice({ minion_stat_set });
          }}
        />
      )}
    </>
  );
}

export { MinionDetailRows };
