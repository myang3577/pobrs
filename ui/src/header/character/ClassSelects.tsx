// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */

// One option and no options read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Null values mirror Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { AscendancyView, BuildView } from "../../backend/types";
import { ascendanciesForClass, classesForGame } from "../game-metadata";
import type { BuildEdits } from "../../state/edits/use-build-edits";
import { ClassChangeModal } from "./ClassChangeModal";
import { HeaderSelect } from "../HeaderSelect";
import type { JSX } from "react";
import { useClassChange } from "./use-class-change";

const NO_BLOODLINE = { label: "None", value: "0" };

interface ClassSelectsProps {
  readonly build: BuildView;
  readonly className: string;
  readonly edits: BuildEdits;
  /** Ascendancies and bloodlines of the active tree. */
  readonly ascendancies: readonly AscendancyView[];
}

interface Option {
  readonly label: string;
  readonly value: string;
}

/** The options, with the choice of the build even when the game data does not list it. */
function toOptions(names: readonly string[], current: string | null): readonly Option[] {
  const options = names.map((name) => ({ label: name, value: name }));
  if (current === null || current === "" || names.includes(current)) {
    return options;
  }
  return [{ label: current, value: current }, ...options];
}

function nullableValue(raw: string): string | null {
  if (raw === "") {
    return null;
  }
  return raw;
}

/** The bloodlines of the tree, sorted alphabetically. A legacy one shows only while selected. */
function bloodlineOptions(
  ascendancies: readonly AscendancyView[],
  selected: number,
): readonly Option[] {
  const options = ascendancies
    .flatMap((entry) => {
      if (entry.kind !== "bloodline" || (entry.legacy && entry.id !== selected)) {
        return [];
      }
      return [{ label: entry.name, value: String(entry.id) }];
    })
    .toSorted((left: Option, right: Option) => left.label.localeCompare(right.label));
  return [NO_BLOODLINE, ...options];
}

/** Class, Ascendancy, and `PoE` 1 secondary ascendancy (bloodline) selectors. */
function ClassSelects({ build, className, edits, ascendancies }: ClassSelectsProps): JSX.Element {
  const flow = useClassChange(build, edits.handleChangeClass);
  const classes = classesForGame(build.game)
    .map((entry) => entry.name)
    .toSorted();
  const ascendancyNames = ascendanciesForClass(build.game, className);
  const bloodlines = bloodlineOptions(ascendancies, build.secondary_ascendancy);
  return (
    <>
      <HeaderSelect
        label="Class"
        className="header-class"
        hideLabel
        ariaLabel="Character class"
        value={className}
        options={toOptions(classes, build.class_name)}
        onChange={(next) => {
          flow.request({ ascendancyName: null, className: next, nodeId: null });
        }}
      />
      <HeaderSelect
        label="Ascendancy"
        className="header-ascendancy"
        hideLabel
        ariaLabel="Ascendancy"
        value={build.ascend_class_name ?? ""}
        options={[
          { label: "None", value: "" },
          ...toOptions(ascendancyNames, build.ascend_class_name),
        ]}
        onChange={(next) => {
          flow.request({ ascendancyName: nullableValue(next), className, nodeId: null });
        }}
      />
      {build.game === "poe1" && (
        <HeaderSelect
          label="Bloodline"
          className="header-bloodline"
          hideLabel
          ariaLabel="Bloodline"
          disabled={bloodlines.length <= 1}
          value={String(build.secondary_ascendancy)}
          options={bloodlines}
          onChange={(next) => {
            void edits.handleSetSecondaryAscendancy(Number(next), null);
          }}
        />
      )}
      <ClassChangeModal flow={flow} />
    </>
  );
}

export { ClassSelects };
