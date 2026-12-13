// Promises are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

/** Runs tasks one at a time, in the order they were added. A failed task does not stop the rest. */
interface MutationQueue {
  readonly enqueue: <TResult>(task: () => Promise<TResult>) => Promise<TResult>;
  /**
   * Creates an enqueue function that shares a pending request until another task enters the queue.
   */
  readonly share: <TResult>() => (task: () => Promise<TResult>) => Promise<TResult>;
}

async function runAfter<TResult>(
  previous: Promise<void>,
  task: () => Promise<TResult>,
): Promise<TResult> {
  await previous;
  return task();
}

/** Waits for the promise. A failure is not an error here: the caller of `enqueue` gets it. */
async function settled(promise: Promise<unknown>): Promise<void> {
  try {
    await promise;
  } catch {
    // Ignored on purpose.
  }
}

/** Creates a queue. The backend commits each mutation in the order that the queue ran it. */
function createMutationQueue(): MutationQueue {
  let tail = Promise.resolve();

  async function enqueue<TResult>(task: () => Promise<TResult>): Promise<TResult> {
    const result = runAfter(tail, task);
    tail = settled(result);
    return result;
  }

  function share<TResult>(): (task: () => Promise<TResult>) => Promise<TResult> {
    const shared: {
      request?: { readonly result: Promise<TResult>; readonly tail: Promise<void> } | undefined;
    } = {};
    return async (task): Promise<TResult> => {
      if (shared.request?.tail === tail) {
        return shared.request.result;
      }
      const result = enqueue(task);
      const requestTail = tail;
      shared.request = { result, tail: requestTail };
      try {
        return await result;
      } finally {
        if (shared.request?.tail === requestTail) {
          shared.request = undefined;
        }
      }
    };
  }

  return { enqueue, share };
}

export { createMutationQueue };
export type { MutationQueue };
