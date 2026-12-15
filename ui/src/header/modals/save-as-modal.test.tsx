import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { SaveAsModal } from "./SaveAsModal";
import type { SavedBuildList } from "../../backend/types";
import type { SavedBuilds } from "../../state/saved-builds/use-saved-builds";
import { createDeferred } from "../../testing/test-support";
import { createElement } from "react";

const EMPTY_LIST: SavedBuildList = { builds: [], folders: [] };

const STARTER_LIST: SavedBuildList = {
  builds: [
    {
      ascend_class_name: "Slayer",
      class_name: "Duelist",
      game: "poe1",
      level: 1,
      modified: 1,
      path: "Starter",
    },
  ],
  folders: [],
};

function unexpectedCall(): never {
  throw new Error("unexpected call");
}

interface SaveAsFixture {
  readonly assertBlocked: (nextName?: string) => void;
  readonly dialog: HTMLElement;
  readonly submit: HTMLButtonElement;
}

function renderSaveAs(list: () => Promise<SavedBuildList>): SaveAsFixture {
  const save = vi.fn<(path: string) => Promise<SavedBuildList>>().mockResolvedValue(EMPTY_LIST);
  const onClose = vi.fn<() => void>();
  const savedBuilds: SavedBuilds = {
    compare: unexpectedCall,
    copy: unexpectedCall,
    createFolder: unexpectedCall,
    evaluate: unexpectedCall,
    list,
    load: unexpectedCall,
    loadWithBanner: unexpectedCall,
    remove: unexpectedCall,
    rename: unexpectedCall,
    save,
    saveWithBanner: unexpectedCall,
    version: 0,
  };

  render(createElement(SaveAsModal, { activeBuildName: "Starter", onClose, savedBuilds }));
  const dialog = screen.getByRole("dialog", { name: "Save As" });
  const nameInput = within(dialog).getByLabelText<HTMLInputElement>("Enter new build name:");
  const submit = within(dialog).getByRole<HTMLButtonElement>("button", { name: "Save" });
  return {
    assertBlocked(nextName?: string): void {
      if (nextName !== undefined) {
        fireEvent.change(nameInput, { target: { value: nextName } });
      }
      fireEvent.submit(nameInput);
      expect([submit.disabled, save.mock.calls, onClose.mock.calls]).toStrictEqual([true, [], []]);
    },
    dialog,
    submit,
  };
}

describe(SaveAsModal, () => {
  it("keeps Save disabled and blocks submit until the saved-build list loads", async () => {
    const pending = createDeferred<SavedBuildList>();
    const fixture = renderSaveAs(async () => pending.promise);

    fixture.assertBlocked();
    fixture.assertBlocked("Uber");

    pending.resolve(STARTER_LIST);
    await vi.waitFor(() => {
      expect(fixture.submit.disabled).toBe(false);
    });

    fixture.assertBlocked("Starter");
    expect(
      within(fixture.dialog).getByText("A build with that name already exists in this folder."),
    ).toBeInstanceOf(HTMLElement);
  });

  it("keeps Save disabled and blocks submit when loading the saved-build list fails", async () => {
    const list = vi
      .fn<() => Promise<SavedBuildList>>()
      .mockRejectedValue(new Error("Disk unavailable"));
    const fixture = renderSaveAs(list);

    const alert = await within(fixture.dialog).findByRole("alert");
    expect(alert.textContent).toBe("Disk unavailable");

    fixture.assertBlocked();
    fixture.assertBlocked("Uber");
  });
});
