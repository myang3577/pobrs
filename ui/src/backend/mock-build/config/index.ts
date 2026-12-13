// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, ConfigValue, CustomModBlockView } from "../../types";
import { upsertBy } from "../items";

function setConfig(build: BuildView, name: string, value: ConfigValue): BuildView {
  const trimmed = name.trim();
  if (trimmed === "") {
    throw new Error("config name is empty");
  }
  if (value.type === "text" && trimmed === "customMods") {
    throw new Error("edit custom modifiers through custom modifier blocks");
  }
  if (value.type === "number" && !Number.isFinite(value.value)) {
    throw new Error(`config value '${name}' must be a finite number`);
  }
  const entry = { kind: value.type, name, value: String(value.value) };
  return { ...build, config: upsertBy(build.config, (item) => item.name === name, entry) };
}

function removeConfig(build: BuildView, name: string): BuildView {
  const trimmed = name.trim();
  if (trimmed === "") {
    throw new Error("config name is empty");
  }
  return { ...build, config: build.config.filter((item) => item.name !== trimmed) };
}

function setCustomModBlocks(build: BuildView, blocks: readonly CustomModBlockView[]): BuildView {
  return {
    ...build,
    config: build.config.filter((item) => item.name !== "customMods"),
    custom_mod_blocks: blocks.map((block) => ({
      enabled: block.enabled,
      text: block.text,
      title: block.title,
    })),
  };
}

export { removeConfig, setConfig, setCustomModBlocks };
export { editParty, emptyParty } from "./party";
export { mockVisibleOptions } from "./options";
export { DEFAULT_VIEW_STATE } from "../../build-files/view-state";
