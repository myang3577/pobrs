import { useEffect } from "react";
import { useToasts } from "../../shared/toasts/toast-context";

/** Upstream `TreeTab` progress message without a percent: the backend reports no progress. */
const BUILDING_MESSAGE = "Building Power Report...";

/** Shows a toast while the power report builds, and hides it when the report is ready. */
function usePowerReportToast(building: boolean): void {
  const { add, remove } = useToasts();
  useEffect(() => {
    if (!building) {
      return (): void => {
        // No toast while no report builds.
      };
    }
    const id = add(BUILDING_MESSAGE);
    return (): void => {
      remove(id);
    };
  }, [add, building, remove]);
}

export { usePowerReportToast };
