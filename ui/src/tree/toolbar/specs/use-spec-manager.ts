import { useCallback, useEffect, useState } from "react";
import type { SpecStep } from "../keys/tree-keys";
import type { TreeSpecHandlers } from "../../overlay/tools/TreeSpecBar";
import type { TreeSpecRow } from "../../../backend/types/tree/specs";

type ListSpecRows = () => Promise<readonly TreeSpecRow[]>;

interface LoadedRows {
  readonly revision: string;
  readonly rows: readonly TreeSpecRow[] | undefined;
}

/** The rows, or `undefined` when they fail to load. The list then shows the titles. */
async function loadRows(source: ListSpecRows): Promise<readonly TreeSpecRow[] | undefined> {
  try {
    return await source();
  } catch {
    return undefined;
  }
}

/** The rows of the spec list while `list` is set. They reload after each edit. */
function useSpecRows(
  list: ListSpecRows | undefined,
  revision: string,
): readonly TreeSpecRow[] | undefined {
  const [loaded, setLoaded] = useState<LoadedRows>();
  useEffect(() => {
    let live = true;
    async function fetchRows(source: ListSpecRows): Promise<void> {
      const rows = await loadRows(source);
      if (live) {
        setLoaded({ revision, rows });
      }
    }
    if (list !== undefined) {
      void fetchRows(list);
    }
    return (): void => {
      live = false;
    };
  }, [list, revision]);
  if (list === undefined || loaded?.revision !== revision) {
    return undefined;
  }
  return loaded.rows;
}

interface SpecManager {
  readonly open: boolean;
  readonly rows: readonly TreeSpecRow[] | undefined;
  readonly handleOpen: () => void;
  readonly handleClose: () => void;
  /** Activates the previous or next spec, like upstream's Up and Down keys. */
  readonly handleStep: (step: SpecStep) => void;
}

/** Activates the spec `step` positions from the active one, when it exists. */
function stepSpec(specs: TreeSpecHandlers | undefined, step: SpecStep): void {
  if (specs === undefined) {
    return;
  }
  const next = specs.active + step;
  if (specs.sets.some((spec) => spec.id === next)) {
    void specs.handleSelect(next);
  }
}

function rowSourceOf(showing: boolean, list: ListSpecRows | undefined): ListSpecRows | undefined {
  if (!showing) {
    return undefined;
  }
  return list;
}

/** The open state of the tree spec manager, its rows, and the spec step of the Up and Down keys. */
function useSpecManager(
  specs: TreeSpecHandlers | undefined,
  listRows: ListSpecRows | undefined,
  revision: string,
): SpecManager {
  const [open, setOpen] = useState(false);
  const showing = open && specs !== undefined;
  const rows = useSpecRows(rowSourceOf(showing, listRows), revision);
  const handleOpen = useCallback(() => {
    setOpen(true);
  }, []);
  const handleClose = useCallback(() => {
    setOpen(false);
  }, []);
  const handleStep = useCallback(
    (step: SpecStep) => {
      stepSpec(specs, step);
    },
    [specs],
  );
  return { handleClose, handleOpen, handleStep, open: showing, rows };
}

export { useSpecManager };
export type { SpecManager };
