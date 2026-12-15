import type { BuildView, Game, NamedSetSummary } from "../../types";

interface SharedItemSet extends NamedSetSummary {
  readonly slots: readonly string[];
}

type SharedItemSetEdit =
  | { readonly action: "rename"; readonly id: number; readonly title: string }
  | { readonly action: "delete"; readonly id: number }
  | { readonly action: "move"; readonly id: number; readonly position: number };

interface SharedItemSetCommands {
  readonly listSharedItemSets: (game: Game) => Promise<readonly SharedItemSet[]>;
  readonly shareItemSet: (id: number, position: number) => Promise<readonly SharedItemSet[]>;
  readonly editSharedItemSet: (edit: SharedItemSetEdit) => Promise<readonly SharedItemSet[]>;
  readonly addSharedItemSet: (id: number, position: number) => Promise<BuildView>;
}

export type { SharedItemSet, SharedItemSetCommands, SharedItemSetEdit };
