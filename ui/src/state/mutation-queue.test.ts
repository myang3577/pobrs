// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Test mocks require async signatures without await.
/* oxlint-disable typescript/require-await */

import { describe, expect, it } from "vitest";
import { createDeferred } from "../testing/test-support";
import { createMutationQueue } from "./mutation-queue";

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
});
