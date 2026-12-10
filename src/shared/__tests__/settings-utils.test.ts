import { describe, expect, it } from 'vitest';
import {
  countShortcutSummary,
  findShortcutConflicts,
  getConflictingPeers,
} from '../settings-utils';

describe('settings utilities', () => {
  it('detects shortcut conflicts and peers while ignoring empty bindings', () => {
    const bindings = {
      leftIncrement: 'Q',
      leftDecrement: 'A',
      rightIncrement: 'Q',
      rightDecrement: '',
      swapSides: '',
      resetScores: 'Shift+R',
      clearScoreboard: 'Shift+R',
      openReport: 'Shift+G',
    };

    expect(Array.from(findShortcutConflicts(bindings)).sort()).toEqual([
      'clearScoreboard',
      'leftIncrement',
      'resetScores',
      'rightIncrement',
    ]);
    expect(getConflictingPeers(bindings, 'leftIncrement')).toEqual(['rightIncrement']);
    expect(getConflictingPeers(bindings, 'rightDecrement')).toEqual([]);
    expect(getConflictingPeers(bindings, 'openReport')).toEqual([]);
  });

  it('summarizes configured, registered, and failed shortcuts', () => {
    const summary = countShortcutSummary(
      {
        leftIncrement: 'Alt+1',
        leftDecrement: 'Alt+Q',
        rightIncrement: 'Alt+2',
        rightDecrement: '',
      },
      {
        registered: ['leftIncrement', 'leftDecrement'],
        errors: { rightIncrement: 'Already registered' },
      },
    );

    expect(summary).toEqual({ configured: 3, registered: 2, failed: 1 });
  });
});
