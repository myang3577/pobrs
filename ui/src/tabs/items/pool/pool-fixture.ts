import type { ComponentProps, JSX } from "react";
import { ItemPool } from "./ItemPool";
import { NO_SETS } from "./list/set-names";
import { createElement } from "react";
import { vi } from "vitest";

type PoolProps = ComponentProps<typeof ItemPool>;
type CheckedProps = "allItems" | "canEdit" | "jewelSockets" | "onEquipPoolItem";

async function noEdit(): Promise<boolean> {
  await Promise.resolve();
  return true;
}

/** A `PoE` 1 item pool. The props that a test does not check have neutral values. */
function poolElement(
  props: Readonly<Partial<PoolProps> & Pick<PoolProps, CheckedProps>>,
): JSX.Element {
  return createElement(ItemPool, {
    game: "poe1",
    onAddItem: vi.fn<PoolProps["onAddItem"]>(noEdit),
    onDeleteItem: vi.fn<PoolProps["onDeleteItem"]>(noEdit),
    onDeleteItems: vi.fn<PoolProps["onDeleteItems"]>(noEdit),
    onUpdateItemById: vi.fn<PoolProps["onUpdateItemById"]>(noEdit),
    sets: NO_SETS,
    ...props,
  });
}

export { poolElement };
