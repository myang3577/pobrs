import type { BuildView, ViewStateChange } from "../backend/types";
import type { JSX, ReactNode } from "react";
import { BuildDiffVisibility } from "../shared/diff-visibility/BuildDiffVisibility";
import type { ItemCardSource } from "../tabs/items/card/computed/item-cards";
import { ItemCardsProvider } from "../tabs/items/card/computed/ItemCardsProvider";
import type { Tab } from "./props";
import { ToastProvider } from "../shared/toasts/ToastProvider";
import type { Workbench } from "../state/use-workbench";

interface WorkspaceProvidersProps {
  readonly build: BuildView | undefined;
  /** The tab of the panel. */
  readonly tab: Tab;
  readonly queries: Pick<
    Workbench,
    | "buildRevision"
    | "compareItem"
    | "corruptItemPreview"
    | "corruptModPreviews"
    | "crucibleNodes"
    | "crucibleModPreviews"
    | "cruciblePreview"
    | "edits"
    | "enchantItemPreviews"
    | "implicitModPreviews"
    | "itemAffixPreviews"
    | "itemCard"
    | "itemCorruptOptions"
    | "itemEnchantments"
    | "itemImplicitOptions"
    | "rankItems"
  >;
  readonly onSetViewState: (change: ViewStateChange) => unknown;
  readonly children: ReactNode;
}

const NO_CARDS: ItemCardSource["cards"] = {};

/**
 * State that the parts of all panels share. Ctrl or Cmd+D hides the stat diffs of previews. The
 * panels show toasts at the bottom left.
 */
function WorkspaceProviders({
  build,
  children,
  onSetViewState,
  queries,
  tab,
}: WorkspaceProvidersProps): JSX.Element {
  return (
    <BuildDiffVisibility
      key={tab}
      build={build}
      tree={tab === "Tree"}
      onSetViewState={onSetViewState}
    >
      <ToastProvider>
        <ItemCardsProvider
          cards={build?.item_cards ?? NO_CARDS}
          compareItem={queries.compareItem}
          corruptItemPreview={queries.corruptItemPreview}
          corruptModPreviews={queries.corruptModPreviews}
          crucibleNodes={queries.crucibleNodes}
          crucibleModPreviews={queries.crucibleModPreviews}
          cruciblePreview={queries.cruciblePreview}
          enchantItemPreviews={queries.enchantItemPreviews}
          implicitModPreviews={queries.implicitModPreviews}
          itemAffixPreviews={queries.itemAffixPreviews}
          itemCard={queries.itemCard}
          itemCorruptOptions={queries.itemCorruptOptions}
          itemEnchantments={queries.itemEnchantments}
          itemImplicitOptions={queries.itemImplicitOptions}
          rankItems={queries.rankItems}
          revision={queries.buildRevision}
          onToggleLine={queries.edits.handleToggleItemModLine}
        >
          {children}
        </ItemCardsProvider>
      </ToastProvider>
    </BuildDiffVisibility>
  );
}

export { WorkspaceProviders };
