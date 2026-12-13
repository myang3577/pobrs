// The passive points of a tree spec and the progress that they need.

/** Allocated passive and ascendancy point counts of the active spec. */
interface AllocationCounts {
  readonly points: number;
  readonly ascendancy: number;
  readonly total: number;
  /** Points used against `max_points`. `PoE` 2 does not count the smaller weapon set. */
  readonly budget_points: number;
  /** Passive point budget. `0` without a calculated build. */
  readonly max_points: number;
  /** Ascendancy point budget. `0` without a calculated build. */
  readonly max_ascendancy: number;
  /** Weapon set points and their budget. `PoE` 2 only. */
  readonly weapon_sets?: WeaponSetCounts | undefined;
  /** The progress that `budget_points` need: the point tooltip of upstream. */
  readonly progress: PlayerProgress;
  /**
   * Gold that the refund of one passive point costs at the character level. An ascendancy point
   * costs five times as much. `0` without game data.
   */
  readonly gold_per_point: number;
}

/** The labyrinth that upstream suggests for the required level. */
type Labyrinth = "Cruel Lab" | "Merciless Lab" | "Normal Lab" | "Uber Lab";

/** Estimated player progress of the allocated points (upstream `Build:EstimatePlayerProgress`). */
interface PlayerProgress {
  readonly required_level: number;
  /** Act of the required level. `null` is "Endgame". */
  readonly act: number | null;
  /** Quest points until that act. `null` for `PoE` 2. */
  readonly quest_points: number | null;
  /** Points from other sources. `PoE` 1 counts them from act 3. */
  readonly extra_points: number;
  readonly labyrinth: Labyrinth | null;
}

/** Points of the `PoE` 2 weapon sets (`[set1, set2, set3]`) and the budget of each set. */
interface WeaponSetCounts {
  readonly used: readonly [number, number, number];
  /** Number of weapon sets shown (`2`, or `3` when set 3 is available or has allocated nodes). */
  readonly count: number;
  readonly max: number;
}

export type { AllocationCounts, Labyrinth, PlayerProgress, WeaponSetCounts };
