// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { gameListNotice, noticeRole } from "../use-game-list";
import type { GameList } from "../use-game-list";
import type { JSX } from "react";

interface PickerNoticeProps<TItem> {
  readonly list: GameList<TItem>;
  /** Plural name of the items, for example `base items`. */
  readonly noun: string;
}

/** Load status of a picker list. Shows nothing once the list has items. */
function PickerNotice<TItem>({ list, noun }: PickerNoticeProps<TItem>): JSX.Element | undefined {
  const notice = gameListNotice(list, noun);
  if (notice === undefined) {
    return undefined;
  }
  return (
    <p className="muted" role={noticeRole(list)}>
      {notice}
    </p>
  );
}

export { PickerNotice };
