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

const TREE_SPEC_INDEX = { first: 0, second: 1 } as const;

function treeSets(): HTMLElement {
  return screen.getByRole("combobox", { name: "Tree Spec" });
}

function treeOptions(): HTMLElement {
  return screen.getByRole("listbox", { name: "Tree Spec" });
}

function selectTreeSpec(position: keyof typeof TREE_SPEC_INDEX): void {
  fireEvent.click(treeSets());
  const option = within(treeOptions()).getAllByRole("option")[TREE_SPEC_INDEX[position]];
  if (option !== undefined) {
    fireEvent.click(option);
  }
}

function manageTrees(): void {
  fireEvent.click(treeSets());
  fireEvent.click(within(treeOptions()).getByRole("option", { name: "Manage trees... (ctrl-m)" }));
}

export { dragSet, manageTrees, selectTreeSpec, treeOptions, treeSets };
