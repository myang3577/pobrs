import type { Locator, Page } from "@playwright/test";
import { expect as expectUi } from "@playwright/test";

type SetPage = Readonly<Pick<Page, "getByRole" | "getByText">>;
type SetLocator = Readonly<Pick<Locator, "getByRole" | "last">>;
type SetLabel = "Tree Spec" | "Skill Set" | "Item Set" | "Config Set";

/** The label in front of the set selector of each tab. */
const SELECTOR_LABELS: Readonly<Record<Exclude<SetLabel, "Tree Spec">, string>> = {
  "Config Set": "Config set:",
  "Item Set": "Item set:",
  "Skill Set": "Skill set:",
};

const TREE_SPEC_INDEX = { first: 0, second: 1 } as const;
const TWO_SETS = 2;
const THREE_SETS = 3;

function treeSpecSelect(page: SetPage, label = "Tree Spec"): Locator {
  return page.getByRole("combobox", { name: label });
}

/** Picks a set from a set drop-down: the tree spec, or the "Item set:" drop-down. */
async function selectTreeSpec(
  page: SetPage,
  position: keyof typeof TREE_SPEC_INDEX,
  label = "Tree Spec",
): Promise<void> {
  await treeSpecSelect(page, label).click();
  await page
    .getByRole("listbox", { name: label })
    .getByRole("option")
    .nth(TREE_SPEC_INDEX[position])
    .click();
}

async function openSetManager(page: SetPage, label: SetLabel): Promise<Locator> {
  if (label === "Tree Spec") {
    await treeSpecSelect(page).click();
    await page.getByRole("option", { name: "Manage trees... (ctrl-m)" }).click();
    return page.getByRole("dialog", { name: "Manage Passive Trees" });
  }
  // The Items tab also has the "Manage..." button of its passive tree selector.
  const bar = page.getByText(SELECTOR_LABELS[label], { exact: true }).locator("..");
  await bar.getByRole("button", { exact: true, name: "Manage..." }).click();
  return page.getByRole("dialog", { name: `Manage ${label}s` });
}

function managerRows(manager: SetLocator, label: SetLabel): Locator {
  if (label === "Tree Spec") {
    return manager.getByRole("listbox", { name: "Passive Trees" }).getByRole("option");
  }
  return manager.getByRole("listbox", { exact: true, name: `${label}s` }).getByRole("option");
}

async function saveSetName(page: SetPage, title: string): Promise<void> {
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("textbox").fill(title);
  await dialog.getByRole("button", { exact: true, name: "Save" }).click();
  await expectUi(dialog.getByRole("button", { name: "Done" })).toBeVisible();
}

async function renameActiveSet(page: SetPage, label: SetLabel, title: string): Promise<void> {
  const manager = await openSetManager(page, label);
  await managerRows(manager, label)
    .filter({ hasText: /\(Current\)$/u })
    .click();
  await manager.getByRole("button", { name: "Rename" }).click();
  await saveSetName(page, title);
  await manager.getByRole("button", { name: "Done" }).click();
}

interface SetCrudOptions {
  readonly renameTo: string;
  readonly expectSet2: () => Promise<void>;
}

interface SetManagerTest {
  readonly page: SetPage;
  readonly manager: SetLocator;
  readonly rows: () => Locator;
}

async function createAndRenameSet(
  { page, manager, rows }: SetManagerTest,
  title: string,
): Promise<void> {
  await manager.getByRole("button", { name: "New" }).click();
  await saveSetName(page, "Test set");
  const last = rows().last();
  await last.dblclick();
  await expectUi(last).toContainText("(Current)");
  await last.press("F2");
  await saveSetName(page, title);
  await expectUi(last).toContainText(title);
}

async function copySet({ page, manager, rows }: SetManagerTest): Promise<void> {
  await rows().last().click();
  await manager.getByRole("button", { exact: true, name: "Copy" }).click();
  await saveSetName(page, "Test copy");
  await expectUi(rows()).toHaveCount(THREE_SETS);
  await rows().last().dblclick();
  await expectUi(rows().last()).toContainText("(Current)");
  await manager.getByRole("button", { name: "Done" }).click();
}

async function deleteLastSet({ page, manager, rows }: SetManagerTest): Promise<void> {
  await rows().last().click();
  await rows().last().press("Delete");
  const confirm = page.getByRole("dialog", { name: /^Delete /u });
  await confirm.getByRole("button", { exact: true, name: "Delete" }).click();
  await expectUi(rows()).toHaveCount(TWO_SETS);
  await expectUi(rows().last()).toContainText("(Current)");
  await manager.getByRole("button", { name: "Done" }).click();
}

async function createRenameDelete(test: SetManagerTest, options: SetCrudOptions): Promise<void> {
  await expectUi(test.rows()).toHaveCount(TWO_SETS);
  await createAndRenameSet(test, options.renameTo);
  await expectUi(test.rows()).toHaveCount(THREE_SETS);
  await deleteLastSet(test);
  await expectUi(test.page.getByText("Unsaved changes")).toBeVisible();
  await options.expectSet2();
}

/** Exercises set CRUD and verifies that a copied set has the content of its source. */
async function exerciseSetCrud(
  page: SetPage,
  label: SetLabel,
  options: SetCrudOptions,
): Promise<void> {
  const manager = await openSetManager(page, label);
  const test = { manager, page, rows: (): Locator => managerRows(manager, label) };
  await createRenameDelete(test, options);

  await openSetManager(page, label);
  await copySet(test);
  await options.expectSet2();

  await openSetManager(page, label);
  await deleteLastSet(test);
  await options.expectSet2();
}

export { exerciseSetCrud, openSetManager, renameActiveSet, selectTreeSpec, treeSpecSelect };
