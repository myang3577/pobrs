import type { JSX } from "react";
import { SocketColorControls } from "./SocketColorControls";
import { SocketCountBoxes } from "./SocketCountBoxes";
import type { SocketSectionProps } from "./socket-section-props";

/** The sockets of the display item: colours and links in `PoE` 1, socket counts in `PoE` 2. */
function SocketSection({ game, craftState, disabled, onPatch }: SocketSectionProps): JSX.Element {
  if (game === "poe2") {
    return (
      <SocketCountBoxes game={game} craftState={craftState} disabled={disabled} onPatch={onPatch} />
    );
  }
  return (
    <SocketColorControls
      game={game}
      craftState={craftState}
      disabled={disabled}
      onPatch={onPatch}
    />
  );
}

export { SocketSection };
