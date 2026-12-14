import { describe, expect, it } from 'vitest';
import {
  ALL_TOUR_IDS,
  TOUR_DEFINITIONS,
  computeTourPopoverPosition,
  getTourIdForRoute,
  isTourId,
} from '../onboarding-tour';

const dashboardVueSources = import.meta.glob<string>('../../**/*.vue', {
  query: '?raw',
  import: 'default',
  eager: true,
});

describe('onboarding-tour', () => {
  const viewport = { width: 1280, height: 800 };
  const popover = { width: 340, height: 180 };

  it('centers the popover without an arrow when target is null or placement is center', () => {
    const pos = computeTourPopoverPosition(null, popover, viewport, 'bottom');
    expect(pos.placement).toBe('center');
    expect(pos.arrowSide).toBe('none');
    expect(pos.left).toBe((viewport.width - popover.width) / 2);
    expect(pos.top).toBe((viewport.height - popover.height) / 2);

    const explicitCenter = computeTourPopoverPosition(
      { top: 100, left: 100, width: 200, height: 80 },
      popover,
      viewport,
      'center',
    );
    expect(explicitCenter.placement).toBe('center');
    expect(explicitCenter.arrowSide).toBe('none');
  });

  it('places the popover below the target and aligns the arrow with the target center', () => {
    const target = { top: 100, left: 400, width: 200, height: 60 };
    const pos = computeTourPopoverPosition(target, popover, viewport, 'bottom');

    expect(pos.placement).toBe('bottom');
    expect(pos.arrowSide).toBe('top');
    expect(pos.top).toBe(100 + 60 + 16);
    expect(pos.left).toBe(500 - popover.width / 2);
    expect(pos.arrowOffset).toBe(popover.width / 2);
  });

  it('flips from bottom to top when there is not enough space below', () => {
    const nearBottom = { top: 680, left: 400, width: 200, height: 80 };
    const pos = computeTourPopoverPosition(nearBottom, popover, viewport, 'bottom');

    expect(pos.placement).toBe('top');
    expect(pos.arrowSide).toBe('bottom');
    expect(pos.top).toBe(680 - 16 - popover.height);
  });

  it('flips from right to left when target is near the right edge', () => {
    const nearRight = { top: 300, left: 1050, width: 200, height: 80 };
    const pos = computeTourPopoverPosition(nearRight, popover, viewport, 'right');

    expect(pos.placement).toBe('left');
    expect(pos.arrowSide).toBe('right');
    expect(pos.left).toBe(1050 - 16 - popover.width);
  });

  it('clamps popover within viewport margins while keeping arrow aimed at target', () => {
    const nearLeft = { top: 100, left: 10, width: 60, height: 40 };
    const pos = computeTourPopoverPosition(nearLeft, popover, viewport, 'bottom');

    expect(pos.left).toBe(16);
    expect(pos.arrowOffset).toBe(40 - 16);
  });

  it('resolves tour ids from routes and rejects unknown ids', () => {
    expect(getTourIdForRoute('/')).toBe('dashboard');
    expect(getTourIdForRoute('/tournament')).toBe('tournament');
    expect(getTourIdForRoute('/graphics')).toBe('graphics');
    expect(getTourIdForRoute('/packs')).toBe('packs');
    expect(getTourIdForRoute('/players')).toBe('players');
    expect(getTourIdForRoute('/unknown')).toBeNull();

    for (const id of ALL_TOUR_IDS) {
      expect(isTourId(id)).toBe(true);
    }
    expect(isTourId('invalid')).toBe(false);
  });

  it('references only data-tour anchors that exist in dashboard Vue templates', () => {
    const allVueSource = Object.values(dashboardVueSources).join('\n');

    for (const tourId of ALL_TOUR_IDS) {
      for (const step of TOUR_DEFINITIONS[tourId]) {
        if (!step.selector) continue;
        const match = step.selector.match(/^\[data-tour="([^"]+)"\]$/);
        expect(match, `unexpected selector format: ${step.selector}`).not.toBeNull();
        const anchor = match![1]!;
        const hasStaticAnchor = allVueSource.includes(`data-tour="${anchor}"`);
        const hasDynamicGraphicsAnchor =
          anchor.startsWith('graphics-card-') &&
          allVueSource.includes(':data-tour="`graphics-card-${card.id}`"');
        expect(
          hasStaticAnchor || hasDynamicGraphicsAnchor,
          `missing data-tour="${anchor}" in dashboard templates`,
        ).toBe(true);
      }
    }
  });
});
