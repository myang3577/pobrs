import type { Game, ItemCraftPatch, ItemCraftState } from "../../../../../backend/types";

/** Props of the socket controls of the display item. */
interface SocketSectionProps {
  readonly game: Game;
  readonly craftState: ItemCraftState;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

export type { SocketSectionProps };
