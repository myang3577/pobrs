// Test bodies read as one sequence of user steps.

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { App } from "../../App";
import { createElement } from "react";
import { createMockClient } from "../../backend/mock-backend";

describe("links of the pob: protocol handler", () => {
  it("imports the build of a link that opened the app after the confirmation", async () => {
    const client = createMockClient();
    vi.spyOn(client, "takeOpenedLinks").mockResolvedValueOnce(["pob://pobbin/abc"]);
    const importBuild = vi.spyOn(client, "importBuild");
    render(createElement(App, { client }));

    const dialog = await screen.findByRole("dialog", { name: "Import from pobb.in" });
    expect(within(dialog).getByText("https://pobb.in/pob/abc")).toBeInstanceOf(HTMLElement);
    fireEvent.click(within(dialog).getByRole("button", { name: "Download" }));
    await vi.waitFor(() => {
      expect(importBuild).toHaveBeenCalledWith(
        expect.stringContaining("<PathOfBuilding>"),
        "new",
        "https://pobb.in/abc",
      );
    });
  });

  it("reads a later link when the window gets the focus", async () => {
    const client = createMockClient();
    const take = vi.spyOn(client, "takeOpenedLinks");
    render(createElement(App, { client }));
    await screen.findByText("Game data: Not Loaded");
    expect(screen.queryByRole("dialog")).toBeNull();

    take.mockResolvedValueOnce(["pob://example/abc"]);
    fireEvent.focus(globalThis.window);
    const dialog = await screen.findByRole("dialog", { name: "Open build link" });
    expect(within(dialog).getByRole("alert").textContent).toContain("not a link");
  });
});
