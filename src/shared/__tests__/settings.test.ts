import { describe, expect, it } from 'vitest';
import { getShortcutSummary, findShortcutConflicts, getConflictingActions } from '../settings';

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
    expect(getConflictingActions(bindings, 'leftIncrement')).toEqual(['rightIncrement']);
    expect(getConflictingActions(bindings, 'rightDecrement')).toEqual([]);
    expect(getConflictingActions(bindings, 'openReport')).toEqual([]);
  });

  it('summarizes configured, registered, and failed shortcuts', () => {
    const summary = getShortcutSummary(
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
