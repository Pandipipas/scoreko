import { describe, expect, it } from 'vitest';
import { GRAPHICS, buildGraphicUrl, calculatePreviewLayout, type GraphicConfig } from '../graphics';

describe('graphics utilities', () => {
  const scoreboard = GRAPHICS[0]!;
  const commentary = GRAPHICS[1]!;

  it('builds normalized graphic URLs without double slashes', () => {
    expect(buildGraphicUrl('http://127.0.0.1:9090', scoreboard)).toBe(
      'http://127.0.0.1:9090/graphics/scoreboard',
    );
    expect(buildGraphicUrl('http://127.0.0.1:9090/', commentary)).toBe(
      'http://127.0.0.1:9090/graphics/commentary',
    );
    expect(
      buildGraphicUrl('http://localhost:5173/', {
        name: 'custom',
        route: '/custom-overlay',
      }),
    ).toBe('http://localhost:5173/graphics/custom-overlay');
  });

  it('calculates full 16:9 preview layout', () => {
    const layout = calculatePreviewLayout(640, scoreboard, 'full');
    expect(layout).toMatchObject({
      iframeWidth: 1920,
      iframeHeight: 1080,
      containerHeight: 360,
      translateX: 0,
      translateY: 0,
    });
    expect(layout.scale).toBeCloseTo(640 / 1920, 6);
  });

  it('calculates focus crop layout for scoreboard and commentary', () => {
    const sbLayout = calculatePreviewLayout(800, scoreboard, 'focus');
    expect(sbLayout.scale).toBeCloseTo(800 / 1600, 6);
    expect(sbLayout.containerHeight).toBe(140);
    expect(sbLayout.translateX).toBeCloseTo(-80, 6);
    expect(sbLayout.translateY).toBe(0);

    const commLayout = calculatePreviewLayout(560, commentary, 'focus');
    expect(commLayout.scale).toBeCloseTo(560 / 1120, 6);
    expect(commLayout.containerHeight).toBe(120);
    expect(commLayout.translateX).toBeCloseTo(-200, 6);
    expect(commLayout.translateY).toBeCloseTo(-395, 6);
  });

  it('falls back when container width is invalid or graphic lacks focusCrop', () => {
    const noCropGraphic: GraphicConfig = {
      name: 'plain',
      title: 'Plain',
      route: 'plain',
      file: 'plain/main.html',
      width: 1920,
      height: 1080,
    };

    const layout = calculatePreviewLayout(0, noCropGraphic, 'focus');
    expect(layout.scale).toBeCloseTo(600 / 1920, 6);
    expect(layout.containerHeight).toBe(338);
    expect(layout.translateX).toBe(0);
    expect(layout.translateY).toBe(0);
  });
});
