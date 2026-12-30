import type { t } from '../i18n';

export type TourId = 'dashboard' | 'tournament' | 'graphics' | 'packs' | 'players';

export type TourPlacement = 'top' | 'bottom' | 'left' | 'right' | 'center';

export type TourArrowSide = 'top' | 'bottom' | 'left' | 'right' | 'none';

export type TourTranslationKey = Parameters<typeof t>[0];

export interface TourStepDefinition {
  id: string;
  selector?: string;
  icon: string;
  titleKey: TourTranslationKey;
  descKey: TourTranslationKey;
  preferredPlacement: TourPlacement;
  requiresSidebar?: boolean;
}

export interface TourRect {
  top: number;
  left: number;
  width: number;
  height: number;
}

export interface TourSize {
  width: number;
  height: number;
}

export interface TourPopoverPosition {
  top: number;
  left: number;
  placement: TourPlacement;
  arrowSide: TourArrowSide;
  arrowOffset: number;
}

export const ALL_TOUR_IDS: readonly TourId[] = [
  'dashboard',
  'tournament',
  'graphics',
  'packs',
  'players',
] as const;

export const TOUR_DEFINITIONS: Record<TourId, readonly TourStepDefinition[]> = {
  dashboard: [
    {
      id: 'dashboard-welcome',
      icon: 'waving_hand',
      titleKey: 'tourDashboardWelcomeTitle',
      descKey: 'tourDashboardWelcomeDesc',
      preferredPlacement: 'center',
    },
    {
      id: 'dashboard-banner',
      selector: '[data-tour="scoreboard-banner"]',
      icon: 'live_tv',
      titleKey: 'tourDashboardBannerTitle',
      descKey: 'tourDashboardBannerDesc',
      preferredPlacement: 'bottom',
    },
    {
      id: 'dashboard-players',
      selector: '[data-tour="scoreboard-players"]',
      icon: 'person',
      titleKey: 'tourDashboardPlayersTitle',
      descKey: 'tourDashboardPlayersDesc',
      preferredPlacement: 'bottom',
    },
    {
      id: 'dashboard-center',
      selector: '[data-tour="scoreboard-center"]',
      icon: 'scoreboard',
      titleKey: 'tourDashboardCenterTitle',
      descKey: 'tourDashboardCenterDesc',
      preferredPlacement: 'bottom',
    },
    {
      id: 'dashboard-commentary',
      selector: '[data-tour="scoreboard-commentary"]',
      icon: 'mic',
      titleKey: 'tourDashboardCommentaryTitle',
      descKey: 'tourDashboardCommentaryDesc',
      preferredPlacement: 'top',
    },
    {
      id: 'dashboard-bracket',
      selector: '[data-tour="scoreboard-bracket"]',
      icon: 'emoji_events',
      titleKey: 'tourDashboardBracketTitle',
      descKey: 'tourDashboardBracketDesc',
      preferredPlacement: 'top',
    },
    {
      id: 'dashboard-quick-matches',
      selector: '[data-tour="scoreboard-quick-matches"]',
      icon: 'bolt',
      titleKey: 'tourDashboardQuickMatchesTitle',
      descKey: 'tourDashboardQuickMatchesDesc',
      preferredPlacement: 'top',
    },
    {
      id: 'dashboard-nav-sections',
      selector: '[data-tour="sidebar-sections"]',
      icon: 'explore',
      titleKey: 'tourDashboardNavSectionsTitle',
      descKey: 'tourDashboardNavSectionsDesc',
      preferredPlacement: 'right',
      requiresSidebar: true,
    },
    {
      id: 'dashboard-nav-tools',
      selector: '[data-tour="sidebar-tools"]',
      icon: 'tune',
      titleKey: 'tourDashboardNavToolsTitle',
      descKey: 'tourDashboardNavToolsDesc',
      preferredPlacement: 'right',
      requiresSidebar: true,
    },
  ],
  tournament: [
    {
      id: 'tournament-header',
      selector: '[data-tour="tournament-header-actions"]',
      icon: 'tune',
      titleKey: 'tourTournamentHeaderTitle',
      descKey: 'tourTournamentHeaderDesc',
      preferredPlacement: 'bottom',
    },
    {
      id: 'tournament-tabs',
      selector: '[data-tour="tournament-tabs"]',
      icon: 'tab',
      titleKey: 'tourTournamentTabsTitle',
      descKey: 'tourTournamentTabsDesc',
      preferredPlacement: 'bottom',
    },
    {
      id: 'tournament-context',
      selector: '[data-tour="tournament-context"]',
      icon: 'emoji_events',
      titleKey: 'tourTournamentContextTitle',
      descKey: 'tourTournamentContextDesc',
      preferredPlacement: 'bottom',
    },
    {
      id: 'tournament-filters',
      selector: '[data-tour="tournament-filters"]',
      icon: 'filter_list',
      titleKey: 'tourTournamentFiltersTitle',
      descKey: 'tourTournamentFiltersDesc',
      preferredPlacement: 'bottom',
    },
  ],
  graphics: [
    {
      id: 'graphics-toolbar',
      selector: '[data-tour="graphics-toolbar"]',
      icon: 'science',
      titleKey: 'tourGraphicsToolbarTitle',
      descKey: 'tourGraphicsToolbarDesc',
      preferredPlacement: 'bottom',
    },
    {
      id: 'graphics-scoreboard',
      selector: '[data-tour="graphics-card-scoreboard"]',
      icon: 'scoreboard',
      titleKey: 'tourGraphicsScoreboardTitle',
      descKey: 'tourGraphicsScoreboardDesc',
      preferredPlacement: 'bottom',
    },
    {
      id: 'graphics-commentary',
      selector: '[data-tour="graphics-card-commentary"]',
      icon: 'mic',
      titleKey: 'tourGraphicsCommentaryTitle',
      descKey: 'tourGraphicsCommentaryDesc',
      preferredPlacement: 'bottom',
    },
  ],
  packs: [
    {
      id: 'packs-summary',
      selector: '[data-tour="packs-command-bar"]',
      icon: 'inventory_2',
      titleKey: 'tourPacksSummaryTitle',
      descKey: 'tourPacksSummaryDesc',
      preferredPlacement: 'bottom',
    },
    {
      id: 'packs-catalog',
      selector: '[data-tour="packs-catalog"]',
      icon: 'sports_esports',
      titleKey: 'tourPacksCatalogTitle',
      descKey: 'tourPacksCatalogDesc',
      preferredPlacement: 'right',
    },
    {
      id: 'packs-detail',
      selector: '[data-tour="packs-detail"]',
      icon: 'collections',
      titleKey: 'tourPacksDetailTitle',
      descKey: 'tourPacksDetailDesc',
      preferredPlacement: 'left',
    },
  ],
  players: [
    {
      id: 'players-summary',
      selector: '[data-tour="players-summary"]',
      icon: 'groups',
      titleKey: 'tourPlayersSummaryTitle',
      descKey: 'tourPlayersSummaryDesc',
      preferredPlacement: 'bottom',
    },
    {
      id: 'players-toolbar',
      selector: '[data-tour="players-toolbar"]',
      icon: 'person_add',
      titleKey: 'tourPlayersToolbarTitle',
      descKey: 'tourPlayersToolbarDesc',
      preferredPlacement: 'bottom',
    },
    {
      id: 'players-table',
      selector: '[data-tour="players-table"]',
      icon: 'table_rows',
      titleKey: 'tourPlayersTableTitle',
      descKey: 'tourPlayersTableDesc',
      preferredPlacement: 'top',
    },
  ],
};

export const isTourId = (value: unknown): value is TourId =>
  typeof value === 'string' && (ALL_TOUR_IDS as readonly string[]).includes(value);

export const getTourIdForRoute = (path: string): TourId | null => {
  if (path === '/' || path === '') return 'dashboard';
  if (path === '/tournament' || path.startsWith('/tournament/')) return 'tournament';
  if (path === '/graphics' || path.startsWith('/graphics/')) return 'graphics';
  if (path === '/packs' || path.startsWith('/packs/')) return 'packs';
  if (path === '/players' || path.startsWith('/players/')) return 'players';
  return null;
};

const VIEWPORT_MARGIN = 16;
const POPOVER_GAP = 16;
const ARROW_EDGE_INSET = 22;

const clamp = (value: number, min: number, max: number): number => {
  if (max < min) return min;
  return Math.min(Math.max(value, min), max);
};

const placementFallbackOrder = (
  preferred: Exclude<TourPlacement, 'center'>,
): Exclude<TourPlacement, 'center'>[] => {
  switch (preferred) {
    case 'bottom':
      return ['bottom', 'top', 'right', 'left'];
    case 'top':
      return ['top', 'bottom', 'right', 'left'];
    case 'right':
      return ['right', 'left', 'bottom', 'top'];
    case 'left':
      return ['left', 'right', 'bottom', 'top'];
  }
};

export const computeTourPopoverPosition = (
  targetRect: TourRect | null,
  popoverSize: TourSize,
  viewport: TourSize,
  preferredPlacement: TourPlacement = 'bottom',
): TourPopoverPosition => {
  const maxLeft = Math.max(VIEWPORT_MARGIN, viewport.width - popoverSize.width - VIEWPORT_MARGIN);
  const maxTop = Math.max(VIEWPORT_MARGIN, viewport.height - popoverSize.height - VIEWPORT_MARGIN);

  if (!targetRect || preferredPlacement === 'center') {
    return {
      top: clamp((viewport.height - popoverSize.height) / 2, VIEWPORT_MARGIN, maxTop),
      left: clamp((viewport.width - popoverSize.width) / 2, VIEWPORT_MARGIN, maxLeft),
      placement: 'center',
      arrowSide: 'none',
      arrowOffset: 0,
    };
  }

  const targetBottom = targetRect.top + targetRect.height;
  const targetRight = targetRect.left + targetRect.width;
  const targetCenterX = targetRect.left + targetRect.width / 2;
  const targetCenterY = targetRect.top + targetRect.height / 2;

  const fitsSide = (side: Exclude<TourPlacement, 'center'>): boolean => {
    switch (side) {
      case 'bottom':
        return targetBottom + POPOVER_GAP + popoverSize.height <= viewport.height - VIEWPORT_MARGIN;
      case 'top':
        return targetRect.top - POPOVER_GAP - popoverSize.height >= VIEWPORT_MARGIN;
      case 'right':
        return targetRight + POPOVER_GAP + popoverSize.width <= viewport.width - VIEWPORT_MARGIN;
      case 'left':
        return targetRect.left - POPOVER_GAP - popoverSize.width >= VIEWPORT_MARGIN;
    }
  };

  const candidates = placementFallbackOrder(preferredPlacement);
  const chosen = candidates.find(fitsSide) ?? preferredPlacement;

  if (chosen === 'bottom' || chosen === 'top') {
    const rawTop =
      chosen === 'bottom'
        ? targetBottom + POPOVER_GAP
        : targetRect.top - POPOVER_GAP - popoverSize.height;
    const top = clamp(rawTop, VIEWPORT_MARGIN, maxTop);
    const left = clamp(targetCenterX - popoverSize.width / 2, VIEWPORT_MARGIN, maxLeft);
    const arrowOffset = clamp(
      targetCenterX - left,
      ARROW_EDGE_INSET,
      Math.max(ARROW_EDGE_INSET, popoverSize.width - ARROW_EDGE_INSET),
    );
    return {
      top,
      left,
      placement: chosen,
      arrowSide: chosen === 'bottom' ? 'top' : 'bottom',
      arrowOffset,
    };
  }

  const rawLeft =
    chosen === 'right'
      ? targetRight + POPOVER_GAP
      : targetRect.left - POPOVER_GAP - popoverSize.width;
  const left = clamp(rawLeft, VIEWPORT_MARGIN, maxLeft);
  const top = clamp(targetCenterY - popoverSize.height / 2, VIEWPORT_MARGIN, maxTop);
  const arrowOffset = clamp(
    targetCenterY - top,
    ARROW_EDGE_INSET,
    Math.max(ARROW_EDGE_INSET, popoverSize.height - ARROW_EDGE_INSET),
  );
  return {
    top,
    left,
    placement: chosen,
    arrowSide: chosen === 'right' ? 'left' : 'right',
    arrowOffset,
  };
};
