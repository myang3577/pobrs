// Props are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { TextSpan } from "../../../../backend/types";
import { withKeys } from "../../../../shared/with-keys";

/** Text in the colors of upstream. */
function TextSpans({ spans }: { readonly spans: readonly TextSpan[] }): JSX.Element {
  return (
    <>
      {withKeys(spans, (span) => span.text).map(({ item, key }) => (
        <span key={key} data-tone={item.color?.toLowerCase()}>
          {item.text}
        </span>
      ))}
    </>
  );
}

export { TextSpans };
