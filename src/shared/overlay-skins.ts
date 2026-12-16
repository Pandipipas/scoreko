export interface OverlaySkinMeta {
  id: string;
  name: string;
  author?: string;
  description?: string;
}

export const SKIN_ID_PATTERN = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
