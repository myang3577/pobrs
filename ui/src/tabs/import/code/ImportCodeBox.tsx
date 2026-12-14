// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import "./import-code.css";
import type { JSX, Ref } from "react";
import type { ImportCode } from "./use-import-code";

interface ImportCodeBoxProps {
  /** The label of the box, which upstream shows above it. */
  readonly label: string;
  readonly code: ImportCode;
  readonly ref?: Ref<HTMLTextAreaElement>;
}

/**
 * The one-line import box of upstream, and the label that tells if its text is valid. Enter
 * submits the form. It is a text area, so that pasted XML keeps its lines.
 */
function ImportCodeBox({ label, code, ref }: ImportCodeBoxProps): JSX.Element {
  return (
    <div className="import-code">
      <label>
        {label}
        <textarea
          ref={ref}
          className="import-code-input"
          rows={1}
          wrap="off"
          spellCheck={false}
          value={code.input}
          onChange={(event) => {
            code.setInput(event.target.value);
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault();
              event.currentTarget.form?.requestSubmit();
            }
          }}
        />
      </label>
      <span aria-live="polite" className="import-code-state" data-valid={code.state?.valid}>
        {code.state?.text}
      </span>
    </div>
  );
}

export { ImportCodeBox };
