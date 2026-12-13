export type SetupStepId = 'packs' | 'obs' | 'integrations' | 'tournament';

export interface SetupChecklistInput {
  installedPacksCount: number;
  obsConfigured: boolean;
  hasApiConnection: boolean;
  hasPinnedTournament: boolean;
}

export interface SetupChecklistStep {
  id: SetupStepId;
  completed: boolean;
  to: string;
  icon: string;
}

export interface SetupChecklistState {
  steps: SetupChecklistStep[];
  completedCount: number;
  totalCount: number;
  isAllReady: boolean;
  nextStepId: SetupStepId | null;
}

export const buildSetupChecklist = (input: SetupChecklistInput): SetupChecklistState => {
  const steps: SetupChecklistStep[] = [
    {
      id: 'packs',
      completed: input.installedPacksCount > 0,
      to: '/packs',
      icon: 'sports_esports',
    },
    {
      id: 'obs',
      completed: input.obsConfigured,
      to: '/graphics',
      icon: 'collections',
    },
    {
      id: 'integrations',
      completed: input.hasApiConnection,
      to: '/settings#integrations',
      icon: 'hub',
    },
    {
      id: 'tournament',
      completed: input.hasPinnedTournament,
      to: '/tournament',
      icon: 'account_tree',
    },
  ];

  const completedCount = steps.filter((step) => step.completed).length;
  const totalCount = steps.length;
  const nextStep = steps.find((step) => !step.completed) ?? null;

  return {
    steps,
    completedCount,
    totalCount,
    isAllReady: completedCount === totalCount,
    nextStepId: nextStep ? nextStep.id : null,
  };
};
