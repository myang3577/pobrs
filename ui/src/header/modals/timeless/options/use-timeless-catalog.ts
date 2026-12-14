// One query controls both the loading and the error state.
/* oxlint-disable eslint/no-ternary */

import type { IpcClient, TimelessFinderCatalog } from "../../../../backend/types";
import { useEffect, useState } from "react";
import { errorMessage } from "../../../../backend/ipc";

interface CatalogLoad {
  readonly jewelType: number;
  readonly catalog?: TimelessFinderCatalog;
  readonly error?: string;
}

function useTimelessCatalog(
  jewelType: number,
  load: IpcClient["timelessFinderCatalog"],
): {
  readonly catalog: TimelessFinderCatalog | undefined;
  readonly pending: boolean;
  readonly error: string | undefined;
} {
  const [entry, setEntry] = useState<CatalogLoad>();
  useEffect(() => {
    let active = true;
    async function readCatalog(): Promise<void> {
      try {
        const catalog = await load(jewelType);
        if (active) {
          setEntry({ catalog, jewelType });
        }
      } catch (error) {
        if (active) {
          setEntry((previous) => ({ ...previous, error: errorMessage(error), jewelType }));
        }
      }
    }
    void readCatalog();
    return (): void => {
      active = false;
    };
  }, [jewelType, load]);
  const current = entry?.jewelType === jewelType;
  return { catalog: entry?.catalog, error: current ? entry.error : undefined, pending: !current };
}

export { useTimelessCatalog };
