import type { JSX, ReactNode } from "react";
import type { BuildView } from "./backend/types";
import { DiffVisibilityProvider } from "./shared/DiffVisibilityContext";
import type { ItemCardSource } from "./tabs/items/card/computed/item-cards";
import { ItemCardsProvider } from "./tabs/items/card/computed/ItemCardsProvider";

interface WorkspaceProvidersProps {
  readonly build: BuildView | undefined;
  readonly itemCard: ItemCardSource["itemCard"];
  readonly children: ReactNode;
}

const NO_CARDS: ItemCardSource["cards"] = {};

/** State that the parts of all panels share. Ctrl or Cmd+D hides the stat diffs of previews. */
function WorkspaceProviders({ build, children, itemCard }: WorkspaceProvidersProps): JSX.Element {
  return (
    <DiffVisibilityProvider>
      <ItemCardsProvider cards={build?.item_cards ?? NO_CARDS} itemCard={itemCard}>
        {children}
      </ItemCardsProvider>
    </DiffVisibilityProvider>
  );
}

export { WorkspaceProviders };
