// @vitest-environment jsdom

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

const FIRST_ITEM_ID = 10;
const SECOND_ITEM_ID = 11;
const STALE_ITEM_ID = 12;
const INITIAL_GEN = 1;
const STALE_RESULT_INDEX = 2;

interface RenderEditsOptions {
  readonly client: IpcClient;
  readonly initialBuild: BuildView;
  readonly queue: ReturnType<typeof createMutationQueue>;
  readonly buildGenerationRef?: { readonly current: number };
}

function renderEditsHook({
  buildGenerationRef,
  client,
  initialBuild,
  queue,
}: RenderEditsOptions): ReturnType<
  typeof renderHook<
    { readonly build: BuildView | undefined; readonly edits: ReturnType<typeof useBuildEdits> },
    unknown
  >
> {
  return renderHook(() => {
    const [build, setBuild] = useState<BuildView | undefined>(initialBuild);
    const [, setError] = useState("");
    const [, setNotice] = useState("");
    const edits = useBuildEdits({
      build,
      buildGenerationRef,
      client,
      queue,
      setBuild,
      setError,
      setNotice,
    });
    return { build, edits };
  });
}

function recordDeleteHandler(
  events: string[],
  firstDelete: ReturnType<typeof createDeferred<BuildView>>,
  initialBuild: BuildView,
): (id: number) => Promise<BuildView> {
  return async (id) => {
    events.push(`delete:${id}`);
    if (id === FIRST_ITEM_ID) {
      return firstDelete.promise;
    }
    return initialBuild;
  };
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
    const { result } = renderEditsHook({ client, initialBuild, queue });

    await act(async () => {
      const savePromise = result.current.edits.handleSaveNotes(() => "edited-before-export");
      const exportPromise = result.current.edits.exportBuild();
      editDeferred.resolve(updatedBuild);
      await Promise.all([savePromise, exportPromise]);
    });

    expect(result.current.build).toBe(updatedBuild);
    expect(result.current.edits.exported).toBe(exportedStub);
  });

  it("runs handleDeleteItems atomically in the queue and aborts after a build replacement", async () => {
    const client = createMockClient();
    const initialBuild = await loadInitialBuild(client);
    const firstDelete = createDeferred<BuildView>();
    const events: string[] = [];
    vi.spyOn(client, "deleteItem").mockImplementation(
      recordDeleteHandler(events, firstDelete, initialBuild),
    );

    const queue = createMutationQueue();
    const buildGenerationRef = { current: INITIAL_GEN };
    const { result } = renderEditsHook({ buildGenerationRef, client, initialBuild, queue });

    let staleResult = true;
    await act(async () => {
      const batch = result.current.edits.handleDeleteItems([FIRST_ITEM_ID, SECOND_ITEM_ID]);
      const replace = queue.enqueue(async () => {
        events.push("replace");
        buildGenerationRef.current += INITIAL_GEN;
      });
      const stale = result.current.edits.handleDeleteItems([STALE_ITEM_ID]);
      firstDelete.resolve(initialBuild);
      const results = await Promise.all([batch, replace, stale]);
      staleResult = results[STALE_RESULT_INDEX];
    });

    expect(events).toStrictEqual([
      `delete:${FIRST_ITEM_ID}`,
      `delete:${SECOND_ITEM_ID}`,
      "replace",
    ]);
    expect(staleResult).toBe(false);
  });
});
