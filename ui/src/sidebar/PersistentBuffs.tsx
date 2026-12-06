// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { useRef, useState } from "react";
import type { BuildView } from "../backend/types";
import type { JSX } from "react";
import { persistentBuffGroups } from "./persistent-buffs";

/** Runs one toggle at a time. A second click while one runs does nothing. */
function useToggleLock(
  onToggleGroup: (groupIndex: number) => Promise<boolean>,
): readonly [boolean, (groupIndex: number) => Promise<void>] {
  const lockRef = useRef(false);
  const [busy, setBusy] = useState(false);
  async function toggle(groupIndex: number): Promise<void> {
    if (lockRef.current) {
      return;
    }
    lockRef.current = true;
    setBusy(true);
    try {
      await onToggleGroup(groupIndex);
    } finally {
      lockRef.current = false;
      setBusy(false);
    }
  }
  return [busy, toggle];
}

const NO_GROUPS = 0;

interface PersistentBuffsProps {
  readonly build: BuildView;
  readonly onToggleGroup: (groupIndex: number) => Promise<boolean>;
}

/** Collapsible quick toggles of the aura, herald, banner, and Spirit skill groups. */
function PersistentBuffs({ build, onToggleGroup }: PersistentBuffsProps): JSX.Element | undefined {
  const [busy, toggle] = useToggleLock(onToggleGroup);
  const groups = persistentBuffGroups(build);
  if (groups.length === NO_GROUPS) {
    return undefined;
  }
  return (
    <section aria-label="Persistent Buffs" className="stat-group" aria-busy={busy}>
      <details open>
        <summary>
          <h3 className="persistent-buffs-title">Persistent Buffs</h3>
        </summary>
        <ul className="sidebar-flasks">
          {groups.map((group) => (
            <li key={group.index}>
              <label className="check">
                <input
                  type="checkbox"
                  checked={group.enabled}
                  disabled={busy}
                  aria-label={`Toggle ${group.label}`}
                  onChange={() => {
                    void toggle(group.index);
                  }}
                />
                <span>{group.label}</span>
              </label>
            </li>
          ))}
        </ul>
      </details>
    </section>
  );
}

export { PersistentBuffs };
