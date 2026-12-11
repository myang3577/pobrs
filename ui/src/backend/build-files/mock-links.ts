// Links to build sites in the in-memory backend. It has one site and downloads nothing.
/* oxlint-disable typescript/require-await */

import type { BuildFileCommands } from "../types";

type BuildLinkMocks = Pick<BuildFileCommands, "downloadBuildLink" | "findBuildLink">;

const SITE_LINK = /^https:\/\/pobb\.in\/(?<id>\w+)$/iu;
const UNSUPPORTED = "invalid input: this is not a link to a build on a supported site (pobb.in)";

function createMockLinkCommands(): BuildLinkMocks {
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
      return { site: "pobb.in", url: `https://pobb.in/pob/${id}` };
    },
  };
}

export { createMockLinkCommands };
export type { BuildLinkMocks };
