// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Zero is the count of an empty list.
/* oxlint-disable eslint/no-magic-numbers */

import type { JSX } from "react";
import type { NamedLoadout } from "../../../backend/types";

interface NamedLoadoutsProps {
  readonly loadouts: readonly NamedLoadout[];
  readonly busy: boolean;
  /** Why the loadout cannot apply now. `undefined` when it can. */
  readonly blockedReason: (loadout: NamedLoadout) => string | undefined;
  readonly onApply: (loadout: NamedLoadout) => void;
}

/** The loadouts that the titles of the sets define, as in upstream. */
function NamedLoadouts({
  loadouts,
  busy,
  blockedReason,
  onApply,
}: NamedLoadoutsProps): JSX.Element {
  return (
    <section className="loadout-presets" aria-label="Loadouts of the build">
      <h3>Loadouts</h3>
      <p className="muted">
        Sets with the same title are a loadout. Sets with the same tag in braces, such as
        &ldquo;Maps &#123;1&#125;&rdquo; and &ldquo;Boss gear &#123;1,2&#125;&rdquo;, are also a
        loadout. A kind that has only one set belongs to each loadout.
      </p>
      {loadouts.length === 0 && <p className="muted">No loadouts.</p>}
      <ul>
        {loadouts.map((loadout) => {
          const reason = blockedReason(loadout);
          return (
            <li key={loadout.name}>
              <span>{loadout.name}</span>
              <button
                type="button"
                aria-label={`Switch to loadout ${loadout.name}`}
                title={reason}
                disabled={busy || reason !== undefined}
                onClick={() => {
                  onApply(loadout);
                }}
              >
                Switch
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

export { NamedLoadouts };
