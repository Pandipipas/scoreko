<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import type { PlayerProfileResponse } from '@/types';
import challongeIcoUrl from '../../assets/challonge.ico';
import startggSvgUrl from '../../assets/startgg.svg';
import { locale, t } from '../../i18n';
import { usePlayerHistoryStore } from '../../stores/player-history';
import { usePlayersStore } from '../../stores/players';
import { getFlagSvgUrl } from '../../util/flags';
import { getErrorMessage } from '../../util/api-errors';
import { safeExternalUrl } from '../../util/tournament-url';

defineOptions({ name: 'PlayerHistoryPanel' });

export interface Props {
  playerId: string;
  gamertag: string;
  startggId?: string;
  challongeId?: string;
  startggConnected?: boolean;
  challongeConnected?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  startggId: '',
  challongeId: '',
  startggConnected: false,
  challongeConnected: false,
});

const emit = defineEmits<{
  'select-player': [playerId: string];
}>();

const historyStore = usePlayerHistoryStore();
const playersStore = usePlayersStore();

const activeTab = ref<'tournaments' | 'matches'>('tournaments');
const loading = ref(false);
const loadError = ref<string | null>(null);
const profile = ref<PlayerProfileResponse | null>(null);

const tournamentSearch = ref('');
const tournamentProviderFilter = ref<'all' | 'startgg' | 'challonge'>('all');
const setSearch = ref('');
const setResultFilter = ref<'all' | 'win' | 'loss'>('all');

let fetchDebounceTimer: ReturnType<typeof setTimeout> | null = null;
let requestSeq = 0;

const hasAnyProviderConnected = computed(() =>
  Boolean(props.startggConnected || props.challongeConnected),
);

const resetFilters = () => {
  tournamentSearch.value = '';
  tournamentProviderFilter.value = 'all';
  setSearch.value = '';
  setResultFilter.value = 'all';
};

const loadProfile = (immediate = false) => {
  if (fetchDebounceTimer) {
    clearTimeout(fetchDebounceTimer);
    fetchDebounceTimer = null;
  }

  const run = async () => {
    const seq = ++requestSeq;
    loading.value = true;
    loadError.value = null;
    try {
      const res = await historyStore.getPlayerProfile({
        playerId: props.playerId,
        gamertag: props.gamertag,
        startggId: props.startggId,
        challongeId: props.challongeId,
      });
      if (seq !== requestSeq) return;
      profile.value = res;
    } catch (err) {
      if (seq !== requestSeq) return;
      loadError.value = getErrorMessage(err, String(err));
    } finally {
      if (seq === requestSeq) {
        loading.value = false;
      }
    }
  };

  if (immediate) {
    void run();
  } else {
    fetchDebounceTimer = setTimeout(() => {
      void run();
    }, 220);
  }
};

onBeforeUnmount(() => {
  if (fetchDebounceTimer) clearTimeout(fetchDebounceTimer);
});

watch(
  () => [props.playerId, props.gamertag, props.startggId, props.challongeId] as const,
  ([nextId], prev) => {
    const playerChanged = !prev || nextId !== prev[0];
    if (playerChanged) {
      profile.value = null;
      resetFilters();
    }
    void loadProfile(playerChanged);
  },
  { immediate: true },
);

watch(
  () => [props.playerId, hasAnyProviderConnected.value] as const,
  ([, connected]) => {
    if (connected) {
      void historyStore.ensureAutoSynced();
    }
  },
  { immediate: true },
);

watch(
  () => historyStore.revision,
  () => {
    void loadProfile(true);
  },
);

const summary = computed(() => profile.value?.summary ?? null);
const tournaments = computed(() => profile.value?.tournaments ?? []);
const recentSets = computed(() => profile.value?.recentSets ?? []);
const rivals = computed(() => profile.value?.rivals ?? []);

// oldest-to-newest for reading left-to-right recent form
const recentFormSets = computed(() => recentSets.value.slice(0, 8).reverse());

const hasMultipleProviders = computed(() => {
  const providers = new Set(tournaments.value.map((item) => item.provider));
  return providers.has('startgg') && providers.has('challonge');
});

const filteredTournaments = computed(() => {
  const q = tournamentSearch.value.trim().toLowerCase();
  return tournaments.value.filter((item) => {
    if (
      tournamentProviderFilter.value !== 'all' &&
      item.provider !== tournamentProviderFilter.value
    ) {
      return false;
    }
    if (!q) return true;
    return (
      item.tournamentName.toLowerCase().includes(q) ||
      (item.eventName && item.eventName.toLowerCase().includes(q)) ||
      (item.gameName && item.gameName.toLowerCase().includes(q))
    );
  });
});

const filteredSets = computed(() => {
  const q = setSearch.value.trim().toLowerCase();
  return recentSets.value.filter((s) => {
    if (setResultFilter.value === 'win' && !s.won) return false;
    if (setResultFilter.value === 'loss' && s.won) return false;
    if (!q) return true;
    return (
      s.opponentGamertag.toLowerCase().includes(q) ||
      s.opponentTeam.toLowerCase().includes(q) ||
      s.tournamentName.toLowerCase().includes(q) ||
      s.roundText.toLowerCase().includes(q)
    );
  });
});

const findLocalPlayer = (playerId: string | null | undefined) => {
  if (!playerId || playerId === props.playerId) return null;
  const found = playersStore.players[playerId];
  if (!found) return null;
  return {
    id: playerId,
    avatarUrl: found.avatarUrl || '',
    flagUrl: found.country ? getFlagSvgUrl(found.country) : null,
    gamertag: found.gamertag,
  };
};

const openRivalProfile = (playerId: string | null | undefined) => {
  if (!findLocalPlayer(playerId) || !playerId) return;
  emit('select-player', playerId);
};

const runSync = async (force = false) => {
  await historyStore.syncTournaments({ force });
};

const clearHistoryCache = async () => {
  await historyStore.clearCache();
};

const formatPlacement = (placement: number | null | undefined): string => {
  if (!placement || placement <= 0) return '—';
  if (locale.value === 'es') return `${placement}.º`;
  const rem10 = placement % 10;
  const rem100 = placement % 100;
  if (rem10 === 1 && rem100 !== 11) return `${placement}st`;
  if (rem10 === 2 && rem100 !== 12) return `${placement}nd`;
  if (rem10 === 3 && rem100 !== 13) return `${placement}rd`;
  return `${placement}th`;
};

const getPlacementClass = (placement: number | null | undefined): string => {
  if (!placement || placement <= 0) return 'place-badge--muted';
  if (placement === 1) return 'place-badge--gold';
  if (placement === 2) return 'place-badge--silver';
  if (placement === 3) return 'place-badge--bronze';
  if (placement <= 8) return 'place-badge--top8';
  return 'place-badge--default';
};

const getSeedDelta = (
  seed: number | null | undefined,
  placement: number | null | undefined,
): number | null => {
  if (!seed || seed <= 0 || !placement || placement <= 0) return null;
  return seed - placement;
};

const formatDate = (ts: number | null | undefined): string => {
  if (!ts || ts <= 0) return '';
  return new Date(ts * 1000).toLocaleDateString(locale.value, {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
  });
};

const formatSetScore = (
  playerScore: number | null | undefined,
  opponentScore: number | null | undefined,
  isDq: boolean,
): string => {
  if (isDq) return 'DQ';
  if (
    playerScore !== null &&
    playerScore !== undefined &&
    opponentScore !== null &&
    opponentScore !== undefined
  ) {
    return `${playerScore} - ${opponentScore}`;
  }
  return '—';
};

const lastSyncLabel = computed(() => {
  const ts = profile.value?.lastSyncedAt ?? historyStore.summary.lastSyncedAt;
  if (!ts) return t('playerHistoryNeverSynced');
  const diffSec = Math.max(0, Math.floor(Date.now() / 1000) - ts);
  if (diffSec < 60) return t('playerHistorySyncedJustNow');
  if (diffSec < 3600) {
    return t('playerHistorySyncedMinutesAgo', { count: Math.floor(diffSec / 60) });
  }
  if (diffSec < 86400) {
    return t('playerHistorySyncedHoursAgo', { count: Math.floor(diffSec / 3600) });
  }
  return formatDate(ts);
});

const winRateColorClass = computed(() => {
  const wr = summary.value?.winRate;
  if (wr === null || wr === undefined) return 'text-grey-5';
  if (wr >= 60) return 'text-positive';
  if (wr >= 45) return 'text-amber-4';
  return 'text-red-4';
});

const openExternalUrl = (url: string | null | undefined) => {
  const safe = safeExternalUrl(url);
  if (!safe) return;
  window.open(safe, '_blank', 'noopener,noreferrer');
};
</script>

<template>
  <div class="history-panel column no-wrap">
    <div class="history-panel__header row items-center justify-between no-wrap q-gutter-xs">
      <div class="row items-center no-wrap q-gutter-x-xs min-w-0">
        <div class="header-icon-pill">
          <QIcon name="insights" size="15px" color="primary" />
        </div>
        <span class="text-subtitle2 text-weight-bold text-white ellipsis">
          {{ t('playerHistoryTitle') }}
        </span>
        <span class="app-chip app-chip--neutral sync-chip ellipsis">
          {{ lastSyncLabel }}
        </span>
      </div>

      <div v-if="hasAnyProviderConnected" class="row items-center q-gutter-xs no-wrap">
        <QBtn flat round dense size="sm" icon="more_vert" color="grey-4">
          <QMenu class="glass-panel glass-dropdown" anchor="bottom right" self="top right">
            <QList dense style="min-width: 196px">
              <QItem v-close-popup clickable :disable="historyStore.syncing" @click="runSync(true)">
                <QItemSection avatar style="min-width: 28px">
                  <QIcon name="refresh" size="16px" color="primary" />
                </QItemSection>
                <QItemSection>{{ t('playerHistoryFullResync') }}</QItemSection>
              </QItem>
              <QItem
                v-close-popup
                clickable
                :disable="historyStore.syncing"
                @click="clearHistoryCache"
              >
                <QItemSection avatar style="min-width: 28px">
                  <QIcon name="delete_sweep" size="16px" color="negative" />
                </QItemSection>
                <QItemSection class="text-red-3">{{ t('playerHistoryClearCache') }}</QItemSection>
              </QItem>
            </QList>
          </QMenu>
        </QBtn>
      </div>
    </div>

    <QLinearProgress
      v-if="historyStore.syncing"
      indeterminate
      color="primary"
      size="2px"
      class="q-mt-xs sync-progress"
    />

    <div v-if="loading && !profile" class="q-mt-sm column q-gutter-sm">
      <div class="kpi-grid">
        <div v-for="n in 4" :key="n" class="kpi-card">
          <QSkeleton type="text" width="52%" dark />
          <QSkeleton type="text" width="38%" height="26px" dark class="q-mt-xs" />
          <QSkeleton type="text" width="65%" dark />
        </div>
      </div>
      <div class="column q-gutter-xs q-mt-xs">
        <QSkeleton v-for="n in 4" :key="n" type="rect" height="52px" dark class="skeleton-row" />
      </div>
    </div>

    <div
      v-else-if="loadError"
      class="history-empty column items-center justify-center text-center q-mt-md"
    >
      <QIcon name="error_outline" size="28px" color="negative" />
      <span class="text-caption text-red-3 q-mt-xs">{{ loadError }}</span>
    </div>

    <template v-else-if="summary">
      <div class="kpi-grid q-mt-sm">
        <div class="kpi-card">
          <div class="row items-center justify-between no-wrap">
            <span class="kpi-card__label">{{ t('playerHistoryKpiTournaments') }}</span>
            <QIcon name="emoji_events" size="14px" class="kpi-card__icon" />
          </div>
          <div class="kpi-card__value mono-nums text-white">{{ summary.tournamentsCount }}</div>
          <div class="kpi-card__sub text-grey-5">
            {{
              summary.eventsCount > summary.tournamentsCount
                ? t('playerHistoryKpiEventsSub', { count: summary.eventsCount })
                : t('playerHistoryKpiSyncedPool', {
                    count: profile?.syncedTournamentsCount ?? 0,
                  })
            }}
          </div>
        </div>

        <div class="kpi-card">
          <div class="row items-center justify-between no-wrap">
            <span class="kpi-card__label">{{ t('playerHistoryKpiSets') }}</span>
            <span
              v-if="summary.currentStreak && summary.currentStreak.count >= 2"
              class="streak-pill mono-nums"
              :class="summary.currentStreak.kind === 'W' ? 'streak-pill--win' : 'streak-pill--loss'"
            >
              {{ summary.currentStreak.count }}{{ summary.currentStreak.kind }}
            </span>
            <QIcon v-else name="sports_esports" size="14px" class="kpi-card__icon" />
          </div>
          <div class="kpi-card__value mono-nums row items-baseline q-gutter-x-xs no-wrap">
            <span class="text-white">{{ summary.setsWon }}-{{ summary.setsLost }}</span>
            <span
              v-if="summary.winRate !== null && summary.winRate !== undefined"
              class="kpi-wr"
              :class="winRateColorClass"
            >
              {{ summary.winRate.toFixed(0) }}%
            </span>
          </div>
          <div v-if="summary.setsPlayed > 0" class="kpi-wr-bar q-mt-xs">
            <div class="kpi-wr-bar__fill" :style="{ width: `${summary.winRate ?? 0}%` }" />
          </div>
          <div v-else class="kpi-card__sub text-grey-5">—</div>
        </div>

        <div class="kpi-card">
          <div class="row items-center justify-between no-wrap">
            <span class="kpi-card__label">{{ t('playerHistoryKpiBestPlace') }}</span>
            <QIcon name="military_tech" size="14px" class="kpi-card__icon" />
          </div>
          <div class="kpi-card__value mono-nums">
            <span class="place-inline" :class="getPlacementClass(summary.bestPlacement)">
              {{ formatPlacement(summary.bestPlacement) }}
            </span>
          </div>
          <div class="kpi-card__sub text-grey-5">
            {{
              summary.avgPlacement
                ? t('playerHistoryKpiAvgPlace', { avg: summary.avgPlacement.toFixed(1) })
                : '—'
            }}
          </div>
        </div>

        <div class="kpi-card">
          <div class="row items-center justify-between no-wrap">
            <span class="kpi-card__label">{{ t('playerHistoryKpiPodiums') }}</span>
            <QIcon name="workspace_premium" size="14px" class="kpi-card__icon" />
          </div>
          <div class="kpi-card__value mono-nums row items-center q-gutter-x-xs text-white">
            <span>{{ summary.podiums }}</span>
            <span v-if="summary.firstPlaces > 0" class="trophy-chip">
              <QIcon name="emoji_events" size="13px" color="amber-4" />
              {{ summary.firstPlaces }}
            </span>
          </div>
          <div class="kpi-card__sub text-grey-5">
            {{ t('playerHistoryKpiTop8Sub', { count: summary.top8s }) }}
            <template v-if="summary.gamesWon + summary.gamesLost > 0">
              ·
              {{
                t('playerHistoryKpiGamesSub', { won: summary.gamesWon, lost: summary.gamesLost })
              }}
            </template>
          </div>
        </div>
      </div>

      <div
        v-if="recentFormSets.length > 0"
        class="form-strip row items-center justify-between no-wrap q-mt-sm"
      >
        <span class="form-strip__label">{{ t('playerHistoryRecentForm') }}</span>
        <div class="row items-center q-gutter-xs no-wrap">
          <span
            v-for="s in recentFormSets"
            :key="`form:${s.provider}:${s.tournamentSlug}:${s.setId}`"
            class="form-dot mono-nums"
            :class="s.won ? 'form-dot--win' : 'form-dot--loss'"
          >
            {{ s.won ? 'W' : 'L' }}
            <QTooltip class="glass-tooltip">
              <div class="text-caption text-weight-bold">
                {{ s.won ? 'W' : 'L' }} ({{
                  formatSetScore(s.playerScore, s.opponentScore, s.isDq)
                }}) vs {{ s.opponentGamertag }}
              </div>
              <div class="text-caption text-grey-4">
                <span v-if="s.roundText">{{ s.roundText }} · </span>{{ s.tournamentName }}
              </div>
            </QTooltip>
          </span>
        </div>
      </div>

      <div class="history-nav-segmented q-mt-sm" role="tablist">
        <button
          type="button"
          role="tab"
          :aria-selected="activeTab === 'tournaments'"
          class="history-nav-segmented__btn"
          :class="{ 'is-active': activeTab === 'tournaments' }"
          @click="activeTab = 'tournaments'"
        >
          <QIcon name="emoji_events" size="15px" />
          <span>{{ t('playerHistoryTabTournaments') }}</span>
          <span v-if="tournaments.length > 0" class="history-nav-segmented__count">
            {{ tournaments.length }}
          </span>
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="activeTab === 'matches'"
          class="history-nav-segmented__btn"
          :class="{ 'is-active': activeTab === 'matches' }"
          @click="activeTab = 'matches'"
        >
          <QIcon name="sports_esports" size="15px" />
          <span>{{ t('playerHistoryTabMatches') }}</span>
          <span v-if="recentSets.length > 0" class="history-nav-segmented__count">
            {{ recentSets.length }}
          </span>
        </button>
      </div>

      <div class="history-tab-body q-mt-sm">
        <template v-if="activeTab === 'tournaments'">
          <div
            v-if="tournaments.length === 0"
            class="history-empty column items-center text-center"
          >
            <div class="empty-icon-wrap">
              <QIcon name="emoji_events" size="26px" color="grey-5" />
            </div>
            <div class="text-caption text-grey-3 q-mt-sm">
              <template v-if="!hasAnyProviderConnected">
                {{ t('playerHistoryEmptyNoProviders') }}
              </template>
              <template v-else-if="historyStore.syncing">
                {{ t('playerHistorySyncingNow') }}
              </template>
              <template v-else-if="(profile?.syncedTournamentsCount ?? 0) === 0">
                {{ t('playerHistoryEmptyNeverSynced') }}
              </template>
              <template v-else>
                {{ t('playerHistoryEmptyNoMatches') }}
              </template>
            </div>
            <div
              v-if="
                hasAnyProviderConnected &&
                (profile?.syncedTournamentsCount ?? 0) > 0 &&
                !startggId &&
                !challongeId
              "
              class="text-caption text-grey-5 q-mt-xs"
            >
              {{ t('playerHistoryLinkHint') }}
            </div>
          </div>

          <template v-else>
            <div
              v-if="tournaments.length >= 3 || hasMultipleProviders"
              class="filter-row row items-center q-gutter-xs q-mb-sm"
            >
              <QInput
                v-model="tournamentSearch"
                dense
                outlined
                clearable
                clear-value=""
                class="col desk-field desk-field--compact filter-input"
                :placeholder="t('playerHistoryFilterTournaments')"
              >
                <template #prepend>
                  <QIcon name="search" size="15px" color="grey-5" />
                </template>
              </QInput>
              <div v-if="hasMultipleProviders" class="row items-center q-gutter-xs no-wrap">
                <button
                  type="button"
                  class="filter-pill"
                  :class="{ 'filter-pill--active': tournamentProviderFilter === 'all' }"
                  @click="tournamentProviderFilter = 'all'"
                >
                  {{ t('playerHistoryFilterAll') }}
                </button>
                <button
                  type="button"
                  class="filter-pill"
                  :class="{ 'filter-pill--active': tournamentProviderFilter === 'startgg' }"
                  @click="tournamentProviderFilter = 'startgg'"
                >
                  <img :src="startggSvgUrl" alt="start.gg" class="provider-icon" />
                </button>
                <button
                  type="button"
                  class="filter-pill"
                  :class="{ 'filter-pill--active': tournamentProviderFilter === 'challonge' }"
                  @click="tournamentProviderFilter = 'challonge'"
                >
                  <img :src="challongeIcoUrl" alt="Challonge" class="provider-icon" />
                </button>
              </div>
            </div>

            <div
              v-if="filteredTournaments.length === 0"
              class="history-empty column items-center text-center"
            >
              <QIcon name="filter_alt_off" size="24px" color="grey-6" />
              <div class="text-caption text-grey-5 q-mt-xs">
                {{ t('playerHistoryNoFilterMatches') }}
              </div>
            </div>

            <div v-else class="history-list">
              <div
                v-for="item in filteredTournaments"
                :key="item.key"
                class="tourney-row row items-center no-wrap q-gutter-x-sm"
              >
                <div class="place-badge mono-nums" :class="getPlacementClass(item.placement)">
                  {{ formatPlacement(item.placement) }}
                </div>

                <div class="col min-w-0">
                  <div class="row items-center no-wrap q-gutter-x-xs">
                    <img
                      v-if="item.provider === 'startgg'"
                      :src="startggSvgUrl"
                      alt="start.gg"
                      class="provider-icon"
                    />
                    <img
                      v-else-if="item.provider === 'challonge'"
                      :src="challongeIcoUrl"
                      alt="Challonge"
                      class="provider-icon"
                    />
                    <span class="text-caption text-weight-bold text-white ellipsis">
                      {{ item.tournamentName }}
                    </span>
                  </div>
                  <div class="text-caption text-grey-5 ellipsis tourney-meta">
                    <span v-if="item.eventName">{{ item.eventName }}</span>
                    <span v-if="item.eventName && item.gameName"> · </span>
                    <span v-if="item.gameName">{{ item.gameName }}</span>
                    <span v-if="(item.eventName || item.gameName) && item.startAt"> · </span>
                    <span v-if="item.startAt">{{ formatDate(item.startAt) }}</span>
                  </div>
                </div>

                <div class="column items-end no-wrap tourney-right">
                  <div class="row items-center no-wrap q-gutter-x-xs">
                    <span
                      v-if="getSeedDelta(item.seed, item.placement) !== null"
                      class="seed-delta mono-nums"
                      :class="
                        (getSeedDelta(item.seed, item.placement) ?? 0) > 0
                          ? 'seed-delta--up'
                          : 'seed-delta--neutral'
                      "
                    >
                      <template v-if="(getSeedDelta(item.seed, item.placement) ?? 0) > 0">
                        +{{ getSeedDelta(item.seed, item.placement) }}
                      </template>
                      <template v-else>#{{ item.seed }}</template>
                      <QTooltip class="glass-tooltip">
                        {{
                          t('playerHistorySeedVsPlaceTooltip', {
                            seed: item.seed ?? '',
                            place: formatPlacement(item.placement),
                          })
                        }}
                      </QTooltip>
                    </span>
                    <span class="text-caption text-weight-bold text-grey-2 mono-nums">
                      {{ item.setsWon }}-{{ item.setsLost }}
                    </span>
                  </div>
                  <span v-if="item.numEntrants" class="text-caption text-grey-6 mono-nums">
                    {{ t('playerHistoryEntrantsShort', { count: item.numEntrants }) }}
                  </span>
                </div>

                <QBtn
                  v-if="safeExternalUrl(item.tournamentUrl)"
                  flat
                  round
                  dense
                  size="xs"
                  icon="open_in_new"
                  color="grey-5"
                  @click="openExternalUrl(item.tournamentUrl)"
                >
                  <QTooltip class="glass-tooltip">{{ t('playerHistoryOpenTournament') }}</QTooltip>
                </QBtn>
              </div>
            </div>
          </template>
        </template>

        <template v-else>
          <div
            v-if="rivals.length === 0 && recentSets.length === 0"
            class="history-empty column items-center text-center"
          >
            <div class="empty-icon-wrap">
              <QIcon name="sports_esports" size="26px" color="grey-5" />
            </div>
            <div class="text-caption text-grey-4 q-mt-sm">
              {{ t('playerHistoryEmptySets') }}
            </div>
          </div>

          <div v-else class="column q-gutter-md">
            <div v-if="rivals.length > 0">
              <div class="section-mini-title q-mb-xs">
                {{ t('playerHistoryFrequentRivals') }}
              </div>
              <div class="history-list">
                <div
                  v-for="rival in rivals"
                  :key="rival.opponentKey"
                  class="rival-row"
                  :class="{
                    'rival-row--clickable': Boolean(findLocalPlayer(rival.opponentPlayerId)),
                  }"
                  @click="openRivalProfile(rival.opponentPlayerId)"
                >
                  <div class="row items-center no-wrap q-gutter-x-sm q-mb-xs">
                    <QAvatar size="26px" class="rival-avatar bg-grey-9 text-white">
                      <img
                        v-if="findLocalPlayer(rival.opponentPlayerId)?.avatarUrl"
                        :src="findLocalPlayer(rival.opponentPlayerId)!.avatarUrl"
                        alt=""
                        style="object-fit: cover"
                      />
                      <span v-else class="text-caption text-weight-bold">
                        {{ (rival.opponentGamertag[0] || 'P').toUpperCase() }}
                      </span>
                    </QAvatar>

                    <div class="row items-center no-wrap q-gutter-x-xs col min-w-0">
                      <img
                        v-if="findLocalPlayer(rival.opponentPlayerId)?.flagUrl"
                        :src="findLocalPlayer(rival.opponentPlayerId)!.flagUrl!"
                        alt=""
                        class="mini-flag"
                      />
                      <div class="text-caption text-weight-bold text-white ellipsis">
                        <span v-if="rival.opponentTeam" class="text-grey-5 text-weight-regular">
                          {{ rival.opponentTeam }} |
                        </span>
                        {{ rival.opponentGamertag }}
                      </div>
                    </div>

                    <div class="row items-center q-gutter-x-xs no-wrap mono-nums">
                      <span class="text-caption text-weight-bold text-positive">
                        {{ rival.wins }}W
                      </span>
                      <span class="text-caption text-grey-6">-</span>
                      <span class="text-caption text-weight-bold text-red-4">
                        {{ rival.losses }}L
                      </span>
                      <span class="text-caption text-grey-5">
                        ({{ rival.winRate.toFixed(0) }}%)
                      </span>
                      <QIcon
                        v-if="findLocalPlayer(rival.opponentPlayerId)"
                        name="chevron_right"
                        size="16px"
                        color="grey-5"
                      />
                    </div>
                  </div>
                  <div class="h2h-bar">
                    <div class="h2h-bar__win" :style="{ width: `${rival.winRate}%` }" />
                  </div>
                  <QTooltip v-if="findLocalPlayer(rival.opponentPlayerId)" class="glass-tooltip">
                    {{ t('playerHistoryOpenRivalTooltip', { name: rival.opponentGamertag }) }}
                  </QTooltip>
                </div>
              </div>
            </div>

            <div v-if="recentSets.length > 0">
              <div class="row items-center justify-between q-mb-xs">
                <div class="section-mini-title">
                  {{ t('playerHistoryRecentSets') }}
                </div>
                <div v-if="recentSets.length >= 4" class="row items-center q-gutter-xs no-wrap">
                  <button
                    type="button"
                    class="filter-pill"
                    :class="{ 'filter-pill--active': setResultFilter === 'all' }"
                    @click="setResultFilter = 'all'"
                  >
                    {{ t('playerHistoryFilterAll') }}
                  </button>
                  <button
                    type="button"
                    class="filter-pill filter-pill--win"
                    :class="{ 'filter-pill--active': setResultFilter === 'win' }"
                    @click="setResultFilter = 'win'"
                  >
                    W
                  </button>
                  <button
                    type="button"
                    class="filter-pill filter-pill--loss"
                    :class="{ 'filter-pill--active': setResultFilter === 'loss' }"
                    @click="setResultFilter = 'loss'"
                  >
                    L
                  </button>
                </div>
              </div>

              <QInput
                v-if="recentSets.length >= 5"
                v-model="setSearch"
                dense
                outlined
                clearable
                clear-value=""
                class="desk-field desk-field--compact filter-input q-mb-sm"
                :placeholder="t('playerHistoryFilterSets')"
              >
                <template #prepend>
                  <QIcon name="search" size="15px" color="grey-5" />
                </template>
              </QInput>

              <div
                v-if="filteredSets.length === 0"
                class="history-empty column items-center text-center"
              >
                <QIcon name="filter_alt_off" size="24px" color="grey-6" />
                <div class="text-caption text-grey-5 q-mt-xs">
                  {{ t('playerHistoryNoFilterMatches') }}
                </div>
              </div>

              <div v-else class="history-list">
                <div
                  v-for="s in filteredSets"
                  :key="`${s.provider}:${s.tournamentSlug}:${s.setId}`"
                  class="set-row row items-center no-wrap q-gutter-x-sm"
                  :class="[
                    s.won ? 'set-row--win' : 'set-row--loss',
                    { 'set-row--clickable': Boolean(findLocalPlayer(s.opponentPlayerId)) },
                  ]"
                  @click="openRivalProfile(s.opponentPlayerId)"
                >
                  <span
                    class="set-result-pill mono-nums"
                    :class="s.won ? 'set-result-pill--win' : 'set-result-pill--loss'"
                  >
                    {{ s.won ? 'W' : 'L' }}
                  </span>

                  <div class="col min-w-0">
                    <div class="row items-center no-wrap q-gutter-x-xs">
                      <span class="text-caption text-grey-5">vs</span>
                      <span class="text-caption text-weight-bold text-white ellipsis">
                        <span v-if="s.opponentTeam" class="text-grey-5 text-weight-regular">
                          {{ s.opponentTeam }} |
                        </span>
                        {{ s.opponentGamertag }}
                      </span>
                    </div>
                    <div class="text-caption text-grey-5 ellipsis tourney-meta">
                      <span v-if="s.roundText">{{ s.roundText }} · </span>
                      <span>{{ s.tournamentName }}</span>
                      <span v-if="s.completedAt"> · {{ formatDate(s.completedAt) }}</span>
                    </div>
                  </div>

                  <div class="set-score-badge mono-nums">
                    {{ formatSetScore(s.playerScore, s.opponentScore, s.isDq) }}
                  </div>
                </div>
              </div>
            </div>
          </div>
        </template>
      </div>
    </template>
  </div>
</template>

<style scoped>
.history-panel {
  height: 100%;
  min-width: 0;
}

.history-panel__header {
  min-height: 30px;
}

.header-icon-pill {
  width: 26px;
  height: 26px;
  border-radius: 7px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--bg-primary-transparent);
  border: 1px solid rgba(230, 107, 60, 0.35);
  flex-shrink: 0;
}

.sync-chip {
  max-width: 140px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.sync-progress {
  border-radius: 999px;
  opacity: 0.85;
}

.mono-nums {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
}

.kpi-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.kpi-card {
  padding: 10px 11px;
  border-radius: 10px;
  background: rgba(255, 255, 255, 0.03);
  border: 1px solid var(--border-subtle);
  min-width: 0;
  transition:
    border-color 0.15s ease,
    background-color 0.15s ease;
}

.kpi-card:hover {
  background: rgba(255, 255, 255, 0.045);
  border-color: var(--border-medium);
}

.kpi-card__label {
  font-size: 0.67rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: var(--text-muted);
}

.kpi-card__icon {
  color: rgba(255, 255, 255, 0.25);
}

.kpi-card__value {
  font-size: 1.12rem;
  font-weight: 700;
  line-height: 1.25;
  margin-top: 3px;
}

.kpi-card__sub {
  font-size: 0.7rem;
  margin-top: 3px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.kpi-wr {
  font-size: 0.78rem;
  font-weight: 700;
}

.kpi-wr-bar {
  height: 4px;
  border-radius: 999px;
  background: rgba(239, 68, 68, 0.35);
  overflow: hidden;
}

.kpi-wr-bar__fill {
  height: 100%;
  border-radius: 999px;
  background: linear-gradient(90deg, #22c55e, #4ade80);
  transition: width 0.25s ease;
}

.streak-pill {
  padding: 1px 6px;
  border-radius: 999px;
  font-size: 0.66rem;
  font-weight: 700;
}

.streak-pill--win {
  background: rgba(34, 197, 94, 0.16);
  color: #4ade80;
  border: 1px solid rgba(34, 197, 94, 0.35);
}

.streak-pill--loss {
  background: rgba(239, 68, 68, 0.16);
  color: #f87171;
  border: 1px solid rgba(239, 68, 68, 0.35);
}

.trophy-chip {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  font-size: 0.76rem;
  color: #fbbf24;
}

.form-strip {
  padding: 7px 10px;
  border-radius: 9px;
  background: rgba(255, 255, 255, 0.025);
  border: 1px solid var(--border-subtle);
}

.form-strip__label {
  font-size: 0.7rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-muted);
}

.form-dot {
  width: 21px;
  height: 21px;
  border-radius: 5px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 0.68rem;
  font-weight: 700;
  cursor: default;
}

.form-dot--win {
  background: rgba(34, 197, 94, 0.18);
  border: 1px solid rgba(34, 197, 94, 0.42);
  color: #4ade80;
}

.form-dot--loss {
  background: rgba(239, 68, 68, 0.18);
  border: 1px solid rgba(239, 68, 68, 0.42);
  color: #f87171;
}

.history-nav-segmented {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 2px;
  padding: 3px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.28);
  border: 1px solid var(--border-subtle);
}

.history-nav-segmented__btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  height: 30px;
  padding: 0 10px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--text-muted);
  font-size: 0.78rem;
  font-weight: 600;
  cursor: pointer;
  transition:
    background-color 0.14s ease,
    color 0.14s ease,
    border-color 0.14s ease;

  &:hover:not(.is-active) {
    color: var(--text-base);
    background: rgba(255, 255, 255, 0.04);
  }

  &.is-active {
    background: rgba(230, 107, 60, 0.16);
    border-color: rgba(230, 107, 60, 0.36);
    color: var(--text-base);
  }
}

.history-nav-segmented__count {
  font-family: var(--font-mono);
  font-size: 0.68rem;
  font-weight: 700;
  padding: 0 5px;
  min-width: 18px;
  height: 17px;
  line-height: 17px;
  text-align: center;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.08);
  color: var(--text-muted);

  .is-active & {
    background: rgba(230, 107, 60, 0.28);
    color: #fff;
  }
}

.history-tab-body {
  flex: 1 1 auto;
  min-height: 220px;
}

.filter-input :deep(.q-field__control) {
  min-height: 32px;
  height: 32px;
  font-size: 0.78rem;
}

.filter-input :deep(.q-field__marginal) {
  height: 32px;
}

.filter-pill {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 26px;
  min-width: 28px;
  padding: 0 8px;
  border-radius: 6px;
  background: rgba(255, 255, 255, 0.035);
  border: 1px solid var(--border-subtle);
  color: var(--text-muted);
  font-size: 0.72rem;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.15s ease;
}

.filter-pill:hover {
  background: rgba(255, 255, 255, 0.08);
  color: #fff;
}

.filter-pill--active {
  background: var(--bg-primary-transparent);
  border-color: var(--q-primary);
  color: #fff;
}

.filter-pill--win.filter-pill--active {
  background: rgba(34, 197, 94, 0.18);
  border-color: rgba(34, 197, 94, 0.55);
  color: #4ade80;
}

.filter-pill--loss.filter-pill--active {
  background: rgba(239, 68, 68, 0.18);
  border-color: rgba(239, 68, 68, 0.55);
  color: #f87171;
}

.history-empty {
  padding: 30px 16px;
  border-radius: 10px;
  background: rgba(255, 255, 255, 0.02);
  border: 1px dashed rgba(255, 255, 255, 0.1);
}

.empty-icon-wrap {
  width: 46px;
  height: 46px;
  border-radius: 12px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid var(--border-subtle);
}

.skeleton-row {
  border-radius: 8px;
}

.history-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.tourney-row,
.rival-row,
.set-row {
  padding: 8px 10px;
  border-radius: 9px;
  background: rgba(255, 255, 255, 0.025);
  border: 1px solid var(--border-subtle);
  transition:
    background-color 0.15s ease,
    border-color 0.15s ease;
}

.tourney-row:hover {
  background: rgba(255, 255, 255, 0.045);
  border-color: var(--border-medium);
}

.rival-row--clickable,
.set-row--clickable {
  cursor: pointer;
}

.rival-row--clickable:hover,
.set-row--clickable:hover {
  background: rgba(255, 255, 255, 0.06);
  border-color: rgba(230, 107, 60, 0.45);
}

.tourney-meta {
  font-size: 0.71rem;
  line-height: 1.3;
}

.tourney-right {
  min-width: 44px;
}

.provider-icon {
  width: 13px;
  height: 13px;
  flex-shrink: 0;
}

.mini-flag {
  width: 15px;
  height: 11px;
  border-radius: 2px;
  object-fit: cover;
  flex-shrink: 0;
}

.rival-avatar {
  border: 1px solid var(--border-subtle);
  flex-shrink: 0;
}

.seed-delta {
  padding: 0 5px;
  border-radius: 4px;
  font-size: 0.66rem;
  font-weight: 700;
}

.seed-delta--up {
  background: rgba(34, 197, 94, 0.16);
  color: #4ade80;
  border: 1px solid rgba(34, 197, 94, 0.35);
}

.seed-delta--neutral {
  background: rgba(255, 255, 255, 0.05);
  color: var(--text-muted);
}

.place-badge {
  min-width: 40px;
  height: 28px;
  padding: 0 6px;
  border-radius: 7px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 0.74rem;
  font-weight: 700;
  flex-shrink: 0;
}

.place-inline {
  font-weight: 700;
}

.place-badge--gold {
  background: rgba(251, 191, 36, 0.16);
  border: 1px solid rgba(251, 191, 36, 0.48);
  color: #fcd34d;
  box-shadow: 0 0 12px rgba(251, 191, 36, 0.12);
}

.place-inline.place-badge--gold {
  background: none;
  border: none;
  box-shadow: none;
  color: #fcd34d;
}

.place-badge--silver {
  background: rgba(203, 213, 225, 0.15);
  border: 1px solid rgba(203, 213, 225, 0.42);
  color: #e2e8f0;
}

.place-inline.place-badge--silver {
  background: none;
  border: none;
  color: #e2e8f0;
}

.place-badge--bronze {
  background: rgba(217, 119, 6, 0.18);
  border: 1px solid rgba(217, 119, 6, 0.45);
  color: #fdba74;
}

.place-inline.place-badge--bronze {
  background: none;
  border: none;
  color: #fdba74;
}

.place-badge--top8 {
  background: rgba(56, 189, 248, 0.14);
  border: 1px solid rgba(56, 189, 248, 0.35);
  color: #7dd3fc;
}

.place-inline.place-badge--top8 {
  background: none;
  border: none;
  color: #7dd3fc;
}

.place-badge--default {
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid rgba(255, 255, 255, 0.12);
  color: #cbd5e1;
}

.place-inline.place-badge--default {
  background: none;
  border: none;
  color: #fff;
}

.place-badge--muted {
  background: rgba(255, 255, 255, 0.03);
  border: 1px solid rgba(255, 255, 255, 0.08);
  color: #64748b;
}

.place-inline.place-badge--muted {
  background: none;
  border: none;
  color: #64748b;
}

.section-mini-title {
  font-size: 0.7rem;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: var(--text-muted);
}

.h2h-bar {
  height: 5px;
  border-radius: 999px;
  background: rgba(239, 68, 68, 0.42);
  overflow: hidden;
}

.h2h-bar__win {
  height: 100%;
  border-radius: 999px;
  background: linear-gradient(90deg, #22c55e, #4ade80);
  transition: width 0.25s ease;
}

.set-row {
  border-left-width: 3px;
}

.set-row--win {
  border-left-color: #22c55e;
}

.set-row--loss {
  border-left-color: #ef4444;
}

.set-result-pill {
  width: 22px;
  height: 22px;
  border-radius: 5px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 0.72rem;
  font-weight: 800;
  flex-shrink: 0;
}

.set-result-pill--win {
  background: rgba(34, 197, 94, 0.14);
  color: #4ade80;
}

.set-result-pill--loss {
  background: rgba(239, 68, 68, 0.14);
  color: #f87171;
}

.set-score-badge {
  padding: 3px 8px;
  border-radius: 6px;
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid rgba(255, 255, 255, 0.08);
  font-size: 0.75rem;
  font-weight: 700;
  color: #f1f5f9;
  flex-shrink: 0;
}

.min-w-0 {
  min-width: 0;
}
</style>
