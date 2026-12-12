// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BuildFileCommands, BuildLink } from "../../backend/types";
import { useEffect, useRef, useState } from "react";
import { BuildLinkModal } from "./BuildLinkModal";
import type { JSX } from "react";
import { Modal } from "../../header/modals/Modal";
import { errorMessage } from "../../backend/ipc";

type LinkCommands = Pick<
  BuildFileCommands,
  "downloadBuildLink" | "findBuildLink" | "takeOpenedLinks"
>;

interface OpenedLinkImportProps {
  readonly links: LinkCommands;
  /** Imports a downloaded build to a new build. `importLink` is the page of the build. */
  readonly onImport: (code: string, importLink: string) => void;
}

/** A protocol link and its build site link. */
interface OpenedLink {
  readonly uri: string;
  readonly link: BuildLink;
}

const LAST = -1;

type OpenedState = { readonly error: string } | { readonly opened: OpenedLink } | undefined;

/** Reads the last waiting protocol link when the app starts and each time its window gets focus. */
function useOpenedLink(links: LinkCommands): readonly [OpenedState, () => void] {
  const [state, setState] = useState<OpenedState>();
  const linksRef = useRef(links);
  useEffect(() => {
    linksRef.current = links;
  });
  useEffect(() => {
    let mounted = true;
    async function take(): Promise<void> {
      const uris = await linksRef.current.takeOpenedLinks();
      // As upstream, which reads one link at start, the newest link wins.
      const uri = uris.at(LAST);
      if (uri === undefined) {
        return;
      }
      try {
        const link = await linksRef.current.findBuildLink(uri);
        if (mounted && link !== undefined) {
          setState({ opened: { link, uri } });
        }
      } catch (error_) {
        if (mounted) {
          setState({ error: errorMessage(error_) });
        }
      }
    }
    function onFocus(): void {
      void take();
    }
    void take();
    globalThis.addEventListener("focus", onFocus);
    return (): void => {
      mounted = false;
      globalThis.removeEventListener("focus", onFocus);
    };
  }, []);
  return [
    state,
    () => {
      setState(undefined);
    },
  ];
}

/**
 * Imports the build of a `pob:` or `pob2:` link that a build site sent to the app, as upstream
 * `Main.lua` does at start. Like a pasted link, the download waits for the confirmation.
 */
function OpenedLinkImport({ links, onImport }: OpenedLinkImportProps): JSX.Element | undefined {
  const [state, close] = useOpenedLink(links);
  if (state === undefined) {
    return undefined;
  }
  if ("error" in state) {
    return (
      <Modal title="Open build link" onClose={close}>
        <p role="alert" className="banner error">
          {state.error}
        </p>
      </Modal>
    );
  }
  const { uri, link } = state.opened;
  return (
    <BuildLinkModal
      link={link}
      onDownload={async () => links.downloadBuildLink(uri)}
      onDownloaded={(code) => {
        close();
        onImport(code, link.link);
      }}
      onClose={close}
    />
  );
}

export { OpenedLinkImport };
