import type { BuildView } from "../../../backend/types";
import { CompareConfigSection } from "./CompareConfigSection";
import type { GridMetrics } from "../../config/catalog/section-layout";
import type { JSX } from "react";
import type { CompareConfigSection as Section } from "./config-rows";
import type { SideEdits } from "./CompareConfigSection";
import { useRef } from "react";
import { useSectionLayout } from "../../config/catalog/section-layout";

interface CompareConfigGridProps {
  readonly sections: readonly Section[];
  /** The active build, whose values fill the tooltips of the options. */
  readonly build: BuildView;
  readonly primary: SideEdits;
  readonly compared: SideEdits;
}

/** The section boxes of upstream's config comparison (`LAYOUT.configSectionWidth`). */
const COMPARE_GRID: GridMetrics = { sectionGap: 24, sectionWidth: 560 };

/**
 * The sections in columns, as upstream `LayoutConfigView` packs them: each in its preferred column
 * while it fits, or else in the shortest column.
 */
function CompareConfigGrid({
  sections,
  build,
  primary,
  compared,
}: CompareConfigGridProps): JSX.Element {
  const grid = useRef<HTMLDivElement>(null);
  useSectionLayout(grid, COMPARE_GRID);
  return (
    <div ref={grid} className="config-sections compare-config-sections">
      {sections.map((section) => (
        <CompareConfigSection
          key={section.name}
          section={section}
          build={build}
          primary={primary}
          compared={compared}
        />
      ))}
    </div>
  );
}

export { CompareConfigGrid };
