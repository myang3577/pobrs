// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Test mocks require async signatures without await.
/* oxlint-disable typescript/require-await */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, ExportedBuild, IpcClient } from "../backend/types";
import { POE1_XML, createDeferred } from "../testing/test-support";
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { createMockClient } from "../backend/mock-backend";
import { createMutationQueue } from "./mutation-queue";
import { useBuildEdits } from "./use-build-edits";
import { useState } from "react";

async function loadInitialBuild(client: IpcClient): Promise<BuildView> {
  await client.importBuild(POE1_XML);
  const view = await client.getBuildView();
  if (view === undefined) {
    throw new Error("expected imported build");
  }
  return view;
}

describe(createMutationQueue, () => {
  it("runs tasks in order, also when an earlier task is slower", async () => {
    const queue = createMutationQueue();
    const events: string[] = [];
    const slow = createDeferred<string>();
    const first = queue.enqueue(async () => {
      events.push("start first");
      const value = await slow.promise;
      events.push("end first");
      return value;
    });
    const second = queue.enqueue(async () => {
      events.push("start second");
      return "b";
    });
    await Promise.resolve();
    expect(events).toStrictEqual(["start first"]);
    slow.resolve("a");
    await expect(first).resolves.toBe("a");
    await expect(second).resolves.toBe("b");
    expect(events).toStrictEqual(["start first", "end first", "start second"]);
  });

  it("keeps the result of earlier tasks when a later task fails", async () => {
    const queue = createMutationQueue();
    const failing = createDeferred<string>();
    const first = queue.enqueue(async () => "committed");
    const second = queue.enqueue(async () => failing.promise);
    const third = queue.enqueue(async () => "after failure");
    failing.reject(new Error("nothing to undo"));
    await expect(first).resolves.toBe("committed");
    await expect(second).rejects.toThrow("nothing to undo");
    await expect(third).resolves.toBe("after failure");
  });

  it("commits setBuild inside the queue and tags exportBuild with the newly committed build", async () => {
    const client = createMockClient();
    const initialBuild = await loadInitialBuild(client);
    const editDeferred = createDeferred<BuildView>();
    const updatedBuild: BuildView = { ...initialBuild, notes: "edited-before-export" };
    vi.spyOn(client, "updateNotes").mockReturnValueOnce(editDeferred.promise);
    const exportedStub: ExportedBuild = { share_code: "CODE", xml: "<PathOfBuilding/>" };
    vi.spyOn(client, "exportBuild").mockResolvedValueOnce(exportedStub);

    const queue = createMutationQueue();
    const { result } = renderHook(() => {
      const [build, setBuild] = useState<BuildView | undefined>(initialBuild);
      const [, setError] = useState("");
      const [, setNotice] = useState("");
      const edits = useBuildEdits({ build, client, queue, setBuild, setError, setNotice });
      return { build, edits };
    });

    await act(async () => {
      const savePromise = result.current.edits.handleSaveNotes("edited-before-export");
      const exportPromise = result.current.edits.exportBuild();
      editDeferred.resolve(updatedBuild);
      await Promise.all([savePromise, exportPromise]);
    });

    expect(result.current.build).toBe(updatedBuild);
    expect(result.current.edits.exported).toBe(exportedStub);
  });
});
