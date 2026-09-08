/*
 * Where a rival's portrait lives, and what its personality means.
 *
 * The portraits themselves are raster assets that are not in this repository -
 * docs/art-prompts.md holds the eight prompts. This module is the contract
 * between those files and the UI: drop `nordwind-express.webp` in
 * `app/public/art/portraits/` and it appears. No code change, no registry to
 * update, no list to keep in step with content/competitors.json.
 *
 * The descriptions are here because the competition screen is the first and
 * only place the player is told what a rival's personality actually does.
 * Until now `sim-ai` had four personalities that changed how every rival
 * priced, expanded and gave up, and the UI showed the enum name.
 */

/** Filename-safe form of an airline name. */
export function slug(name: string): string {
  return (
    name
      .trim()
      .toLowerCase()
      // German airline names carry umlauts; transliterate rather than strip,
      // so "Lufttransäl" is `lufttransael`, not `lufttransl`.
      .replace(/ä/g, 'ae')
      .replace(/ö/g, 'oe')
      .replace(/ü/g, 'ue')
      .replace(/ß/g, 'ss')
      .normalize('NFD')
      .replace(/[̀-ͯ]/g, '') // strip combining marks
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '')
  );
}

/** Where a painted portrait would be, if one has been dropped in. */
export function portraitPath(name: string): string {
  return `/art/portraits/${slug(name)}.webp`;
}

export interface PersonalityProfile {
  label: string;
  /** What this rival does, in terms the player can act on. */
  summary: string;
  /** How it prices against the market. */
  pricing: string;
}

/* Keyed by the `personality` string in CompetitorView, which is
 * `sim_ai::Personality::label()`. An unknown key falls back rather than
 * throwing - a new personality in the core should read as "unknown", not
 * break the screen. */
const PROFILES: Record<string, PersonalityProfile> = {
  LowCost: {
    label: 'Billigflieger',
    summary:
      'Nimmt jede Strecke, die knapp über den Kosten liegt, und hält sie lange durch. Ein Preiskampf gegen diesen Gegner wird teuer, bevor er ihn aufgibt.',
    pricing: 'Deutlich unter Marktpreis',
  },
  Premium: {
    label: 'Premium',
    summary:
      'Fliegt wenige, dicke Strecken und verlangt Aufpreis. Lässt Nachfrage liegen, die ihm zu billig ist — genau dort ist Platz für ein günstigeres Angebot.',
    pricing: 'Deutlich über Marktpreis',
  },
  RegionalIncumbent: {
    label: 'Platzhirsch',
    summary:
      'Verteidigt sein Heimatgebiet und wächst kaum darüber hinaus. Weit weg von seiner Basis ist er harmlos, davor sitzt er fest.',
    pricing: 'Etwas über Marktpreis',
  },
  Expansionist: {
    label: 'Expandierer',
    summary:
      'Eröffnet ständig neue Strecken und tauscht schwache gegen bessere. Rechnet knapp und geht bei einem Rückschlag schneller wieder raus als die anderen.',
    pricing: 'Nahe am Marktpreis',
  },
};

const UNKNOWN: PersonalityProfile = {
  label: 'Unbekannt',
  summary: 'Über die Strategie dieser Gesellschaft ist nichts bekannt.',
  pricing: '—',
};

export function profileFor(personality: string): PersonalityProfile {
  return PROFILES[personality] ?? UNKNOWN;
}

/** The personality keys this module describes, for the completeness test. */
export const DESCRIBED_PERSONALITIES = Object.keys(PROFILES);
