// Props and callback signatures are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CellSelection, SectionCollapse } from "./CalcSectionCard";
import { CalcSectionCard } from "./CalcSectionCard";
import type { CalcSectionView } from "../../../backend/types";
import type { JSX } from "react";

interface CalcSectionsProps {
  readonly sections: readonly CalcSectionView[];
  readonly selection: CellSelection;
  readonly onCollapse?: SectionCollapse | undefined;
}

const ONE_COLUMN = 1;

/** Wide sections stand alone, and the narrow sections between two of them share columns. */
function layoutBlocks(sections: readonly CalcSectionView[]): readonly CalcSectionView[][] {
  const blocks: CalcSectionView[][] = [];
  for (const section of sections) {
    const last = blocks.at(-ONE_COLUMN);
    const wide = section.width > ONE_COLUMN;
    const lastIsWide = last?.some((entry) => entry.width > ONE_COLUMN) !== false;
    if (last === undefined || wide || lastIsWide) {
      blocks.push([section]);
    } else {
      last.push(section);
    }
  }
  return blocks;
}

/** The sections of the Calcs tab, in the order of upstream. */
function CalcSections({ sections, selection, onCollapse }: CalcSectionsProps): JSX.Element {
  return (
    <div className="calc-sections">
      {layoutBlocks(sections).map((block) => (
        <div key={block.map((section) => section.id).join(",")} className="calc-columns">
          {block.map((section) => (
            <CalcSectionCard
              key={section.id}
              section={section}
              selection={selection}
              onCollapse={onCollapse}
            />
          ))}
        </div>
      ))}
    </div>
  );
}

export { CalcSections };
