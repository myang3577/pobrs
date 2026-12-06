import type { ItemAffixPool } from "../../../../../backend/types";
import type { JSX } from "react";

interface AffixPoolSummaryProps {
  readonly loading: boolean;
  readonly pool: ItemAffixPool | undefined;
}

function loadingTextOf(pool: ItemAffixPool | undefined): string {
  if (pool === undefined) {
    return "Loading affixes...";
  }
  return "Updating...";
}

/** Live prefix/suffix occupancy counts, item level, and loading indicator for `AffixPicker`. */
function AffixPoolSummary({ loading, pool }: AffixPoolSummaryProps): JSX.Element {
  return (
    <div className="craft-row affix-pool-summary" aria-label="Affix slot counts">
      {pool !== undefined && (
        <>
          <span className="affix-slot-counter">
            Prefixes {pool.prefix_count} / {pool.max_prefixes}
          </span>
          <span className="affix-slot-counter">
            Suffixes {pool.suffix_count} / {pool.max_suffixes}
          </span>
          {pool.item_level !== null && <span className="muted">iLvl {pool.item_level}</span>}
          {pool.truncated && (
            <span className="muted">
              Showing {pool.groups.length} of {pool.total_groups}
            </span>
          )}
        </>
      )}
      {loading && (
        <span className="muted" role="status">
          {loadingTextOf(pool)}
        </span>
      )}
    </div>
  );
}

export { AffixPoolSummary };
