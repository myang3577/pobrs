// Promises are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

/** Runs tasks one at a time, in the order they were added. A failed task does not stop the rest. */
interface MutationQueue {
  readonly enqueue: <TResult>(task: () => Promise<TResult>) => Promise<TResult>;
  /**
   * Creates an enqueue function that shares a pending request until another task enters the queue.
   * The `onResult` of each caller runs inside the request, so it keeps the queue order.
   */
  readonly share: <TResult>() => SharedEnqueue<TResult>;
  /**
   * Calls the listener inside the queue when a task fails, before the next task starts. A failed
   * mutation can commit before it fails. Returns the function that removes the listener.
   */
  readonly onFailure: (listener: () => void) => () => void;
}

type SharedEnqueue<TResult> = (
  task: () => Promise<TResult>,
  onResult?: (result: TResult) => void,
) => Promise<TResult>;

interface SharedRequest<TResult> {
  readonly onResults: ((result: TResult) => void)[];
  readonly result: Promise<TResult>;
  /** The number of tasks in the queue after this request entered it. */
  readonly position: number;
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

async function runReporting<TResult>(
  task: () => Promise<TResult>,
  onResults: readonly ((result: TResult) => void)[],
): Promise<TResult> {
  const value = await task();
  for (const onResult of onResults) {
    onResult(value);
  }
  return value;
}

function createShare<TResult>(
  enqueue: MutationQueue["enqueue"],
  enqueuedCount: () => number,
): SharedEnqueue<TResult> {
  const shared: { pending?: SharedRequest<TResult> | undefined } = {};
  function start(task: () => Promise<TResult>): SharedRequest<TResult> {
    const onResults: ((result: TResult) => void)[] = [];
    const result = enqueue(async () => {
      try {
        return await runReporting(task, onResults);
      } finally {
        // A caller after this point would miss its `onResult`, so it starts a new request.
        if (shared.pending?.onResults === onResults) {
          shared.pending = undefined;
        }
      }
    });
    return { onResults, position: enqueuedCount(), result };
  }
  return async (task, onResult): Promise<TResult> => {
    let request = shared.pending;
    if (request?.position !== enqueuedCount()) {
      request = start(task);
      shared.pending = request;
    }
    if (onResult !== undefined) {
      request.onResults.push(onResult);
    }
    return request.result;
  };
}

/** Creates a queue. The backend commits each mutation in the order that the queue ran it. */
function createMutationQueue(): MutationQueue {
  let tail = Promise.resolve();
  let enqueued = 0;
  const failureListeners = new Set<() => void>();

  async function runNotifying<TResult>(task: () => Promise<TResult>): Promise<TResult> {
    try {
      return await task();
    } catch (error) {
      for (const listener of failureListeners) {
        listener();
      }
      throw error;
    }
  }

  async function enqueue<TResult>(task: () => Promise<TResult>): Promise<TResult> {
    const result = runAfter(tail, async () => runNotifying(task));
    tail = settled(result);
    enqueued++;
    return result;
  }

  function onFailure(listener: () => void): () => void {
    failureListeners.add(listener);
    return (): void => {
      failureListeners.delete(listener);
    };
  }

  return {
    enqueue,
    onFailure,
    share: <TResult>() => createShare<TResult>(enqueue, () => enqueued),
  };
}

export { createMutationQueue };
export type { MutationQueue };
