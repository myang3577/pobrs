// Inline handlers are idiomatic React; zero count checks read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly socket lists and async callbacks.

import type {
  AffixGroupOption,
  ClusterJewelAffixPool,
  ClusterJewelCatalog,
  ClusterJewelCraftSpec,
  ClusterJewelNotableOption,
  TreeJewelSocketView,
} from "../../../backend/types";
import { ClusterBaseFields } from "./ClusterBaseFields";
import { ClusterDestinationFields } from "./ClusterDestinationFields";
import { ClusterExtraAffixPicker } from "./ClusterExtraAffixPicker";
import { ClusterNotablePicker } from "./ClusterNotablePicker";
import { ItemCard } from "../card/ItemCard";
import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";
import { useClusterCrafter } from "./use-cluster-crafter";
import { useState } from "react";

const EMPTY_NOTABLES: readonly ClusterJewelNotableOption[] = [];
const EMPTY_GROUPS: readonly AffixGroupOption[] = [];

interface ClusterJewelModalProps {
  readonly clusterJewelCatalog: () => Promise<ClusterJewelCatalog>;
  readonly clusterJewelAffixes: (
    baseName: string,
    skillId: string,
  ) => Promise<ClusterJewelAffixPool>;
  readonly jewelSockets: readonly TreeJewelSocketView[];
  readonly onCraft: (spec: ClusterJewelCraftSpec) => Promise<string | undefined>;
  readonly onClose: () => void;
}

/** Modal for crafting a `PoE` 1 Small, Medium, or Large Cluster Jewel. */
function ClusterJewelModal({
  clusterJewelCatalog,
  clusterJewelAffixes,
  jewelSockets,
  onCraft,
  onClose,
}: ClusterJewelModalProps): JSX.Element {
  const crafter = useClusterCrafter({ clusterJewelAffixes, clusterJewelCatalog, jewelSockets });
  const [skillSearch, setSkillSearch] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [submitError, setSubmitError] = useState("");

  function applySubmitResult(err: string | undefined): void {
    if (err === undefined) {
      onClose();
    } else {
      setSubmitError(err);
    }
  }

  async function handleSubmit(): Promise<void> {
    const spec = crafter.buildSpec();
    if (spec === undefined) {
      return;
    }
    setSubmitting(true);
    setSubmitError("");
    try {
      applySubmitResult(await onCraft(spec));
    } finally {
      setSubmitting(false);
    }
  }

  const activeError = submitError || crafter.error;
  const controlsDisabled = submitting || crafter.loadingCatalog;
  const pickersDisabled = controlsDisabled || !crafter.poolReady;

  return (
    <Modal title="Craft Cluster Jewel" onClose={onClose}>
      {crafter.loadingCatalog && <p className="muted">Loading cluster jewel catalog...</p>}
      {crafter.catalog !== undefined && (
        <div className="cluster-crafter-body">
          <ClusterBaseFields
            crafter={crafter}
            disabled={controlsDisabled}
            skillSearch={skillSearch}
            onSkillSearchChange={setSkillSearch}
          />
          <ClusterNotablePicker
            disabled={pickersDisabled}
            loading={crafter.loadingAffixes}
            maxNotables={crafter.selectedJewel?.max_notables ?? 0}
            notables={crafter.affixPool?.notables ?? EMPTY_NOTABLES}
            prefixCount={crafter.prefixCount}
            selected={crafter.selectedNotables}
            suffixCount={crafter.suffixCount}
            onRemove={crafter.handleRemoveNotable}
            onToggle={crafter.handleToggleNotable}
          />
          <ClusterExtraAffixPicker
            disabled={pickersDisabled}
            prefixCount={crafter.prefixCount}
            prefixes={crafter.affixPool?.prefixes ?? EMPTY_GROUPS}
            selected={crafter.selectedExtraAffixes}
            suffixCount={crafter.suffixCount}
            suffixes={crafter.affixPool?.suffixes ?? EMPTY_GROUPS}
            onAdd={crafter.handleAddExtraAffix}
            onRemove={crafter.handleRemoveExtraAffix}
          />
          <ClusterDestinationFields
            crafter={crafter}
            disabled={controlsDisabled}
            jewelSockets={crafter.compatibleSockets}
          />
          {crafter.previewText !== "" && (
            <div className="cluster-preview-wrap">
              <ItemCard raw={crafter.previewText} label="Cluster jewel preview" />
            </div>
          )}
        </div>
      )}
      {activeError !== "" && (
        <p className="error" role="alert">
          {activeError}
        </p>
      )}
      <div className="modal-actions">
        <button type="button" disabled={submitting} onClick={onClose}>
          Cancel
        </button>
        <button
          type="button"
          disabled={controlsDisabled || crafter.selectedSkill === undefined || !crafter.poolReady}
          onClick={() => {
            void handleSubmit();
          }}
        >
          Craft Cluster Jewel
        </button>
      </div>
    </Modal>
  );
}

export { ClusterJewelModal };
