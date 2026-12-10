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
  nextRecommendedStepId: SetupStepId | null;
}

export const computeSetupChecklistState = (input: SetupChecklistInput): SetupChecklistState => {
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
    nextRecommendedStepId: nextStep ? nextStep.id : null,
  };
};

export interface CommandPaletteItem {
  id: string;
  label: string;
  subtitle?: string;
  keywords?: string[];
  category: 'navigation' | 'scoreboard' | 'tournament' | 'help';
  icon: string;
  shortcut?: string;
  action: () => void;
}

export const filterCommandPaletteItems = (
  items: CommandPaletteItem[],
  query: string,
): CommandPaletteItem[] => {
  const trimmed = query.trim().toLowerCase();
  if (!trimmed) {
    return items;
  }

  const tokens = trimmed.split(/\s+/).filter(Boolean);
  return items.filter((item) => {
    const haystack = [item.label, item.subtitle ?? '', ...(item.keywords ?? [])]
      .join(' ')
      .toLowerCase();
    return tokens.every((token) => haystack.includes(token));
  });
};
