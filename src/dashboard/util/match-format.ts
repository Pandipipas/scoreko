import type { BracketSet } from '@/types';
import type { ReportScoreValue } from '../composables/useMatchCoverage';

export type MatchFormatPreference = 'auto' | 'bo3' | 'bo5' | 'bo9' | 'bo13' | 'bo19';
export type MatchBestOf = 3 | 5 | 9 | 13 | 19;
export type MatchTargetWins = 2 | 3 | 5 | 7 | 10;

export interface MatchFormatPreset {
  preference: Exclude<MatchFormatPreference, 'auto'>;
  bestOf: MatchBestOf;
  targetWins: MatchTargetWins;
}

export const MATCH_FORMAT_PRESETS: readonly MatchFormatPreset[] = [
  { preference: 'bo3', bestOf: 3, targetWins: 2 },
  { preference: 'bo5', bestOf: 5, targetWins: 3 },
  { preference: 'bo9', bestOf: 9, targetWins: 5 },
  { preference: 'bo13', bestOf: 13, targetWins: 7 },
  { preference: 'bo19', bestOf: 19, targetWins: 10 },
];

export interface ResolvedMatchFormat {
  bestOf: MatchBestOf;
  targetWins: MatchTargetWins;
  isGrandFinal: boolean;
  isGrandFinalReset: boolean;
  isTopCutFinal: boolean;
  source: 'manual' | 'bracket_rule' | 'default';
}

export interface IncompleteScoreWarning {
  expectedBestOf: MatchBestOf;
  targetWins: MatchTargetWins;
  reportedScore: string;
}

export function detectGrandFinalStage(roundText?: string | null): {
  isGrandFinal: boolean;
  isGrandFinalReset: boolean;
} {
  const normalized = (roundText ?? '').trim().toLowerCase();
  if (!normalized) {
    return { isGrandFinal: false, isGrandFinalReset: false };
  }

  const isGrandFinalReset =
    normalized.includes('grand final reset') || normalized.includes('grand finals reset');

  const isGrandFinal = isGrandFinalReset || normalized.startsWith('grand final');

  return { isGrandFinal, isGrandFinalReset };
}

export function isTopFinalsRound(roundText?: string | null): boolean {
  const normalized = (roundText ?? '').trim().toLowerCase();
  if (!normalized) return false;

  if (detectGrandFinalStage(normalized).isGrandFinal) return true;

  return (
    normalized === 'winners final' ||
    normalized === 'winners finals' ||
    normalized === 'losers final' ||
    normalized === 'losers finals' ||
    normalized === 'final' ||
    normalized === 'finals'
  );
}

export function resolveMatchFormat(
  match:
    | Pick<BracketSet, 'fullRoundText' | 'identifier'>
    | { fullRoundText?: string | null }
    | null
    | undefined,
  preference: MatchFormatPreference = 'auto',
): ResolvedMatchFormat {
  const roundText = match?.fullRoundText ?? '';
  const { isGrandFinal, isGrandFinalReset } = detectGrandFinalStage(roundText);
  const isTopCutFinal = isTopFinalsRound(roundText);

  const manualPreset =
    preference !== 'auto'
      ? MATCH_FORMAT_PRESETS.find((preset) => preset.preference === preference)
      : undefined;

  const bestOf: MatchBestOf = manualPreset ? manualPreset.bestOf : isTopCutFinal ? 5 : 3;
  const targetWins: MatchTargetWins = manualPreset
    ? manualPreset.targetWins
    : isTopCutFinal
      ? 3
      : 2;
  const source: ResolvedMatchFormat['source'] = manualPreset
    ? 'manual'
    : isTopCutFinal
      ? 'bracket_rule'
      : 'default';

  return {
    bestOf,
    targetWins,
    isGrandFinal,
    isGrandFinalReset,
    isTopCutFinal,
    source,
  };
}

export function getIncompleteScoreWarning(
  p1Score: ReportScoreValue,
  p2Score: ReportScoreValue,
  format: Pick<ResolvedMatchFormat, 'bestOf' | 'targetWins'>,
): IncompleteScoreWarning | null {
  if (typeof p1Score !== 'number' || typeof p2Score !== 'number' || p1Score === p2Score) {
    return null;
  }

  const maxScore = Math.max(p1Score, p2Score);
  if (maxScore > 0 && maxScore < format.targetWins) {
    return {
      expectedBestOf: format.bestOf,
      targetWins: format.targetWins,
      reportedScore: `${p1Score}-${p2Score}`,
    };
  }

  return null;
}
