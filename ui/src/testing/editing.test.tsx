// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Test helpers branch on the DOM state that they wait for.

import {
  POE1_XML,
  currentBuild,
  importBuild,
  loadData,
  nodePoint,
  openConfigTab,
  openTab,
  renderApp,
  renderLoadedPoe1,
} from "./test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";

async function expectChecked(label: string, checked: boolean): Promise<void> {
  await vi.waitFor(() => {
    expect(screen.getByLabelText<HTMLInputElement>(label).checked).toBe(checked);
  });
}

function lifeText(): string | null | undefined {
  // The tree Power selector also has a Life option.
  return screen.getByText("Total Life", { ignore: "option" }).closest(".stat-row")?.textContent;
}

describe("interactive editing", () => {
  it("allocates and unallocates a node with a click and recalculates stats", async () => {
    await renderLoadedPoe1();
    expect(lifeText()).toContain("4,210");
    openTab("Tree");
    const canvas = await screen.findByLabelText("Passive tree");
    expect(screen.getByText(/9 nodes · 4 allocated/u)).toBeInstanceOf(HTMLElement);

    // The demo build allocates nodes 1 to 4. The keystone, node 6, is not allocated. A click
    // Allocates the path 5, 6.
    const point = await nodePoint("keystone");
    fireEvent.mouseDown(canvas, point);
    fireEvent.mouseUp(canvas, point);
    await screen.findByText(/9 nodes · 6 allocated/u);
    expect(lifeText()).toContain("4,230");

    fireEvent.mouseDown(canvas, point);
    fireEvent.mouseUp(canvas, point);
    await screen.findByText(/9 nodes · 5 allocated/u);
    expect(lifeText()).toContain("4,220");
  });

  it("does not toggle a node when the pointer drags", async () => {
    const client = await renderLoadedPoe1();
    openTab("Tree");
    const canvas = await screen.findByLabelText("Passive tree");
    const point = await nodePoint("keystone");

    fireEvent.mouseDown(canvas, point);
    fireEvent.mouseMove(canvas, { clientX: point.clientX + 40, clientY: point.clientY });
    fireEvent.mouseUp(canvas, { clientX: point.clientX + 40, clientY: point.clientY });
    const build = await currentBuild(client);
    expect(build.allocated_nodes).toStrictEqual([1, 2, 3, 4]);
  });

  it("shows the error of a failed edit on every tab", async () => {
    const client = await renderApp();
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    vi.spyOn(client, "allocatePassiveNodes").mockRejectedValue(new Error("allocation failed"));
    openTab("Tree");
    const canvas = await screen.findByLabelText("Passive tree");
    const point = await nodePoint("keystone");
    fireEvent.mouseDown(canvas, point);
    fireEvent.mouseUp(canvas, point);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("allocation failed");
  });

  it("enables and disables skill groups and gems", async () => {
    const client = await renderLoadedPoe1();
    openTab("Skills");

    const group = screen.getByLabelText<HTMLInputElement>("Enable skill group Main");
    expect(group.checked).toBe(true);
    fireEvent.click(group);
    await expectChecked("Enable skill group Main", false);
    expect(screen.getByText("Disabled")).toBeInstanceOf(HTMLElement);

    const gem = screen.getByLabelText<HTMLInputElement>("Enable gem Melee Physical Damage");
    expect(gem.checked).toBe(false);
    fireEvent.click(gem);
    await expectChecked("Enable gem Melee Physical Damage", true);
    const { skills } = await currentBuild(client);
    expect(skills[0]?.enabled).toBe(false);
    expect(skills[0]?.gems.map((entry) => entry.enabled)).toStrictEqual([true, true]);
  });

  it("edits boolean and number config inputs", async () => {
    const client = await renderLoadedPoe1();
    await openConfigTab();

    const power = screen.getByLabelText<HTMLInputElement>("Do you use Power Charges?");
    expect(power.checked).toBe(true);
    fireEvent.click(power);
    await expectChecked("Do you use Power Charges?", false);

    fireEvent.click(screen.getByLabelText("Do you use Frenzy Charges?"));
    await expectChecked("Do you use Frenzy Charges?", true);

    const level = screen.getByLabelText<HTMLInputElement>("Enemy Level:");
    expect(level.value).toBe("84");
    fireEvent.change(level, { target: { value: "90" } });
    fireEvent.blur(level);
    await vi.waitFor(async () => {
      const saved = await currentBuild(client);
      expect(saved.config.find((input) => input.name === "enemyLevel")?.value).toBe("90");
    });

    const { config } = await currentBuild(client);
    expect(config.find((input) => input.name === "enemyLevel")).toStrictEqual({
      kind: "number",
      name: "enemyLevel",
      value: "90",
    });
    expect(config.find((input) => input.name === "useFrenzyCharges")?.value).toBe("true");
    expect(screen.getByLabelText<HTMLSelectElement>("Is the enemy a Boss?").value).toBe("Pinnacle");
  });

  it("exports the active build as a share code", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    const code = screen.getByLabelText<HTMLInputElement>("Code");
    expect(code.disabled).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Generate" }));
    await vi.waitFor(() => {
      expect(code.value).not.toBe("");
    });
    const xml = atob(code.value.replaceAll("-", "+").replaceAll("_", "/"));
    expect(xml).toContain('nodes="1,2,3,4"');
    expect(screen.queryByLabelText("Build XML")).toBeNull();

    // A later import makes the export stale.
    await importBuild(POE1_XML);
    expect(screen.getByLabelText<HTMLInputElement>("Code").value).toBe("");
  });

  it("copies the share code and empties the box, as upstream", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue();
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    const code = screen.getByLabelText<HTMLInputElement>("Code");
    fireEvent.click(screen.getByRole("button", { name: "Generate" }));
    await vi.waitFor(() => {
      expect(code.value).not.toBe("");
    });
    const generated = code.value;
    fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    await vi.waitFor(() => {
      expect(code.value).toBe("");
    });
    expect(writeText).toHaveBeenCalledWith(generated);
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Copy" }).disabled).toBe(true);
    Reflect.deleteProperty(navigator, "clipboard");
  });
});
