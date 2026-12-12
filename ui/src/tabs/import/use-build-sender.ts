import type { BuildFileCommands, BuildLink, ImportTarget } from "../../backend/types";
import type { ImportMode } from "./import-mode";
import { errorMessage } from "../../backend/ipc";
import { useState } from "react";

/** The start of a pasted link or protocol link. The backend decides if it is a link to a build. */
const LINK_START = /^[\s?]*(?:https?:\/\/|pob2?:)/iu;

const COMPARED = "Pinned the imported build as the comparison baseline of the stats.";

interface BuildLinkSender {
  readonly links: Pick<BuildFileCommands, "downloadBuildLink" | "findBuildLink">;
  readonly onError: (message: string) => void;
  /** Imports a build. `importLink` is the build site link that it came from. */
  readonly onImport: (input: string, target: ImportTarget, importLink: string | undefined) => void;
  /** Calculates a build and pins it as the comparison. */
  readonly onCompare: (input: string) => Promise<void>;
}

/** A build that waits for the confirmation of an import to the active build. */
interface PendingImport {
  readonly code: string;
  readonly importLink: string | undefined;
}

interface BuildSender {
  /** Sends the text of the import box. A link first asks before the download. */
  readonly submit: (input: string) => void;
  /** The build site link that waits for the confirmation of the download. */
  readonly link: BuildLink | undefined;
  readonly handleDownloaded: (code: string) => void;
  /** Whether an import to the active build waits for its confirmation. */
  readonly confirming: boolean;
  readonly handleConfirm: () => void;
  readonly handleCancel: () => void;
  /** The result of an import as comparison. */
  readonly notice: string;
}

/** Sends a pasted or downloaded build to the import mode of upstream `ImportTab.lua`. */
function useBuildSender(props: BuildLinkSender, mode: ImportMode): BuildSender {
  const [link, setLink] = useState<BuildLink>();
  const [pending, setPending] = useState<PendingImport>();
  const [notice, setNotice] = useState("");

  async function compare(code: string): Promise<void> {
    try {
      await props.onCompare(code);
      setNotice(COMPARED);
    } catch (error_) {
      props.onError(errorMessage(error_));
    }
  }
  function send(code: string, importLink?: string): void {
    setNotice("");
    if (mode === "active") {
      setPending({ code, importLink });
    } else if (mode === "new") {
      props.onImport(code, "new", importLink);
    } else {
      void compare(code);
    }
  }
  async function askForLink(input: string): Promise<void> {
    try {
      setLink(await props.links.findBuildLink(input));
    } catch (error_) {
      props.onError(errorMessage(error_));
    }
  }
  return {
    confirming: pending !== undefined,
    handleCancel: () => {
      setLink(undefined);
      setPending(undefined);
    },
    handleConfirm: () => {
      if (pending !== undefined) {
        props.onImport(pending.code, "active", pending.importLink);
      }
      setPending(undefined);
    },
    handleDownloaded: (code) => {
      setLink(undefined);
      send(code, link?.link);
    },
    link,
    notice,
    submit: (input) => {
      if (LINK_START.test(input)) {
        void askForLink(input);
      } else {
        send(input);
      }
    },
  };
}

export { useBuildSender };
export type { BuildLinkSender };
