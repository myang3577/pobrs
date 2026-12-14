import { fireEvent, screen, within } from "@testing-library/react";

function dragSet(source: HTMLElement, target: HTMLElement): void {
  const transfer = new Map<string, string>();
  fireEvent.dragStart(source, {
    dataTransfer: {
      setData: (key: string, value: string) => {
        transfer.set(key, value);
      },
    },
  });
  fireEvent.drop(target, {
    dataTransfer: { getData: (key: string) => transfer.get(key), types: [...transfer.keys()] },
  });
}

const SET_INDEX = { first: 0, second: 1 } as const;
const TREE_SPEC = "Tree Spec";

/** The button of a set drop-down, such as "Tree Spec" or "Item set:". */
function treeSets(label: string = TREE_SPEC): HTMLElement {
  return screen.getByRole("combobox", { name: label });
}

/** The open list of a set drop-down. */
function treeOptions(label: string = TREE_SPEC): HTMLElement {
  return screen.getByRole("listbox", { name: label });
}

function selectTreeSpec(position: keyof typeof SET_INDEX, label: string = TREE_SPEC): void {
  fireEvent.click(treeSets(label));
  const option = within(treeOptions(label)).getAllByRole("option")[SET_INDEX[position]];
  if (option !== undefined) {
    fireEvent.click(option);
  }
}

function manageTrees(): void {
  fireEvent.click(treeSets());
  fireEvent.click(within(treeOptions()).getByRole("option", { name: "Manage trees... (Ctrl+M)" }));
}

export { dragSet, manageTrees, selectTreeSpec, treeOptions, treeSets };
