// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Zero and -1 are standard roving tabIndex and index offsets.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, KeyboardEvent } from "react";
import { SECTIONS, sectionCount } from "./diff-text";
import { useId, useRef, useState } from "react";
import type { BuildDiff } from "../../../backend/types";
import { DiffSection } from "./DiffSection";
import type { SectionName } from "./diff-text";

interface DiffTabsProps {
  readonly diff: BuildDiff;
  readonly name: string;
}

function levelText(diff: BuildDiff): string {
  if (diff.level_base === diff.level_target) {
    return `Level ${diff.level_base}`;
  }
  return `Level ${diff.level_base} → ${diff.level_target}`;
}

function weaponSetLabel(useSecond: boolean): string {
  return useSecond ? "Weapon Set II" : "Weapon Set I";
}

function weaponSwapText(diff: BuildDiff): string {
  if (diff.use_second_weapon_set_base === diff.use_second_weapon_set_target) {
    return "";
  }
  return `Weapon swap: ${weaponSetLabel(diff.use_second_weapon_set_base)} → ${weaponSetLabel(diff.use_second_weapon_set_target)}.`;
}

function nextSectionIndex(current: number, key: string): number | undefined {
  const count = SECTIONS.length;
  switch (key) {
    case "ArrowRight": {
      return (current + 1) % count;
    }
    case "ArrowLeft": {
      return (current - 1 + count) % count;
    }
    case "Home": {
      return 0;
    }
    case "End": {
      return count - 1;
    }
    default: {
      return undefined;
    }
  }
}

/** Stats, Tree, Items, Skills, and Config tabs, each with its count of differences. */
function DiffTabs({ diff, name }: DiffTabsProps): JSX.Element {
  const [section, setSection] = useState<SectionName>("Stats");
  const baseId = useId();
  const tabRefs = useRef<Partial<Record<SectionName, HTMLButtonElement | undefined>>>({});
  const swapText = weaponSwapText(diff);

  function tabId(candidate: SectionName): string {
    return `${baseId}-tab-${candidate}`;
  }

  function panelId(candidate: SectionName): string {
    return `${baseId}-panel-${candidate}`;
  }

  function handleTabKeyDown(event: KeyboardEvent<HTMLButtonElement>, index: number): void {
    const nextIndex = nextSectionIndex(index, event.key);
    const nextSection = nextIndex === undefined ? undefined : SECTIONS[nextIndex];
    if (nextSection === undefined) {
      return;
    }
    event.preventDefault();
    setSection(nextSection);
    tabRefs.current[nextSection]?.focus();
  }

  return (
    <>
      <p className="muted">
        Changes from the current build to {name}. {levelText(diff)}.
        {swapText !== "" && ` ${swapText}`}
      </p>
      <div role="tablist" aria-label="Diff sections" className="tabs compare-tabs">
        {SECTIONS.map((candidate, index) => {
          const selected = section === candidate;
          return (
            <button
              key={candidate}
              ref={(element) => {
                tabRefs.current[candidate] = element ?? undefined;
              }}
              id={tabId(candidate)}
              type="button"
              role="tab"
              aria-selected={selected}
              aria-controls={panelId(candidate)}
              tabIndex={selected ? 0 : -1}
              onClick={() => {
                setSection(candidate);
              }}
              onKeyDown={(event) => {
                handleTabKeyDown(event, index);
              }}
            >
              {candidate} ({sectionCount(diff, candidate)})
            </button>
          );
        })}
      </div>
      {SECTIONS.map((candidate) => {
        const selected = section === candidate;
        return (
          <div
            key={candidate}
            id={panelId(candidate)}
            role="tabpanel"
            aria-labelledby={tabId(candidate)}
            hidden={!selected}
            tabIndex={selected ? 0 : undefined}
            className="compare-panel"
          >
            {selected && <DiffSection diff={diff} name={name} section={candidate} />}
          </div>
        );
      })}
    </>
  );
}

export { DiffTabs };
