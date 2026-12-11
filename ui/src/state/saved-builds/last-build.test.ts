// @vitest-environment jsdom

import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { App } from "../../App";
import { createElement } from "react";
import { createMockClient } from "../../backend/mock-backend";

describe("last build at startup", () => {
  it("shows why the last build did not open", async () => {
    const client = createMockClient();
    const status = await client.getAppStatus();
    vi.spyOn(client, "getAppStatus").mockResolvedValueOnce({
      ...status,
      last_build_error: "The last build did not open: saved build 'A' not found",
    });
    render(createElement(App, { client }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("The last build did not open: saved build 'A' not found");
  });
});
