// The passive tree versions of a build.

/** One entry of the tree version drop-down (upstream `treeVersionList`). */
interface TreeVersionOption {
  /** Version, for example `3_29`. */
  readonly version: string;
  /** Display of the version, for example `3.29`. */
  readonly label: string;
}

/** The passive tree versions of the game data of a build. */
interface TreeVersions {
  /** The loaded trees, oldest first. */
  readonly options: readonly TreeVersionOption[];
  /** Version of the active spec. */
  readonly active: string;
  /** The target tree, which upstream offers above the tree bar for an older spec. */
  readonly target: string;
}

export type { TreeVersionOption, TreeVersions };
