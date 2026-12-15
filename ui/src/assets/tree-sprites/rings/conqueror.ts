import type { Game } from "../../../backend/types";

/** Conqueror name to conqueror type, as upstream `ModParser.lua` `conquerorList` has them. */
type ConquerorTypes = Readonly<Record<string, string>>;

const POE1_CONQUERORS: ConquerorTypes = {
  ahuana: "vaal",
  akoya: "karui",
  amanamu: "abyss_ghastly",
  asenath: "maraketh",
  avarius: "templar",
  balbala: "maraketh",
  cadiro: "eternal",
  caspiro: "eternal",
  chitus: "eternal",
  deshret: "maraketh",
  dominus: "templar",
  doryani: "vaal",
  kaom: "karui",
  kiloava: "karui",
  kurgal: "abyss_hypnotic",
  maxarius: "templar",
  mazcotl: "vaal",
  medved: "kalguur",
  nasima: "maraketh",
  rakiata: "karui",
  tecrod: "abyss_murderous",
  uhtred: "kalguur",
  ulaman: "abyss_searching",
  venarius: "templar",
  victario: "eternal",
  vorana: "kalguur",
  xibaqua: "vaal",
  zerphi: "vaal",
  zorath: "abyss_special",
};

const POE2_CONQUERORS: ConquerorTypes = {
  amanamu: "abyss",
  kulemak: "abyss",
  kurgal: "abyss",
  medved: "kalguur",
  olroth: "kalguur",
  tecrod: "abyss",
  ulaman: "abyss",
  vorana: "kalguur",
};

/** The upstream timeless jewel lines that name the conqueror. */
const POE1_LINES: readonly RegExp[] = [
  /^bathed in the blood of \d+ sacrificed in the name of (?<name>.+)$/u,
  /^carved to glorify \d+ new faithful converted by high templar (?<name>.+)$/u,
  /^commanded leadership over \d+ warriors under (?<name>.+)$/u,
  /^commissioned \d+ coins to commemorate (?<name>.+)$/u,
  /^denoted service of \d+ dekhara in the akhara of (?<name>.+)$/u,
  /^remembrancing \d+ songworthy deeds by the line of (?<name>.+)$/u,
  /^subjugating \d+ souls in the thrall of (?<name>.+)$/u,
  /^binding \d+ souls to phylacteries to sustain (?<name>.+)$/u,
];

const POE2_LINES: readonly RegExp[] = [
  /^remembrancing \d+ songworthy deeds by the line of (?<name>.+)$/u,
  /^glorifying the defilement of \d+ souls in tribute to (?<name>.+)$/u,
];

const GAME_CONQUERORS: Readonly<
  Record<Game, { readonly lines: readonly RegExp[]; readonly types: ConquerorTypes }>
> = {
  poe1: { lines: POE1_LINES, types: POE1_CONQUERORS },
  poe2: { lines: POE2_LINES, types: POE2_CONQUERORS },
};

/**
 * The type of the conqueror of the timeless jewel in `text`, such as `kalguur`, as upstream
 * `jewelData.conqueredBy.conqueror.type`. Undefined for a jewel without a known conqueror.
 */
function conquerorType(game: Game, text: string): string | undefined {
  const { lines, types } = GAME_CONQUERORS[game];
  for (const raw of text.split(/\r?\n/u)) {
    const line = raw.trim().toLowerCase();
    for (const pattern of lines) {
      const name = pattern.exec(line)?.groups?.["name"];
      if (name !== undefined) {
        return types[name];
      }
    }
  }
  return undefined;
}

export { conquerorType };
