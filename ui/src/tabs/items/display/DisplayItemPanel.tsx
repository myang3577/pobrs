// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BuildView, DisplayItemView } from "../../../backend/types";
import type { CraftChoice } from "./dialogs/craft-item";
import { CraftItemDialog } from "./dialogs/CraftItemDialog";
import { DEFAULT_CRAFT_CHOICE } from "./dialogs/craft-item";
import { DisplayItem } from "./DisplayItem";
import { ItemTextDialog } from "./dialogs/ItemTextDialog";
import type { ItemsTabProps } from "../layout/items-tab-props";
import type { JSX } from "react";
import { useGameList } from "../../use-game-list";
import type { useItemsTabState } from "../../use-items-tab";
import { useState } from "react";

/** The tip of upstream `ItemsTab` that shows while no item is open. */
const DISPLAY_ITEM_TIP = [
  "Double-click an item from one of the lists, or copy and paste an item from in game (hover " +
    "over the item and Ctrl+C) to view or edit the item and add it to your build. You can also " +
    "clone an item within Path of Building by copying and pasting it with Ctrl+C and Ctrl+V.",
  "You can Control + Click an item to equip it, or drag it onto the slot. This will also add it " +
    "to your build if it's from the unique/template list. If there's 2 slots an item can go in, " +
    "holding Shift will put it in the second.",
];

type Dialog = "craft" | "create" | "edit";

interface DisplayItemPanelProps {
  readonly tab: ItemsTabProps;
  readonly view: ReturnType<typeof useItemsTabState>;
}

/** The display item of the build, if one is open. */
function openItem(build: BuildView | undefined): DisplayItemView | undefined {
  if (build === undefined || build.display_item === null) {
    return undefined;
  }
  return build.display_item;
}

/**
 * The display item of upstream `ItemsTab`. With no open item it has "Craft item..." and "Create
 * custom..." and a tip; else the open item, which the build gets only by Add to build or Save.
 */
function DisplayItemPanel({ tab, view }: DisplayItemPanelProps): JSX.Element {
  const { build, edits, listBaseItems, loaded } = tab;
  const { openers } = view;
  const [dialog, setDialog] = useState<Dialog>();
  const [craftChoice, setCraftChoice] = useState<CraftChoice>(DEFAULT_CRAFT_CHOICE);
  const bases = useGameList(listBaseItems, view.activeGame, {
    enabled: dialog === "craft",
    loaded,
  });
  const item = openItem(build);
  function close(): void {
    setDialog(undefined);
  }
  async function create(rawText: string, editText: boolean): Promise<void> {
    const shown = await openers.openItemText(rawText, false);
    setDialog(undefined);
    if (shown && editText) {
      setDialog("edit");
    }
  }
  return (
    <section className="display-item" aria-label="Display item">
      {item === undefined && (
        <>
          <div className="form-row">
            <button
              type="button"
              disabled={build === undefined}
              onClick={() => {
                setDialog("craft");
              }}
            >
              Craft item...
            </button>
            <button
              type="button"
              disabled={build === undefined}
              onClick={() => {
                setDialog("create");
              }}
            >
              Create custom...
            </button>
          </div>
          <div className="display-item-tip muted">
            {DISPLAY_ITEM_TIP.map((paragraph) => (
              <p key={paragraph}>{paragraph}</p>
            ))}
          </div>
        </>
      )}
      {openers.clipboardStatus !== undefined && (
        <p className="muted item-clipboard-status" role="status" aria-label="Item clipboard status">
          {openers.clipboardStatus}
        </p>
      )}
      {item !== undefined && (
        <DisplayItem
          tab={tab}
          view={view}
          item={item}
          onEdit={() => {
            setDialog("edit");
          }}
        />
      )}
      {dialog === "craft" && (
        <CraftItemDialog
          game={view.activeGame}
          bases={bases}
          choice={craftChoice}
          onChoiceChange={setCraftChoice}
          onClose={close}
          onCreate={(rawText, editText) => {
            void create(rawText, editText);
          }}
        />
      )}
      {dialog === "create" && (
        <ItemTextDialog
          raw={undefined}
          onClose={close}
          onSubmit={async (rawText) => openers.openItemText(rawText, true)}
        />
      )}
      {dialog === "edit" && item !== undefined && (
        <ItemTextDialog raw={item.raw} onClose={close} onSubmit={edits.handleSetDisplayItemText} />
      )}
    </section>
  );
}

export { DisplayItemPanel };
