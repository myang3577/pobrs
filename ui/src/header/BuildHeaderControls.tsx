// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Null values mirror Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { POE1_BANDITS, ascendanciesForClass, classesForGame } from "./game-metadata";
import type { BuildEdits } from "../state/use-build-edits";
import type { BuildView } from "../backend/types";
import { ClassPortrait } from "../assets/ui-art/ClassPortrait";
import { ConfigNumberInput } from "../tabs/config/ConfigNumberInput";
import { HeaderSelect } from "./HeaderSelect";
import type { JSX } from "react";
import { LoadoutButton } from "./modals/loadout/LoadoutButton";

interface BuildHeaderControlsProps {
  readonly build: BuildView;
  readonly edits: BuildEdits;
}

function withCurrentOption(options: readonly string[], current: string | null): readonly string[] {
  if (current !== null && current !== "" && !options.includes(current)) {
    return [current, ...options];
  }
  return options;
}

function normalizedBanditValue(bandit: string | null): string {
  if (bandit === "Alira" || bandit === "Kraityn" || bandit === "Oak") {
    return bandit;
  }
  return "None";
}

function skillOptionLabel(group: BuildView["skills"][number], index: number): string {
  const title = group.label ?? group.gems[0]?.name_spec ?? `Group ${index + 1}`;
  if (group.slot !== null && group.slot !== "") {
    return `${title} (${group.slot})`;
  }
  return title;
}

function toOptions(values: readonly string[]): readonly { value: string; label: string }[] {
  return values.map((entry) => ({ label: entry, value: entry }));
}

function mainSkillOptions(
  skills: BuildView["skills"],
): readonly { value: string; label: string }[] {
  if (skills.length === 0) {
    return [{ label: "None", value: "" }];
  }
  return skills.map((group, index) => ({
    label: skillOptionLabel(group, index),
    value: String(index + 1),
  }));
}

function nullableValue(raw: string): string | null {
  if (raw === "") {
    return null;
  }
  return raw;
}

function nullableBandit(raw: string): string | null {
  if (raw === "None") {
    return null;
  }
  return raw;
}

function mainSkillValue(skills: BuildView["skills"], mainSocketGroup: number): string {
  if (skills.length === 0) {
    return "";
  }
  return String(mainSocketGroup);
}

/** Inline Level, Class, Ascendancy, PoE 1 Bandit, and Main Skill selectors. */
function BuildHeaderControls({ build, edits }: BuildHeaderControlsProps): JSX.Element {
  const baseClasses = classesForGame(build.game).map((entry) => entry.name);
  const currentClass = build.class_name ?? baseClasses[0] ?? "";
  const classOptions = toOptions(withCurrentOption(baseClasses, build.class_name));
  const ascendancyOptions = [
    { label: "None", value: "" },
    ...toOptions(
      withCurrentOption(ascendanciesForClass(build.game, currentClass), build.ascend_class_name),
    ),
  ];
  const normalizedBandit = nullableBandit(normalizedBanditValue(build.bandit));

  return (
    <div className="header-editors" role="group" aria-label="Build header controls">
      <ClassPortrait ascendClassName={build.ascend_class_name} className={currentClass} />
      <div className="header-field">
        <span className="muted">Lv</span>
        <ConfigNumberInput
          key={`${build.game}:${build.level}`}
          name="Character level"
          className="header-level"
          min={1}
          max={100}
          integer
          value={String(build.level)}
          onCommit={async (nextLevel) =>
            edits.handleSetBuildHeader({
              ascendancyName: build.ascend_class_name,
              bandit: normalizedBandit,
              className: currentClass,
              level: nextLevel,
            })
          }
        />
      </div>
      <HeaderSelect
        label="Class"
        ariaLabel="Character class"
        value={currentClass}
        options={classOptions}
        onChange={(nextClass) => {
          void edits.handleSetBuildHeader({
            ascendancyName: null,
            bandit: normalizedBandit,
            className: nextClass,
            level: build.level,
          });
        }}
      />
      <HeaderSelect
        label="Ascendancy"
        ariaLabel="Ascendancy"
        value={build.ascend_class_name ?? ""}
        options={ascendancyOptions}
        onChange={(nextAsc) => {
          void edits.handleSetBuildHeader({
            ascendancyName: nullableValue(nextAsc),
            bandit: normalizedBandit,
            className: currentClass,
            level: build.level,
          });
        }}
      />
      {build.game === "poe1" && (
        <HeaderSelect
          label="Bandit"
          ariaLabel="Bandit"
          value={normalizedBanditValue(build.bandit)}
          options={toOptions(POE1_BANDITS)}
          onChange={(nextBandit) => {
            void edits.handleSetBuildHeader({
              ascendancyName: build.ascend_class_name,
              bandit: nullableBandit(nextBandit),
              className: currentClass,
              level: build.level,
            });
          }}
        />
      )}
      <HeaderSelect
        label="Main Skill"
        ariaLabel="Main skill"
        disabled={build.skills.length === 0}
        value={mainSkillValue(build.skills, build.main_socket_group)}
        options={mainSkillOptions(build.skills)}
        onChange={(nextGroup) => {
          void edits.handleSetMainSocketGroup(Number(nextGroup));
        }}
      />
      <LoadoutButton build={build} onApply={edits.handleSwitchLoadout} />
    </div>
  );
}

export { BuildHeaderControls };
