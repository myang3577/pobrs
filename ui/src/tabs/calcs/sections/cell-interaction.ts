// Shared interaction contracts for Calcs cells and section collapse.

/** Hover preview and click-to-pin interactions for a Calcs cell with a breakdown. */
interface CellInteraction {
  readonly pinnedCell: string | undefined;
  readonly hoveredCell: string | undefined;
  readonly onHoverCell: (cell?: string, anchor?: HTMLElement) => void;
  readonly onClickCell: (cell: string, anchor: HTMLElement) => void;
}

/** Keeps the collapsed state of a sub-section in the build, so that a save writes it. */
type SectionCollapse = (id: string, subsection: string, collapsed: boolean) => void;

export type { CellInteraction, SectionCollapse };
