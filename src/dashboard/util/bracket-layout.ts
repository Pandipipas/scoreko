import type { BracketSet } from '@/types';

export const BRACKET_CARD_WIDTH = 248;
export const BRACKET_CARD_HEIGHT = 98;
export const BRACKET_ANCHOR_OFFSET_Y = 62;
export const BRACKET_COL_GAP = 48;
export const BRACKET_ROW_GAP = 16;
export const BRACKET_HEADER_HEIGHT = 32;
const BRACKET_HEADER_GAP = 12;
const BRACKET_PADDING_X = 8;
export const BRACKET_PADDING_Y = 8;

const CONNECTOR_RADIUS = 6;

export interface BracketRoundColumn {
  round: number;
  title: string;
  matches: BracketSet[];
}

export interface BracketNodePosition {
  match: BracketSet;
  colIndex: number;
  rowIndex: number;
  x: number;
  y: number;
  anchorY: number;
}

export interface BracketColumnLayout {
  round: number;
  title: string;
  x: number;
  nodes: BracketNodePosition[];
}

export interface BracketConnectorEdge {
  id: string;
  fromMatchId: string;
  toMatchId: string;
  fromCompleted: boolean;
  path: string;
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
}

export interface BracketViewportRect {
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
}

export interface BracketTierLayout {
  columns: BracketColumnLayout[];
  connectors: BracketConnectorEdge[];
  width: number;
  height: number;
}

export function filterVisibleBracketNodes(
  columns: BracketColumnLayout[],
  rect: BracketViewportRect,
): BracketNodePosition[] {
  const visible: BracketNodePosition[] = [];
  for (const col of columns) {
    if (col.x + BRACKET_CARD_WIDTH < rect.minX || col.x > rect.maxX) continue;
    for (const node of col.nodes) {
      if (node.y + BRACKET_CARD_HEIGHT < rect.minY || node.y > rect.maxY) continue;
      visible.push(node);
    }
  }
  return visible;
}

export function filterVisibleBracketConnectors(
  connectors: BracketConnectorEdge[],
  rect: BracketViewportRect,
): BracketConnectorEdge[] {
  const visible: BracketConnectorEdge[] = [];
  for (const edge of connectors) {
    if (
      edge.maxX < rect.minX ||
      edge.minX > rect.maxX ||
      edge.maxY < rect.minY ||
      edge.minY > rect.maxY
    ) {
      continue;
    }
    visible.push(edge);
  }
  return visible;
}

export function buildConnectorPath(x1: number, y1: number, x2: number, y2: number): string {
  if (Math.abs(y2 - y1) < 0.5) {
    return `M ${x1} ${y1} L ${x2} ${y2}`;
  }

  const midX = x1 + (x2 - x1) / 2;
  const dy = y2 - y1;
  const dir = dy > 0 ? 1 : -1;
  const r = Math.min(CONNECTOR_RADIUS, Math.abs(dy) / 2, Math.abs(x2 - x1) / 4);

  return [
    `M ${x1} ${y1}`,
    `L ${midX - r} ${y1}`,
    `Q ${midX} ${y1} ${midX} ${y1 + dir * r}`,
    `L ${midX} ${y2 - dir * r}`,
    `Q ${midX} ${y2} ${midX + r} ${y2}`,
    `L ${x2} ${y2}`,
  ].join(' ');
}

function enforceMinVerticalSpacing(positions: number[], minStep: number): void {
  for (let i = 1; i < positions.length; i += 1) {
    const minY = positions[i - 1]! + minStep;
    if (positions[i]! < minY) {
      positions[i] = minY;
    }
  }
}

export function computeBracketTierLayout(columns: BracketRoundColumn[]): BracketTierLayout {
  const nonEmptyColumns = columns.filter((col) => col.matches.length > 0);
  if (nonEmptyColumns.length === 0) {
    return {
      columns: [],
      connectors: [],
      width: 0,
      height: 0,
    };
  }

  const topOffset = BRACKET_PADDING_Y + BRACKET_HEADER_HEIGHT + BRACKET_HEADER_GAP;
  const minStep = BRACKET_CARD_HEIGHT + BRACKET_ROW_GAP;
  const colStride = BRACKET_CARD_WIDTH + BRACKET_COL_GAP;

  const columnYs: number[][] = [];
  const edgePairs: Array<{
    fromCol: number;
    fromRow: number;
    toCol: number;
    toRow: number;
  }> = [];

  columnYs.push(nonEmptyColumns[0]!.matches.map((_, idx) => topOffset + idx * minStep));

  for (let colIdx = 1; colIdx < nonEmptyColumns.length; colIdx += 1) {
    const prevCount = nonEmptyColumns[colIdx - 1]!.matches.length;
    const currCount = nonEmptyColumns[colIdx]!.matches.length;
    const prevYs = columnYs[colIdx - 1]!;

    if (prevCount === currCount * 2) {
      // Standard 2:1 halving round
      const currYs: number[] = [];
      for (let i = 0; i < currCount; i += 1) {
        currYs.push((prevYs[i * 2]! + prevYs[i * 2 + 1]!) / 2);
        edgePairs.push({ fromCol: colIdx - 1, fromRow: i * 2, toCol: colIdx, toRow: i });
        edgePairs.push({ fromCol: colIdx - 1, fromRow: i * 2 + 1, toCol: colIdx, toRow: i });
      }
      columnYs.push(currYs);
    } else if (prevCount === currCount) {
      // 1:1 pass-through round (e.g. Losers bracket alternating rounds or GF -> Reset)
      const currYs = [...prevYs];
      for (let i = 0; i < currCount; i += 1) {
        edgePairs.push({ fromCol: colIdx - 1, fromRow: i, toCol: colIdx, toRow: i });
      }
      columnYs.push(currYs);
    } else if (prevCount > currCount) {
      // Uneven reduction (e.g. partial round with byes)
      const feedersByTarget: number[][] = Array.from({ length: currCount }, () => []);
      for (let s = 0; s < prevCount; s += 1) {
        const targetRow = Math.min(currCount - 1, Math.floor((s * currCount) / prevCount));
        feedersByTarget[targetRow]!.push(s);
        edgePairs.push({ fromCol: colIdx - 1, fromRow: s, toCol: colIdx, toRow: targetRow });
      }
      const currYs = feedersByTarget.map((feeders, rowIdx) => {
        if (feeders.length === 0) {
          return topOffset + rowIdx * minStep;
        }
        const sum = feeders.reduce((acc, srcIdx) => acc + prevYs[srcIdx]!, 0);
        return sum / feeders.length;
      });
      enforceMinVerticalSpacing(currYs, minStep);
      columnYs.push(currYs);
    } else {
      // Preliminary/bye round feeding into a larger round (prevCount < currCount)
      const currYs = nonEmptyColumns[colIdx]!.matches.map((_, idx) => topOffset + idx * minStep);
      const targetsBySource: number[] = [];
      for (let s = 0; s < prevCount; s += 1) {
        const targetRow = Math.min(currCount - 1, Math.floor((s * currCount) / prevCount));
        targetsBySource.push(targetRow);
        edgePairs.push({ fromCol: colIdx - 1, fromRow: s, toCol: colIdx, toRow: targetRow });
      }
      if (colIdx === 1) {
        const alignedPrevYs = targetsBySource.map((targetRow) => currYs[targetRow]!);
        enforceMinVerticalSpacing(alignedPrevYs, minStep);
        columnYs[0] = alignedPrevYs;
      }
      columnYs.push(currYs);
    }
  }

  let minY = Infinity;
  let maxY = 0;
  for (const ys of columnYs) {
    for (const y of ys) {
      if (y < minY) minY = y;
      if (y > maxY) maxY = y;
    }
  }
  const shiftY = Number.isFinite(minY) ? topOffset - minY : 0;

  const columnLayouts: BracketColumnLayout[] = nonEmptyColumns.map((col, colIdx) => {
    const x = BRACKET_PADDING_X + colIdx * colStride;
    const ys = columnYs[colIdx]!;
    const nodes: BracketNodePosition[] = col.matches.map((match, rowIdx) => {
      const y = Math.round(ys[rowIdx]! + shiftY);
      return {
        match,
        colIndex: colIdx,
        rowIndex: rowIdx,
        x,
        y,
        anchorY: y + BRACKET_ANCHOR_OFFSET_Y,
      };
    });
    return {
      round: col.round,
      title: col.title,
      x,
      nodes,
    };
  });

  const connectors: BracketConnectorEdge[] = edgePairs.map(({ fromCol, fromRow, toCol, toRow }) => {
    const fromNode = columnLayouts[fromCol]!.nodes[fromRow]!;
    const toNode = columnLayouts[toCol]!.nodes[toRow]!;
    const x1 = fromNode.x + BRACKET_CARD_WIDTH;
    const y1 = fromNode.anchorY;
    const x2 = toNode.x;
    const y2 = toNode.anchorY;
    return {
      id: `${fromNode.match.id}->${toNode.match.id}`,
      fromMatchId: fromNode.match.id,
      toMatchId: toNode.match.id,
      fromCompleted: fromNode.match.state === 'completed',
      path: buildConnectorPath(x1, y1, x2, y2),
      minX: Math.min(x1, x2),
      maxX: Math.max(x1, x2),
      minY: Math.min(y1, y2),
      maxY: Math.max(y1, y2),
    };
  });

  const width =
    BRACKET_PADDING_X * 2 +
    nonEmptyColumns.length * BRACKET_CARD_WIDTH +
    Math.max(0, nonEmptyColumns.length - 1) * BRACKET_COL_GAP;
  const height = Math.round(maxY + shiftY) + BRACKET_CARD_HEIGHT + BRACKET_PADDING_Y;

  return {
    columns: columnLayouts,
    connectors,
    width,
    height,
  };
}
