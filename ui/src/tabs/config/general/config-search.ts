// Zero counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  BOSS_INPUT,
  ENEMY_LEVEL_INPUT,
  OPTION_GROUPS,
  POE2_QUEST_CHOICES,
  POE2_QUEST_OPTIONS,
  matchesConfigQuery,
  optionsFor,
} from "../config-options";
import type { ConfigOption, QuestChoiceOption, QuestOption } from "../config-options";
import type { ConfigView, Game } from "../../../backend/types";

/** Search terms of the sections that are not lists of options. */
const ENEMY_TERMS = [
  "Enemy preset",
  "Enemy boss tier",
  "Enemy level",
  BOSS_INPUT,
  ENEMY_LEVEL_INPUT,
];
const CHARACTER_TERMS = [
  "Bandit quest",
  "Pantheon",
  "Major God",
  "Minor God",
  "pantheonMajorGod",
  "pantheonMinorGod",
];
const CUSTOM_MOD_TERMS = ["Custom modifiers", "customMods"];
/** The legend of the PoE 2 quest section. A match shows all quests. */
const QUESTS_LEGEND = "Campaign quests";

interface OptionGroup {
  readonly title: string;
  readonly entries: readonly ConfigOption[];
}

interface VisibleQuests {
  readonly rewards: readonly QuestOption[];
  readonly choices: readonly QuestChoiceOption[];
}

/** The sections of the Config tab that match the search query. */
interface ConfigSearchMatches {
  readonly enemy: boolean;
  readonly character: boolean;
  readonly customMods: boolean;
  /** Whether any section or option matches. */
  readonly any: boolean;
}

/** The option groups of a game with the options that match the search query. */
function visibleGroups(game: Game, query: string): readonly OptionGroup[] {
  const options = optionsFor(game).filter((option) =>
    matchesConfigQuery(query, option.label, option.name, option.group),
  );
  return OPTION_GROUPS.map((title) => ({
    entries: options.filter((option) => option.group === title),
    title,
  })).filter((group) => group.entries.length > 0);
}

/** The PoE 2 quests that match the search query. */
function visibleQuests(query: string): VisibleQuests {
  const all = matchesConfigQuery(query, QUESTS_LEGEND);
  return {
    choices: POE2_QUEST_CHOICES.filter(
      (quest) => all || matchesConfigQuery(query, quest.label, quest.name, ...quest.choices),
    ),
    rewards: POE2_QUEST_OPTIONS.filter(
      (quest) => all || matchesConfigQuery(query, quest.label, quest.name),
    ),
  };
}

/** General config inputs, without a dedicated control, that match the search query. */
function visibleGeneralInputs(
  config: readonly ConfigView[],
  dedicated: ReadonlySet<string>,
  query: string,
): readonly ConfigView[] {
  return config.filter(
    (input) => !dedicated.has(input.name) && matchesConfigQuery(query, input.name, input.value),
  );
}

/** Which sections of the Config tab match the search query. */
function configSearchMatches(
  game: Game,
  query: string,
  generalInputs: readonly ConfigView[],
): ConfigSearchMatches {
  const enemy = matchesConfigQuery(query, ...ENEMY_TERMS);
  const character = game === "poe1" && matchesConfigQuery(query, ...CHARACTER_TERMS);
  const customMods = matchesConfigQuery(query, ...CUSTOM_MOD_TERMS);
  const quests = visibleQuests(query);
  const anyQuest = game === "poe2" && quests.rewards.length + quests.choices.length > 0;
  const anyOption = visibleGroups(game, query).length > 0 || anyQuest || generalInputs.length > 0;
  return { any: anyOption || enemy || character || customMods, character, customMods, enemy };
}

export { configSearchMatches, visibleGeneralInputs, visibleGroups, visibleQuests };
export type { ConfigSearchMatches };
