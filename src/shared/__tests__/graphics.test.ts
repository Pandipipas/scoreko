import { describe, expect, it } from 'vitest';
import commentaryEntrySource from '../../graphics/commentary/main.vue?raw';
import scoreboardEntrySource from '../../graphics/scoreboard/main.vue?raw';
import { fitText } from '../../graphics/shared/fit-text';
import { commentarySkins } from '../commentary-skins';
import { GRAPHICS, buildGraphicUrl, calculatePreviewLayout, type GraphicConfig } from '../graphics';
import {
  SKIN_ID_PATTERN,
  getAllOverlaySkinIds,
  isValidOverlaySkinId,
  resolveOverlaySkin,
  type OverlaySkinMeta,
} from '../overlay-skins';
import { scoreboardSkins } from '../scoreboard-skins';

const scoreboardSkinFiles = import.meta.glob('../../graphics/scoreboard/skins/*/main.vue');
const scoreboardAdaptationFiles = import.meta.glob(
  '../../graphics/scoreboard/skins/*/adaptations/*/main.vue',
);
const commentarySkinFiles = import.meta.glob('../../graphics/commentary/skins/*/main.vue');
const commentaryAdaptationFiles = import.meta.glob(
  '../../graphics/commentary/skins/*/adaptations/*/main.vue',
);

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

  it('keeps scoreboard and commentary skin registries and adaptations in sync with overlay entrypoints', () => {
    const checkRegistry = (
      type: 'scoreboard' | 'commentary',
      skins: readonly OverlaySkinMeta[],
      entrySource: string,
      skinFiles: Record<string, unknown>,
      adaptationFiles: Record<string, unknown>,
    ) => {
      const seenIds = new Set<string>();
      const expectedSkinFiles = new Set<string>();
      const expectedAdaptationFiles = new Set<string>();

      expect(skins.length).toBeGreaterThan(0);

      for (const skin of skins) {
        expect(skin.id).toMatch(SKIN_ID_PATTERN);
        expect(skin.name.trim().length).toBeGreaterThan(0);
        expect(seenIds.has(skin.id)).toBe(false);
        seenIds.add(skin.id);

        const skinFile = `../../graphics/${type}/skins/${skin.id}/main.vue`;
        expectedSkinFiles.add(skinFile);
        expect(skinFiles[skinFile]).toBeDefined();
        expect(entrySource).toContain(`./skins/${skin.id}/main.vue`);

        const seenSlugs = new Set<string>();
        for (const adaptation of skin.adaptations ?? []) {
          expect(adaptation.id).toMatch(SKIN_ID_PATTERN);
          expect(adaptation.slug).toMatch(SKIN_ID_PATTERN);
          expect(adaptation.name.trim().length).toBeGreaterThan(0);
          expect(seenIds.has(adaptation.id)).toBe(false);
          expect(seenSlugs.has(adaptation.slug)).toBe(false);
          seenIds.add(adaptation.id);
          seenSlugs.add(adaptation.slug);

          const adaptationFile = `../../graphics/${type}/skins/${skin.id}/adaptations/${adaptation.slug}/main.vue`;
          expectedAdaptationFiles.add(adaptationFile);
          expect(adaptationFiles[adaptationFile]).toBeDefined();
          expect(entrySource).toContain(
            `./skins/${skin.id}/adaptations/${adaptation.slug}/main.vue`,
          );
          expect(entrySource).toContain(`'${adaptation.id}'`);
        }
      }

      expect(Object.keys(skinFiles).sort()).toEqual([...expectedSkinFiles].sort());
      expect(Object.keys(adaptationFiles).sort()).toEqual([...expectedAdaptationFiles].sort());
    };

    checkRegistry(
      'scoreboard',
      scoreboardSkins,
      scoreboardEntrySource,
      scoreboardSkinFiles,
      scoreboardAdaptationFiles,
    );
    checkRegistry(
      'commentary',
      commentarySkins,
      commentaryEntrySource,
      commentarySkinFiles,
      commentaryAdaptationFiles,
    );
  });

  it('resolves base skins, nested adaptations, and unknown skin IDs', () => {
    const sampleSkins: readonly OverlaySkinMeta[] = [
      { id: 'classic', name: 'Classic' },
      {
        id: 'modern',
        name: 'Modern',
        adaptations: [{ id: 'modern-tekken-8', slug: 'tekken-8', name: 'TEKKEN 8' }],
      },
    ];

    expect(getAllOverlaySkinIds(sampleSkins)).toEqual(['classic', 'modern', 'modern-tekken-8']);
    expect(isValidOverlaySkinId(sampleSkins, 'modern-tekken-8')).toBe(true);
    expect(isValidOverlaySkinId(sampleSkins, 'unknown')).toBe(false);

    expect(resolveOverlaySkin(sampleSkins, 'modern')).toEqual({
      skin: sampleSkins[1],
      adaptation: null,
      resolvedId: 'modern',
    });

    expect(resolveOverlaySkin(sampleSkins, 'modern-tekken-8')).toEqual({
      skin: sampleSkins[1],
      adaptation: sampleSkins[1]!.adaptations![0],
      resolvedId: 'modern-tekken-8',
    });

    expect(resolveOverlaySkin(sampleSkins, 'missing')).toBeNull();
  });

  it('fitText skips hidden 0x0 containers and picks the largest fitting size when visible', () => {
    const style = { fontSize: '32px' };
    const textEl = {
      style,
      get scrollWidth() {
        return Number.parseInt(style.fontSize, 10) * 10;
      },
      get scrollHeight() {
        return Number.parseInt(style.fontSize, 10);
      },
    } as unknown as HTMLElement;

    const hiddenContainer = { clientWidth: 0, clientHeight: 40 } as HTMLElement;
    fitText(hiddenContainer, textEl, 45, 1);
    expect(style.fontSize).toBe('32px');

    const visibleContainer = { clientWidth: 250, clientHeight: 40 } as HTMLElement;
    fitText(visibleContainer, textEl, 45, 1);
    expect(style.fontSize).toBe('25px');
  });
});
