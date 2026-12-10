export interface PreviewCropRegion {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface GraphicConfig {
  name: string;
  title: string;
  route: string;
  file: string;
  width: number;
  height: number;
  focusCrop?: PreviewCropRegion;
}

export type PreviewMode = 'focus' | 'full';
export type PreviewBackdrop = 'checker' | 'dark' | 'light' | 'chroma';

export interface PreviewLayout {
  containerHeight: number;
  iframeWidth: number;
  iframeHeight: number;
  scale: number;
  translateX: number;
  translateY: number;
}

export interface ObsDragPayload {
  name: string;
  url: string;
  width: number;
  height: number;
}

export const GRAPHICS: GraphicConfig[] = [
  {
    name: 'scoreboard',
    title: 'Scoreboard',
    route: 'scoreboard',
    file: 'scoreboard/main.html',
    width: 1920,
    height: 1080,
    focusCrop: {
      x: 160,
      y: 0,
      width: 1600,
      height: 280,
    },
  },
  {
    name: 'commentary',
    title: 'Commentary',
    route: 'commentary',
    file: 'commentary/main.html',
    width: 1920,
    height: 1080,
    focusCrop: {
      x: 400,
      y: 790,
      width: 1120,
      height: 240,
    },
  },
];

export const SAMPLE_SCOREBOARD_OVERRIDE = {
  leftPlayerId: '',
  rightPlayerId: '',
  leftCharacter: '',
  rightCharacter: '',
  leftNameOverride: 'Daigo',
  leftTeamOverride: 'BST',
  leftCountryOverride: 'JP',
  leftScore: 2,
  leftBracketStatus: 'W',
  rightNameOverride: 'Tokido',
  rightTeamOverride: 'RC',
  rightCountryOverride: 'JP',
  rightScore: 1,
  rightBracketStatus: 'L',
  round: 'Grand Final',
} as const;

export const SAMPLE_COMMENTARY_DATA = {
  leftCommentator: 'James Chen',
  leftCommentatorTwitter: '@jchensor',
  rightCommentator: 'UltraDavid',
  rightCommentatorTwitter: '@ultradavid',
} as const;

const buildGraphicName = (graphic: Pick<GraphicConfig, 'file'>): string => {
  const cleaned = graphic.file.replace(/\/?main\.html$/i, '');
  const parts = cleaned.split('/').filter(Boolean);
  return parts.at(-1) ?? graphic.file;
};

export const getGraphicKey = (graphic: Pick<GraphicConfig, 'name' | 'file'>): string =>
  (graphic.name || buildGraphicName(graphic)).toLowerCase();

export const buildGraphicUrl = (
  origin: string,
  graphic: Pick<GraphicConfig, 'route' | 'name'>,
): string => {
  const normalizedOrigin = origin.replace(/\/+$/, '');
  const segment = (graphic.route || graphic.name).replace(/^\/+/, '');
  return `${normalizedOrigin}/graphics/${segment}`;
};

export const buildObsDragPayload = (origin: string, graphic: GraphicConfig): ObsDragPayload => ({
  name: buildGraphicName(graphic),
  url: buildGraphicUrl(origin, graphic),
  width: graphic.width || 1920,
  height: graphic.height || 1080,
});

export const calculatePreviewLayout = (
  containerWidth: number,
  graphic: GraphicConfig,
  mode: PreviewMode,
): PreviewLayout => {
  const iframeWidth = graphic.width > 0 ? graphic.width : 1920;
  const iframeHeight = graphic.height > 0 ? graphic.height : 1080;
  const safeWidth = Number.isFinite(containerWidth) && containerWidth > 0 ? containerWidth : 600;

  if (mode === 'focus' && graphic.focusCrop) {
    const cropWidth = Math.min(iframeWidth, Math.max(1, graphic.focusCrop.width));
    const cropHeight = Math.min(iframeHeight, Math.max(1, graphic.focusCrop.height));
    const cropX = Math.max(0, Math.min(iframeWidth - cropWidth, graphic.focusCrop.x));
    const cropY = Math.max(0, Math.min(iframeHeight - cropHeight, graphic.focusCrop.y));
    const scale = safeWidth / cropWidth;

    return {
      containerHeight: Math.round(cropHeight * scale),
      iframeWidth,
      iframeHeight,
      scale,
      translateX: cropX === 0 ? 0 : -cropX * scale,
      translateY: cropY === 0 ? 0 : -cropY * scale,
    };
  }

  const scale = safeWidth / iframeWidth;
  return {
    containerHeight: Math.round(iframeHeight * scale),
    iframeWidth,
    iframeHeight,
    scale,
    translateX: 0,
    translateY: 0,
  };
};
