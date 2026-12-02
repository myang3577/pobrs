// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView } from "../backend/types";
import type { JSX } from "react";

/** Saved config inputs of the active config set. */
function ConfigTab({ build }: { readonly build: BuildView | undefined }): JSX.Element {
  const config = build?.config ?? [];
  return (
    <section aria-label="Config" className="tab-panel">
      {config.length === 0 && <p className="muted">No config options set.</p>}
      <table>
        <tbody>
          {config.map((input) => (
            <tr key={input.name}>
              <th scope="row">{input.name}</th>
              <td>{input.value}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

export { ConfigTab };
