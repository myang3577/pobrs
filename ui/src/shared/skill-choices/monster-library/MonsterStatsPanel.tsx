// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Zero and gem level bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { MonsterLibraryCatalog, MonsterOption } from "../../../backend/types/skill-choices";
import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { computeMonsterStats } from "./monster-stats";

interface MonsterStatsPanelProps {
  readonly game: Game;
  readonly monster: MonsterOption | undefined;
  readonly catalog: MonsterLibraryCatalog;
  /** Text of the `Gem Level:` field: digits only, as upstream `EditControl` with `%D`. */
  readonly gemLevel: string;
  readonly onGemLevelChange: (text: string) => void;
}

interface StatBoxProps {
  readonly label: string;
  readonly value: string;
  readonly wide?: boolean | undefined;
}

function renderStatBox({ label, value, wide = false }: StatBoxProps): JSX.Element {
  const boxClass = ["monster-stat-box", wide && "monster-stat-box-wide"].filter(Boolean).join(" ");
  return (
    <div className={boxClass}>
      <div className="monster-stat-box-label">{label}</div>
      <div className="monster-stat-box-value">{value}</div>
    </div>
  );
}

function formatResists(monster: MonsterOption | undefined): string {
  if (monster === undefined) {
    return "";
  }
  return `${monster.fire_resist} / ${monster.cold_resist} / ${monster.lightning_resist} / ${monster.chaos_resist}`;
}

/** Upstream allows three digits; `computeMonsterStats` clamps the level. */
const GEM_LEVEL_DIGITS = 3;

function statText(value: number | undefined): string {
  if (value === undefined) {
    return "";
  }
  return String(value);
}

/**
 * Right column of the Monster Library (`Build.lua:1887-2023` PoE 1, `Build.lua:1888-2024` PoE 2):
 * monster name banner, Life/ES/Armour/Evasion/Block/Resists/Movement Speed boxes, Gem Level, and
 * Spawns list.
 */
function MonsterStatsPanel({
  game,
  monster,
  catalog,
  gemLevel,
  onGemLevelChange,
}: MonsterStatsPanelProps): JSX.Element {
  const stats =
    monster && computeMonsterStats(monster, { catalog, game, gemLevel: Number(gemLevel) });

  return (
    <section className="monster-stats-panel" aria-label="Minion Stats">
      <div className="monster-stats-banner">{monster?.name ?? "Minion Stats"}</div>
      <div className="monster-stats-grid">
        {renderStatBox({ label: "LIFE", value: statText(stats?.life) })}
        {renderStatBox({ label: "ENERGY SHIELD", value: statText(stats?.energyShield) })}
        {renderStatBox({ label: "ARMOUR", value: statText(stats?.armour) })}
        {renderStatBox({ label: "EVASION", value: statText(stats?.evasion) })}
        {renderStatBox({ label: "BLOCK", value: stats?.block ?? "" })}
        {renderStatBox({ label: "RESISTS", value: formatResists(monster) })}
        {renderStatBox({
          label: "MOVEMENT SPEED",
          value: stats?.movementSpeed ?? "",
          wide: true,
        })}
      </div>
      <label className="monster-gem-level">
        <span>Gem Level:</span>
        <input
          type="text"
          inputMode="numeric"
          aria-label="Gem Level"
          maxLength={GEM_LEVEL_DIGITS}
          value={gemLevel}
          onChange={(event) => {
            onGemLevelChange(event.target.value.replaceAll(/\D/gu, "").slice(0, GEM_LEVEL_DIGITS));
          }}
        />
      </label>
      <div className="monster-spawns">
        <h4>Spawns:</h4>
        <ul className="monster-spawn-list" aria-label="Spawns">
          {(monster?.spawn_locations ?? []).map((location) => (
            <li key={location}>{location}</li>
          ))}
        </ul>
      </div>
    </section>
  );
}

export { MonsterStatsPanel };
