// Inline focus handler selects the share code cleanly without extra memoization boilerplate.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// DOM event targets are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { CopyButton } from "../../header/CopyButton";
import type { JSX } from "react";

interface PreviewShareCodeProps {
  readonly loading: boolean;
  readonly shareCode: string;
}

function placeholderOf(loading: boolean): string {
  if (loading) {
    return "Generating share code...";
  }
  return "";
}

/** Read-only PoB share code box with one-click copy. */
function PreviewShareCode({ loading, shareCode }: PreviewShareCodeProps): JSX.Element {
  return (
    <div className="preview-share-box">
      <div className="copy-row">
        <strong>Share code</strong>
        {shareCode !== "" && <CopyButton label="share code" text={shareCode} />}
      </div>
      <textarea
        readOnly
        rows={4}
        aria-label="Share code"
        placeholder={placeholderOf(loading)}
        value={shareCode}
        onFocus={(event) => {
          event.target.select();
        }}
      />
    </div>
  );
}

export { PreviewShareCode };
