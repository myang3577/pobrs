// Promises are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

/** Runs tasks one at a time, in the order they were added. A failed task does not stop the rest. */
interface MutationQueue {
  readonly enqueue: <TResult>(task: () => Promise<TResult>) => Promise<TResult>;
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
  return {
    enqueue: async <TResult>(task: () => Promise<TResult>): Promise<TResult> => {
      const result = runAfter(tail, task);
      tail = settled(result);
      return result;
    },
  };
}

export { createMutationQueue };
export type { MutationQueue };
