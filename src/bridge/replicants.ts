import { useReplicant } from './client';
import type { Schemas } from '@/types';
import type { PackDownloadState, PackRegistry } from '@/types/pack-types';
import type { PacksConfig } from '@/shared/pack-config';

export const playersReplicant = useReplicant<Schemas.Players>('players');
export const scoreboardReplicant = useReplicant<Schemas.Scoreboard>('scoreboard');
export const graphicsSettingsReplicant = useReplicant<Schemas.GraphicsSettings>('graphicsSettings');

export const commentaryReplicant = useReplicant<Schemas.Commentary>('commentary');

export const installedPacksReplicant = useReplicant<string[]>('installedPacks', {
  defaultValue: [],
});
export const packRegistryReplicant = useReplicant<PackRegistry | null>('packRegistry', {
  defaultValue: null,
});
export const downloadStatesReplicant = useReplicant<Record<string, PackDownloadState>>(
  'downloadStates',
  { defaultValue: {} },
);
export const availableUpdatesReplicant = useReplicant<
  Record<string, { installedVersion: string; latestVersion: string }>
>('availableUpdates', { defaultValue: {} });
export const packsConfigReplicant = useReplicant<PacksConfig>('packsConfig');

export const attachedBracketReplicant = useReplicant<Schemas.AttachedBracket | null>(
  'attachedBracket',
  { defaultValue: null },
);
export const integrationAuthStateReplicant = useReplicant<Record<string, boolean>>(
  'integration_auth_state',
  { defaultValue: {} },
);
export const apiStatusReplicant = useReplicant<
  Record<string, 'connected' | 'disconnected' | 'error' | 'checking'>
>('apiStatus', { defaultValue: { startgg: 'disconnected', challonge: 'disconnected' } });
