// Sprites hold canvas images, which are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useMemo, useRef } from "react";
import type { TurningRingState } from "../../../assets/tree-sprites/rings/turning-rings";
import { hasTurningRings } from "../../../assets/tree-sprites/rings/turning-rings";

const REDUCED_MOTION = "(prefers-reduced-motion: reduce)";

/** The rings turn about 1.2 degrees a second, so 10 frames a second look smooth. */
const RING_FRAME_MS = 100;

/** The clock of upstream without animations: the rings draw unturned. */
const STATIC_CLOCK = 0;

function reducedMotion(): MediaQueryList | undefined {
  if (typeof globalThis.matchMedia !== "function") {
    return undefined;
  }
  return globalThis.matchMedia(REDUCED_MOTION);
}

/**
 * The time in milliseconds that turns the rings of the socketed jewels, as upstream `GetTime()`.
 * With reduced motion, 0: the rings draw unturned, as upstream does with animations off.
 */
function ringClock(): number {
  if (reducedMotion()?.matches === true) {
    return STATIC_CLOCK;
  }
  return performance.now();
}

/** What the ring timer runs for. */
interface RingTimerInput {
  /** A turning ring is on the canvas. */
  readonly active: boolean;
  /** The user prefers reduced motion. */
  readonly reduced: () => boolean;
  readonly tick: () => void;
}

/** A timer that ticks each frame while active, the document shows, and motion is allowed. */
interface RingTimer {
  /** Starts or stops the timer for the current state, and ticks once if it is active. */
  readonly restart: () => void;
  readonly stop: () => void;
}

function ringTimer(input: RingTimerInput): RingTimer {
  const running: { timer: ReturnType<typeof setInterval> | undefined } = { timer: undefined };
  function stop(): void {
    clearInterval(running.timer);
    running.timer = undefined;
  }
  function start(): void {
    if (input.active && running.timer === undefined && !document.hidden && !input.reduced()) {
      running.timer = setInterval(input.tick, RING_FRAME_MS);
    }
  }
  function restart(): void {
    stop();
    start();
    if (input.active && !document.hidden) {
      input.tick();
    }
  }
  start();
  return { restart, stop };
}

/**
 * Calls `redraw` 10 times a second while `active`, the document shows, and the user does not
 * prefer reduced motion. When the document shows again or the motion preference changes, it
 * redraws once, so the rings move to their angle at once.
 */
function useRingAnimation(active: boolean, redraw: () => void): void {
  const redrawRef = useRef(redraw);
  useEffect(() => {
    redrawRef.current = redraw;
  }, [redraw]);
  useEffect(() => {
    const motion = reducedMotion();
    const timer = ringTimer({
      active,
      reduced: () => motion?.matches === true,
      tick: () => {
        redrawRef.current();
      },
    });
    document.addEventListener("visibilitychange", timer.restart);
    motion?.addEventListener("change", timer.restart);
    return (): void => {
      timer.stop();
      document.removeEventListener("visibilitychange", timer.restart);
      motion?.removeEventListener("change", timer.restart);
    };
  }, [active]);
}

/** Turns the rings with `redraw` while the canvas of `state` shows turning ring art. */
function useRingTurns(state: TurningRingState, redraw: () => void): void {
  const turning = useMemo(() => hasTurningRings(state), [state]);
  useRingAnimation(turning, redraw);
}

export { RING_FRAME_MS, ringClock, useRingAnimation, useRingTurns };
