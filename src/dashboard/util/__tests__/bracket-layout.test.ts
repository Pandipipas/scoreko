import { describe, expect, it } from 'vitest';
import type { BracketSet } from '@/types';
import {
  BRACKET_ANCHOR_OFFSET_Y,
  BRACKET_CARD_HEIGHT,
  BRACKET_CARD_WIDTH,
  BRACKET_COL_GAP,
  BRACKET_ROW_GAP,
  buildConnectorPath,
  computeBracketTierLayout,
  filterVisibleBracketConnectors,
  filterVisibleBracketNodes,
  type BracketRoundColumn,
} from '../bracket-layout';

const makeMatch = (
  id: string,
  round: number,
  state: BracketSet['state'] = 'pending',
): BracketSet => ({
  id,
  round,
  fullRoundText: `Round ${round}`,
  player1: { id: `${id}-p1`, gamertag: `P1-${id}` },
  player2: { id: `${id}-p2`, gamertag: `P2-${id}` },
  state,
});

const makeColumn = (round: number, count: number): BracketRoundColumn => ({
  round,
  title: `Round ${round}`,
  matches: Array.from({ length: count }, (_, i) => makeMatch(`r${round}-m${i}`, round)),
});

describe('bracket-layout', () => {
  it('returns empty dimensions for empty columns', () => {
    const layout = computeBracketTierLayout([]);
    expect(layout.columns).toEqual([]);
    expect(layout.connectors).toEqual([]);
    expect(layout.width).toBe(0);
    expect(layout.height).toBe(0);
  });

  it('centers 2:1 halving rounds at exact midpoints of feeder matches', () => {
    const layout = computeBracketTierLayout([makeColumn(1, 4), makeColumn(2, 2), makeColumn(3, 1)]);

    expect(layout.columns).toHaveLength(3);
    const [r1, r2, r3] = layout.columns;

    expect(r2!.nodes[0]!.y).toBe((r1!.nodes[0]!.y + r1!.nodes[1]!.y) / 2);
    expect(r2!.nodes[1]!.y).toBe((r1!.nodes[2]!.y + r1!.nodes[3]!.y) / 2);
    expect(r3!.nodes[0]!.y).toBe((r2!.nodes[0]!.y + r2!.nodes[1]!.y) / 2);

    // 4 feeders from R1->R2 + 2 feeders from R2->R3 = 6 connectors
    expect(layout.connectors).toHaveLength(6);
    expect(r2!.x - r1!.x).toBe(BRACKET_CARD_WIDTH + BRACKET_COL_GAP);
    expect(r1!.nodes[0]!.anchorY).toBe(r1!.nodes[0]!.y + BRACKET_ANCHOR_OFFSET_Y);
  });

  it('handles Losers bracket alternating 1:1 and 2:1 rounds with straight lines on 1:1', () => {
    const layout = computeBracketTierLayout([
      makeColumn(-1, 4),
      makeColumn(-2, 4),
      makeColumn(-3, 2),
      makeColumn(-4, 2),
      makeColumn(-5, 1),
    ]);

    const [l1, l2, l3, l4] = layout.columns;
    expect(l2!.nodes.map((n) => n.y)).toEqual(l1!.nodes.map((n) => n.y));
    expect(l4!.nodes.map((n) => n.y)).toEqual(l3!.nodes.map((n) => n.y));

    const firstStraight = layout.connectors.find(
      (c) => c.fromMatchId === 'r-1-m0' && c.toMatchId === 'r-2-m0',
    );
    expect(firstStraight).toBeDefined();
    expect(firstStraight!.path).not.toContain('Q');
  });

  it('aligns preliminary bye rounds (curr < next) without overlapping cards', () => {
    const layout = computeBracketTierLayout([makeColumn(1, 2), makeColumn(2, 4), makeColumn(3, 2)]);

    const [r1, r2] = layout.columns;
    expect(r1!.nodes[0]!.y).toBe(r2!.nodes[0]!.y);
    expect(r1!.nodes[1]!.y).toBe(r2!.nodes[2]!.y);
    expect(r1!.nodes[1]!.y - r1!.nodes[0]!.y).toBeGreaterThanOrEqual(
      BRACKET_CARD_HEIGHT + BRACKET_ROW_GAP,
    );
    expect(layout.connectors).toHaveLength(2 + 4);
  });

  it('builds straight path when y1 === y2 and rounded elbow when y1 !== y2', () => {
    expect(buildConnectorPath(100, 50, 148, 50)).toBe('M 100 50 L 148 50');
    const elbow = buildConnectorPath(100, 50, 148, 150);
    expect(elbow).toContain('M 100 50');
    expect(elbow).toContain('Q ');
    expect(elbow).toContain('L 148 150');
  });

  it('culls off-screen nodes and connectors in a 128-player winners bracket', () => {
    const layout = computeBracketTierLayout([
      makeColumn(1, 64),
      makeColumn(2, 32),
      makeColumn(3, 16),
      makeColumn(4, 8),
      makeColumn(5, 4),
      makeColumn(6, 2),
      makeColumn(7, 1),
    ]);

    expect(layout.connectors.length).toBe(126);
    for (const edge of layout.connectors) {
      expect(edge.minX).toBeLessThanOrEqual(edge.maxX);
      expect(edge.minY).toBeLessThanOrEqual(edge.maxY);
    }

    // Top-left viewport showing roughly the first two columns and top ~6 rows
    const topLeftRect = { minX: 0, maxX: 600, minY: 0, maxY: 700 };
    const visibleNodes = filterVisibleBracketNodes(layout.columns, topLeftRect);
    const visibleConnectors = filterVisibleBracketConnectors(layout.connectors, topLeftRect);

    expect(visibleNodes.length).toBeGreaterThan(0);
    expect(visibleNodes.length).toBeLessThan(20);
    expect(visibleNodes.every((n) => n.colIndex <= 2)).toBe(true);
    expect(visibleConnectors.length).toBeGreaterThan(0);
    expect(visibleConnectors.length).toBeLessThan(20);

    // Viewport outside canvas yields empty results
    const offscreenRect = { minX: 50_000, maxX: 51_000, minY: 50_000, maxY: 51_000 };
    expect(filterVisibleBracketNodes(layout.columns, offscreenRect)).toEqual([]);
    expect(filterVisibleBracketConnectors(layout.connectors, offscreenRect)).toEqual([]);
  });
});
