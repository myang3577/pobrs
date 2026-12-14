// Inline handlers are idiomatic React; memoizing each button adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props and callback signatures are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Fixed upstream border geometry reads clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { CalcSectionView, CalcSubSectionView } from "../../../backend/types";
import type { CellInteraction, SectionCollapse } from "./cell-interaction";
import { collapseOverrideKey, useCalcsOverlays } from "./overlays/calcs-overlays-context";
import { useRef, useState } from "react";
import { CalcSubSectionTable } from "./CalcSubSectionTable";
import type { JSX } from "react";
import { TextSpans } from "./breakdown/TextSpans";
import { cardSearchAttr } from "./lua-pattern";
import { sectionWidthPx } from "./calc-layout";

interface CalcSectionCardProps {
  readonly section: CalcSectionView;
  readonly selection: CellInteraction;
  readonly search?: string | undefined;
  readonly isOverlay?: boolean | undefined;
  readonly onCollapse?: SectionCollapse | undefined;
  readonly onPopOut?: ((sectionId: string, rect: DOMRect) => void) | undefined;
}

const BORDER_PAD_PX = 136;

interface CollapseSources {
  readonly shared: Readonly<Record<string, boolean>>;
  readonly local: Readonly<Record<string, boolean>>;
}

function isSubCollapsed(
  sectionId: string,
  sub: CalcSubSectionView,
  overrides: CollapseSources,
): boolean {
  return (
    overrides.shared[collapseOverrideKey(sectionId, sub.id)] ??
    overrides.local[sub.id] ??
    sub.collapsed
  );
}

function visibleSubSections(
  sectionId: string,
  subs: readonly CalcSubSectionView[],
  overrides: CollapseSources,
): readonly CalcSubSectionView[] {
  const [primary] = subs;
  if (primary !== undefined && isSubCollapsed(sectionId, primary, overrides)) {
    return subs.slice(0, 1);
  }
  return subs;
}

function toggleLabel(collapsed: boolean, label: string): string {
  if (collapsed) {
    return `Expand ${label}`;
  }
  return `Collapse ${label}`;
}

function toggleSymbol(collapsed: boolean): string {
  if (collapsed) {
    return "+";
  }
  return "-";
}

/**
 * A section card of the Calcs tab (`CalcSectionControl.lua`).
 * - Header 0 has `-`/`+` on the right and `^` pop-out to its left (unless already an overlay).
 * - Collapsing header 0 collapses the whole card, hiding secondary headers and all rows.
 * - Collapsing a secondary header hides only that secondary subsection's rows.
 */
function CalcSectionCard({
  section,
  selection,
  search = "",
  isOverlay = false,
  onCollapse,
  onPopOut,
}: CalcSectionCardProps): JSX.Element {
  const cardRef = useRef<HTMLDivElement>(null);
  const { collapseOverrides, setSubSectionCollapsed } = useCalcsOverlays();
  const [localOverrides, setLocalOverrides] = useState<Readonly<Record<string, boolean>>>({});
  const overrides: CollapseSources = { local: localOverrides, shared: collapseOverrides };

  function toggleSub(sub: CalcSubSectionView): void {
    const next = !isSubCollapsed(section.id, sub, overrides);
    setSubSectionCollapsed(section.id, sub.id, next);
    setLocalOverrides((prev) => ({ ...prev, [sub.id]: next }));
    onCollapse?.(section.id, sub.id, next);
  }

  const visibleSubs = visibleSubSections(section.id, section.sub_sections, overrides);
  const cardWidthPx = sectionWidthPx(section.width);

  return (
    <div
      ref={cardRef}
      className="calc-card calc-section"
      data-wide={String(section.width > 1)}
      data-section-id={section.id}
      data-tone={section.color?.toLowerCase()}
    >
      {visibleSubs.map((sub, subIndex) => {
        const collapsed = isSubCollapsed(section.id, sub, overrides);
        const colWidth = sub.col_width ?? Math.max(60, cardWidthPx - BORDER_PAD_PX);
        return (
          <section key={sub.id} aria-label={sub.label} className="calc-subsection">
            <div className="calc-section-header">
              <div className="calc-section-heading">
                <h3
                  className="stat-group-title"
                  data-search-match={cardSearchAttr(sub.label, search, isOverlay)}
                >
                  {sub.label}:
                </h3>
                {sub.extra.length > 0 && (
                  <span className="calc-extra">
                    <TextSpans spans={sub.extra} />
                  </span>
                )}
              </div>
              <div className="calc-section-actions">
                {subIndex === 0 && !isOverlay && onPopOut !== undefined && (
                  <button
                    type="button"
                    className="calc-popout-btn"
                    aria-label={`Pop out ${sub.label}`}
                    title={`Pop out ${sub.label}`}
                    onClick={() => {
                      const rect =
                        cardRef.current?.getBoundingClientRect() ??
                        new DOMRect(320, 50, cardWidthPx, 100);
                      onPopOut(section.id, rect);
                    }}
                  >
                    ^
                  </button>
                )}
                <button
                  type="button"
                  className="calc-toggle-btn"
                  aria-label={toggleLabel(collapsed, sub.label)}
                  aria-expanded={!collapsed}
                  onClick={() => {
                    toggleSub(sub);
                  }}
                >
                  {toggleSymbol(collapsed)}
                </button>
              </div>
            </div>
            {!collapsed && sub.rows.length > 0 && (
              <CalcSubSectionTable
                sub={sub}
                colWidth={colWidth}
                selection={selection}
                search={search}
                isOverlay={isOverlay}
              />
            )}
          </section>
        );
      })}
    </div>
  );
}

export { CalcSectionCard };
