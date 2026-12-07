/**
 * Applies values at most once for each animation frame. The first value of a burst applies at
 * once, so a single event has no delay. The values that come before the next frame merge into one,
 * which applies on that frame.
 */
interface FrameCoalescer<Value> {
  readonly queue: (value: Value) => void;
  /** Applies the pending value now. */
  readonly flush: () => void;
  /** Drops the pending value and the requested frame. */
  readonly cancel: () => void;
}

interface CoalescerState<Value> {
  /** The merged value that waits for the next frame. */
  pending: { readonly value: Value } | undefined;
  /** The requested frame. While it is set, new values wait for it. */
  frame: number | undefined;
}

function frameCoalescer<Value>(
  apply: (value: Value) => void,
  merge: (older: Value, newer: Value) => Value,
): FrameCoalescer<Value> {
  const state: CoalescerState<Value> = { frame: undefined, pending: undefined };
  function flush(): void {
    const { pending } = state;
    state.pending = undefined;
    if (pending !== undefined) {
      apply(pending.value);
    }
  }
  function onFrame(): void {
    state.frame = undefined;
    if (state.pending !== undefined) {
      flush();
      // The burst can go on, so the next value waits for the next frame.
      state.frame = requestAnimationFrame(onFrame);
    }
  }
  /** The value merged into the pending one, if any. */
  function merged(value: Value): Value {
    if (state.pending === undefined) {
      return value;
    }
    return merge(state.pending.value, value);
  }
  function queue(value: Value): void {
    if (state.frame === undefined) {
      apply(value);
      state.frame = requestAnimationFrame(onFrame);
      return;
    }
    state.pending = { value: merged(value) };
  }
  function cancel(): void {
    if (state.frame !== undefined) {
      cancelAnimationFrame(state.frame);
    }
    state.frame = undefined;
    state.pending = undefined;
  }
  return { cancel, flush, queue };
}

export { frameCoalescer };
export type { FrameCoalescer };
