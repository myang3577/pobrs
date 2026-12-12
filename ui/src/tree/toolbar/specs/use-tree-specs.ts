import type {
  IpcClient,
  NamedSetSummary,
  TreeGraphView,
  TreeSpecDiff,
} from "../../../backend/types";
import type { SpecManager } from "./use-spec-manager";
import type { TreeBarExtrasProps } from "../../overlay/tools/tree-bar-extras";
import { useSpecCompare } from "../../overlay/tools/use-spec-compare";
import { useSpecManager } from "./use-spec-manager";

const NO_SPECS: readonly NamedSetSummary[] = [];
const DEFAULT_SPEC_INDEX = 1;
const INITIAL_VERSION = 0;

interface TreeSpecsInput extends Pick<
  TreeBarExtrasProps,
  "buildGeneration" | "buildRevision" | "compareTreeSpecs" | "specs"
> {
  readonly listTreeSpecRows?: IpcClient["listTreeSpecRows"] | undefined;
  /** What a compared build of the Compare tab changes. It replaces the spec compare. */
  readonly compareDiff?: TreeSpecDiff | undefined;
}

interface TreeSpecs {
  readonly compare: ReturnType<typeof useSpecCompare>;
  readonly manager: SpecManager;
}

/** The spec compare and the spec manager of the Tree tab. */
function useTreeSpecs(input: TreeSpecsInput, tree: TreeGraphView | undefined): TreeSpecs {
  const { specs } = input;
  const buildGeneration = input.buildGeneration ?? INITIAL_VERSION;
  const buildRevision = input.buildRevision ?? INITIAL_VERSION;
  const compare = useSpecCompare({
    activeSpec: specs?.active ?? DEFAULT_SPEC_INDEX,
    buildGeneration,
    buildRevision,
    compareTreeSpecs: input.compareTreeSpecs,
    externalDiff: input.compareDiff,
    sets: specs?.sets ?? NO_SPECS,
    tree,
  });
  const manager = useSpecManager(
    specs,
    input.listTreeSpecRows,
    `${buildGeneration}:${buildRevision}`,
  );
  return { compare, manager };
}

export { useTreeSpecs };
