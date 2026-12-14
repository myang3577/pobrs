// Payloads of the import boxes and of links to build sites.

import type { BuildImportSummary } from "../index";

/** A link to a build on a build site. */
interface BuildLink {
  /** Name of the build site. */
  readonly site: string;
  /** Address that the app downloads. */
  readonly url: string;
  /** The link of the build page, which a save writes as `importLink`. */
  readonly link: string;
}

/**
 * What the text of an import box is: a build site link, a share code, build XML, or neither. The
 * box shows it while the user types, as upstream `importCodeState` does.
 */
type BuildInputKind =
  | {
      readonly kind: "link";
      readonly site: string;
      /** The link of the build page, which a save writes as `importLink`. */
      readonly link: string;
    }
  | { readonly kind: "code" }
  | { readonly kind: "xml" }
  | { readonly kind: "invalid" };

/** Where an import goes: the active build, which keeps its saved file, or a new build. */
type ImportTarget = "active" | "new";

/**
 * Imports a share code or XML to `target`. `importLink` is the build site link that it came from,
 * absent for a code or XML that the user pasted.
 */
type ImportBuild = (
  input: string,
  target: ImportTarget,
  importLink?: string,
) => Promise<BuildImportSummary>;

export type { BuildInputKind, BuildLink, ImportBuild, ImportTarget };
