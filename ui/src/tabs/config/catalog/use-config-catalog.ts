// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView } from "../../../backend/types";
import type { CatalogSection } from "./visible-sections";
import type { ConfigSection } from "../../../backend/types/config";
import type { RefObject } from "react";
import { useSectionLayout } from "./section-layout";
import { useState } from "react";
import { visibleSections } from "./visible-sections";

/** The search, the Show All toggle, and the collapsed sections of the Configuration tab. */
interface ConfigCatalogView {
  readonly query: string;
  readonly handleSearch: (query: string) => void;
  readonly showAll: boolean;
  readonly handleToggleShowAll: () => void;
  readonly visible: readonly CatalogSection[];
  /** Whether a section shows its rows. A search opens every section, as upstream does. */
  readonly isOpen: (name: string) => boolean;
  /** Collapses or expands a section. A search keeps the sections open. */
  readonly toggleSection: (name: string) => void;
}

function toggled(names: ReadonlySet<string>, name: string): ReadonlySet<string> {
  const next = new Set(names);
  if (!next.delete(name)) {
    next.add(name);
  }
  return next;
}

/** The state of the catalog. It places the sections of `grid` in columns after each render. */
function useConfigCatalog(
  sections: readonly ConfigSection[],
  build: BuildView,
  grid: RefObject<HTMLDivElement | null>,
): ConfigCatalogView {
  const [query, setQuery] = useState("");
  const [showAll, setShowAll] = useState(false);
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(() => new Set());
  useSectionLayout(grid);
  const searching = query.trim() !== "";
  return {
    handleSearch: setQuery,
    handleToggleShowAll: () => {
      setShowAll(!showAll);
    },
    isOpen: (name) => searching || !collapsed.has(name),
    query,
    showAll,
    toggleSection: (name) => {
      if (!searching) {
        setCollapsed((names) => toggled(names, name));
      }
    },
    visible: visibleSections(sections, build, { query, showAll }),
  };
}

export { useConfigCatalog };
export { CUSTOM_MODIFIERS_SECTION } from "./visible-sections";
