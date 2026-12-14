// Positions in the tree bar read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { TreeConvertBar } from "./TreeConvertBar";
import { TreeVersionSelect } from "./TreeVersionSelect";
import type { TreeVersions } from "../../../backend/types";
import { createElement } from "react";
import { installFakeCanvas } from "../../../testing/fake-canvas";

function versions(active: string): TreeVersions {
  return {
    active,
    options: [
      { label: "3.28", version: "3_28" },
      { label: "3.29", version: "3_29" },
      { label: "3.30", version: "3_30" },
    ],
    target: "3_30",
  };
}

function buttonNames(popup: HTMLElement): readonly string[] {
  return within(popup)
    .getAllByRole("button")
    .map((button) => button.textContent);
}

function renderSelect(): ReturnType<typeof vi.fn<(version: string, keep: boolean) => void>> {
  const onConvert = vi.fn<(version: string, keep: boolean) => void>();
  render(
    createElement(TreeVersionSelect, {
      ariaLabel: "Tree version",
      onConvert,
      versions: versions("3_30"),
    }),
  );
  return onConvert;
}

function chooseVersion(version: string): HTMLElement {
  fireEvent.change(screen.getByRole("combobox", { name: "Tree version" }), {
    target: { value: version },
  });
  return screen.getByRole("dialog", { name: "Convert to Version 3.29" });
}

describe(TreeVersionSelect, () => {
  it("lists the tree versions and shows the version of the active spec", () => {
    renderSelect();
    const select = screen.getByRole<HTMLSelectElement>("combobox", { name: "Tree version" });
    expect(select.value).toBe("3_30");
    const labels = within(select)
      .getAllByRole("option")
      .map((option) => option.textContent);
    expect(labels).toStrictEqual(["3.28", "3.29", "3.30"]);
  });

  it("opens the Convert to Version popup of upstream for another version", () => {
    const onConvert = renderSelect();
    const popup = chooseVersion("3_29");
    expect(
      within(popup).getByText(
        "Warning: some or all of the passives may be de-allocated due to changes in the tree.",
      ),
    ).toBeDefined();
    expect(within(popup).getByText(/Convert will replace your current tree\./u)).toBeDefined();
    expect(buttonNames(popup)).toStrictEqual(["Convert", "Copy + Convert", "Cancel"]);
    fireEvent.click(within(popup).getByRole("button", { name: "Convert" }));
    expect(onConvert).toHaveBeenCalledExactlyOnceWith("3_29", false);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("keeps the old spec with Copy + Convert, and Cancel converts nothing", () => {
    const onConvert = renderSelect();
    fireEvent.click(within(chooseVersion("3_29")).getByRole("button", { name: "Copy + Convert" }));
    fireEvent.click(within(chooseVersion("3_29")).getByRole("button", { name: "Cancel" }));
    expect(onConvert.mock.calls).toStrictEqual([["3_29", true]]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

interface BarHandlers {
  readonly onConvert: ReturnType<
    typeof vi.fn<(version: string, keep: boolean) => Promise<boolean>>
  >;
  readonly onConvertAll: ReturnType<typeof vi.fn<(version: string) => void>>;
}

function renderBar(active: string): BarHandlers {
  const handlers = {
    onConvert: vi
      .fn<(version: string, keep: boolean) => Promise<boolean>>()
      .mockResolvedValue(true),
    onConvertAll: vi.fn<(version: string) => void>(),
  };
  render(createElement(TreeConvertBar, { versions: versions(active), ...handlers }));
  return handlers;
}

describe(TreeConvertBar, () => {
  it("shows nothing while the active spec uses the target tree", () => {
    renderBar("3_30");
    expect(screen.queryByRole("group", { name: "Older tree version" })).toBeNull();
  });

  it("converts an older spec to the target tree and keeps the old spec, as upstream", async () => {
    const handlers = renderBar("3_28");
    const bar = screen.getByRole("group", { name: "Older tree version" });
    expect(
      within(bar).getByText(
        "This is an older tree version, which may not be fully compatible with the current game version.",
      ),
    ).toBeDefined();
    expect(buttonNames(bar)).toStrictEqual(["Convert to 3.30", "Convert all trees to 3.30"]);
    fireEvent.click(within(bar).getByRole("button", { name: "Convert to 3.30" }));
    expect(handlers.onConvert).toHaveBeenCalledExactlyOnceWith("3_30", true);
    const message = await screen.findByRole("dialog", { name: "Tree Converted" });
    expect(within(message).getByText(/The tree has been converted to 3\.30\./u)).toBeDefined();
    fireEvent.click(within(message).getByRole("button", { name: "Ok" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("converts all trees from the Convert all to Version popup", () => {
    const handlers = renderBar("3_29");
    fireEvent.click(screen.getByRole("button", { name: "Convert all trees to 3.30" }));
    const popup = screen.getByRole("dialog", { name: "Convert all to Version 3.30" });
    expect(
      within(popup).getByText(/Convert will replace all trees that are not Version 3\.30\./u),
    ).toBeDefined();
    expect(buttonNames(popup)).toStrictEqual(["Convert", "Cancel"]);
    fireEvent.click(within(popup).getByRole("button", { name: "Convert" }));
    expect(handlers.onConvertAll).toHaveBeenCalledExactlyOnceWith("3_30");
    expect(handlers.onConvert).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

/** The controls of the tree bar, from the reset button to the node search. */
async function barFromReset(): Promise<readonly Element[]> {
  const reset = await screen.findByRole("button", { name: "Reset Tree/Tattoos" });
  const search = screen.getByRole("searchbox", { name: "Search nodes" });
  const controls = [
    ...document.querySelectorAll(".tree-toolbar button, .tree-toolbar select, .tree-toolbar input"),
  ];
  return controls.slice(controls.indexOf(reset), controls.indexOf(search) + 1);
}

describe("tree version in the tree bar", () => {
  it("puts Version: and the drop-down after the reset button, as upstream", async () => {
    installFakeCanvas();
    await renderLoadedPoe1();
    openTab("Tree");
    const select = screen.getByRole<HTMLSelectElement>("combobox", { name: "Tree version" });
    expect(select.value).toBe("3_30");
    expect(select.previousElementSibling?.textContent).toBe("Version:");
    await expect(barFromReset()).resolves.toStrictEqual([
      screen.getByRole("button", { name: "Reset Tree/Tattoos" }),
      select,
      screen.getByRole("searchbox", { name: "Search nodes" }),
    ]);
  });
});
