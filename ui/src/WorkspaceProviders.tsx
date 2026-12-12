import type { JSX, ReactNode } from "react";
import type { BuildView } from "./backend/types";
import { DiffVisibilityProvider } from "./shared/DiffVisibilityContext";
import type { ItemCardSource } from "./tabs/items/card/computed/item-cards";
import { ItemCardsProvider } from "./tabs/items/card/computed/ItemCardsProvider";
import type { Workbench } from "./state/use-workbench";

interface WorkspaceProvidersProps {
  readonly build: BuildView | undefined;
  readonly queries: Pick<
    Workbench,
    "buildRevision" | "compareItem" | "edits" | "itemAffixPreviews" | "itemCard" | "rankItems"
  >;
  readonly children: ReactNode;
}

const NO_CARDS: ItemCardSource["cards"] = {};

/** State that the parts of all panels share. Ctrl or Cmd+D hides the stat diffs of previews. */
function WorkspaceProviders({ build, children, queries }: WorkspaceProvidersProps): JSX.Element {
  return (
    <DiffVisibilityProvider>
      <ItemCardsProvider
        cards={build?.item_cards ?? NO_CARDS}
        compareItem={queries.compareItem}
        itemAffixPreviews={queries.itemAffixPreviews}
        itemCard={queries.itemCard}
        rankItems={queries.rankItems}
        revision={queries.buildRevision}
        onToggleLine={queries.edits.handleToggleItemModLine}
      >
        {children}
      </ItemCardsProvider>
    </DiffVisibilityProvider>
  );
}

export { WorkspaceProviders };
