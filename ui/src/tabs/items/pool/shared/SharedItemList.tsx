// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Zero is the count of an empty list.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { ConfirmButton } from "../../../../shared/confirm-button/ConfirmButton";
import type { JSX } from "react";
import type { SharedItems } from "./use-shared-items";

interface SharedItemListProps {
  readonly shared: SharedItems;
  /** Adds a copy of a shared item to the build. */
  readonly onAdd: (id: number) => void;
}

/** The items that all builds of the game share. */
function SharedItemList({ shared, onAdd }: SharedItemListProps): JSX.Element {
  return (
    <section aria-label="Shared items" className="item-pool">
      <h2>Shared Items</h2>
      {shared.error !== "" && (
        <p role="alert" className="banner error">
          {shared.error}
        </p>
      )}
      {shared.items.length === 0 && (
        <p className="muted">
          All your builds of this game share these items. Use Share on an item of the pool.
        </p>
      )}
      <ul className="item-pool-list" aria-label="Shared item list">
        {shared.items.map(({ id, raw, title }) => (
          <li key={id} className="item-pool-row">
            <span title={raw}>{title}</span>
            <div className="form-row">
              <button
                type="button"
                aria-label={`Add ${title} to the build`}
                onClick={() => {
                  onAdd(id);
                }}
              >
                Add to build
              </button>
              <ConfirmButton
                label="Remove"
                ariaLabel={`Remove ${title} from the shared items`}
                confirmLabel="Confirm remove"
                onConfirm={() => {
                  shared.handleRemove(id);
                }}
              />
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}

export { SharedItemList };
