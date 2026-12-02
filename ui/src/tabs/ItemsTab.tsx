// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

import type { BuildView } from "../backend/types";
import { ItemList } from "./ItemList";
import type { JSX } from "react";
import { useState } from "react";

/** Equipped items of the active item set with a raw text preview. */
function ItemsTab({ build }: { readonly build: BuildView | undefined }): JSX.Element {
  const items = build?.items ?? [];
  const [slot, setSlot] = useState("");
  const selected = items.find((item) => item.slot === slot) ?? items[0];
  return (
    <section aria-label="Items" className="tab-panel items-panel">
      {items.length === 0 && <p className="muted">No items equipped.</p>}
      <ItemList items={items} selected={selected} onSelect={setSlot} />
      {selected !== undefined && <pre aria-label="Item text">{selected.raw}</pre>}
    </section>
  );
}

export { ItemsTab };
