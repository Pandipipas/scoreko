export type BracketSideValue = '' | 'Winners' | 'Losers';

export const TWITTER_HANDLE_MAX_LENGTH = 15;

const BRACKET_STAGE_VALUES = [
  'Pools',
  'Round 1',
  'Round 2',
  'Round 3',
  'Round 4',
  'Round 5',
  'Round 6',
  'Quarter-Finals',
  'Quarter-Final',
  'Semi-Finals',
  'Semi-Final',
  'Final',
  'Grand Final',
  'Grand Final Reset',
] as const;

export interface ParsedBracketRound {
  bracketSide: BracketSideValue;
  stage: string;
  customText: string;
}

const BRACKET_SIDES: Exclude<BracketSideValue, ''>[] = ['Winners', 'Losers'];

export const parseBracketRound = (rawRound: string | null | undefined): ParsedBracketRound => {
  const round = (rawRound ?? '').trim();
  if (!round) {
    return { bracketSide: '', stage: '', customText: '' };
  }

  for (const side of BRACKET_SIDES) {
    const prefix = `${side} `;
    if (round.startsWith(prefix)) {
      const remainder = round.slice(prefix.length);
      if ((BRACKET_STAGE_VALUES as readonly string[]).includes(remainder)) {
        return { bracketSide: side, stage: remainder, customText: '' };
      }
    }
  }

  if ((BRACKET_STAGE_VALUES as readonly string[]).includes(round)) {
    return { bracketSide: '', stage: round, customText: '' };
  }

  return { bracketSide: '', stage: '', customText: round };
};

export const composeBracketRound = (
  bracketSide: string,
  stage: string,
  customText: string,
): string => {
  const trimmedCustom = customText.trim();
  if (trimmedCustom) {
    return trimmedCustom;
  }

  const trimmedStage = stage.trim();
  const trimmedSide = bracketSide.trim();
  if (!trimmedStage) {
    return trimmedSide;
  }

  return trimmedSide ? `${trimmedSide} ${trimmedStage}` : trimmedStage;
};

export const sanitizeTwitterHandle = (
  raw: string | number | null | undefined,
  maxLength: number = TWITTER_HANDLE_MAX_LENGTH,
): string => {
  if (raw === null || raw === undefined) return '';
  const cleaned = String(raw).trim().replace(/^@+/, '');
  return cleaned.slice(0, Math.max(0, maxLength));
};
