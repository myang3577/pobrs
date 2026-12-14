import type { JSX } from "react";
import { Modal } from "../Modal";

interface LoadoutsHelpModalProps {
  readonly onClose: () => void;
}

/** Loadouts help popup matching upstream `help.txt` section 7 (`Help >>`). */
function LoadoutsHelpModal({ onClose }: LoadoutsHelpModalProps): JSX.Element {
  return (
    <Modal title="Loadouts" onClose={onClose}>
      <div className="loadout-help">
        <p>
          Loadouts can be selected from the dropdown in the top bar. Selecting a Loadout loads all
          four sets at once. Loadouts are registered automatically based on one of three rules:
        </p>
        <ol>
          <li>All four sets share the same name, e.g. &ldquo;Leveling&rdquo;.</li>
          <li>
            All four sets share the same alphanumeric identifier inside braces &#123; &#125;, e.g.
            &ldquo;Leveling Tree &#123;1&#125;&rdquo; and &ldquo;Early Game &#123;1,2&#125;&rdquo;.
            The Loadout name in the dropdown comes from the Tree spec.
          </li>
          <li>
            If a set type (other than the passive tree) has only one set, e.g. &ldquo;Default&rdquo;
            config set, it belongs to every Loadout.
          </li>
        </ol>
        <p>
          Use &ldquo;Manage&rdquo; to create, rename, copy, customize, delete, or reorder Loadouts.
          Use &ldquo;Sync&rdquo; to refresh the Loadouts list.
        </p>
      </div>
    </Modal>
  );
}

export { LoadoutsHelpModal };
