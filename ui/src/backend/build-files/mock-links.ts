// Links in the in-memory backend. It has one build site, downloads nothing, and opens no browser.
// A `?open=pob://pobbin/<id>` query of the page stands for a link that opened the app.
/* oxlint-disable typescript/require-await */

import type { BuildFileCommands } from "../types";

type BuildLinkMocks = Pick<
  BuildFileCommands,
  "downloadBuildLink" | "findBuildLink" | "openExternalUrl" | "takeOpenedLinks"
>;

const POE_NINJA = "https://poe.ninja/";

const SITE_LINK = /^(?:https:\/\/pobb\.in|pob2?:\/\/pobbin)\/(?<id>\w+)$/iu;

/** The query of the page. Node tests have no page. */
function pageQuery(): string {
  if (typeof location === "undefined") {
    return "";
  }
  return location.search;
}

/** The links of the `open` query of the page, which the app takes once. */
function pageLinks(): () => readonly string[] {
  let links: readonly string[] = new URLSearchParams(pageQuery()).getAll("open");
  return () => {
    const taken = links;
    links = [];
    return taken;
  };
}
const UNSUPPORTED = "invalid input: this is not a link to a build on a supported site (pobb.in)";

function createMockLinkCommands(): BuildLinkMocks {
  const takeLinks = pageLinks();
  return {
    downloadBuildLink: async (input) => {
      const id = SITE_LINK.exec(input.trim())?.groups?.["id"];
      if (id === undefined) {
        throw new Error(UNSUPPORTED);
      }
      if (id === "missing") {
        throw new Error("pobb.in: the site does not have this build");
      }
      return '<PathOfBuilding><Build level="90"/></PathOfBuilding>';
    },
    findBuildLink: async (input) => {
      const id = SITE_LINK.exec(input.trim())?.groups?.["id"];
      if (id === undefined) {
        throw new Error(UNSUPPORTED);
      }
      return { link: `https://pobb.in/${id}`, site: "pobb.in", url: `https://pobb.in/pob/${id}` };
    },
    openExternalUrl: async (url) => {
      if (!url.startsWith(POE_NINJA)) {
        throw new Error(`the app opens only ${POE_NINJA} links, not ${url}`);
      }
    },
    takeOpenedLinks: async () => takeLinks(),
  };
}

export { createMockLinkCommands };
