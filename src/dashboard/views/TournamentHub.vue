<script setup lang="ts">
import { useHead } from '@unhead/vue';
import { ref, computed, nextTick, onUnmounted, watch } from 'vue';
import challongeIcoUrl from '../assets/challonge.ico';
import startggSvgUrl from '../assets/startgg.svg';
import BracketMatchCard from '../components/tournament/BracketMatchCard.vue';
import BracketTreeView from '../components/tournament/BracketTreeView.vue';
import TournamentSwitcherMenu from '../components/tournament/TournamentSwitcherMenu.vue';
import ReportHistoryDialog from '../components/tournament/ReportHistoryDialog.vue';
import TournamentManageTab from '../components/tournament/TournamentManageTab.vue';
import TournamentParticipantsTab from '../components/tournament/TournamentParticipantsTab.vue';
import TournamentSetupDialog from '../components/tournament/TournamentSetupDialog.vue';
import TournamentStandingsTab from '../components/tournament/TournamentStandingsTab.vue';
import TournamentStationsTab from '../components/tournament/TournamentStationsTab.vue';
import TournamentStreamQueueTab from '../components/tournament/TournamentStreamQueueTab.vue';
import { useConfirmDialog } from '../composables/useConfirmDialog';
import { useDashboardUi } from '../composables/useDashboardUi';
import { useProviderIntegrations } from '../composables/useIntegration';
import { findBracketPlayerId } from '../composables/useMatchCoverage';
import { useNotify } from '../composables/useNotify';
import {
  STATION_FILTER_ALL,
  STATION_FILTER_STREAM,
  useBracketStore,
  type SavedTournamentEntry,
} from '../stores/bracket';
import { usePlayersStore } from '../stores/players';
import {
  buildBusyPlayerIndex,
  getMatchAvailability,
  type MatchAvailabilityResult,
} from '../util/player-availability';
import { matchesQuickSearch, matchesStationFilter } from '../util/quick-matches';
import { MATCH_FORMAT_PRESETS } from '../util/match-format';
import { TOUR_DEMO_TOURNAMENT_MATCHES, TOUR_DEMO_TOURNAMENT_NAME } from '../util/tour-demo-data';
import { t } from '../i18n';
import type { BracketSet, TournamentStateAction } from '@/types';

defineOptions({ name: 'TournamentHubView' });

useHead(() => ({ title: t('menuTournament') }));

const bracketStore = useBracketStore();
const playersStore = usePlayersStore();
const ux = useDashboardUi();
const { confirmAction } = useConfirmDialog();
const { notifySuccess, notifyError, notifyInfo } = useNotify();

const { startgg, challonge } = useProviderIntegrations(playersStore);

watch(
  () => startgg.selectedTournamentSlug,
  (slug) => {
    if (
      slug &&
      bracketStore.provider === 'startgg' &&
      bracketStore.startggTournamentSlug !== slug
    ) {
      bracketStore.fetchStartggEvents(slug);
    }
  },
);

watch(
  () => challonge.selectedTournamentSlug,
  (slug) => {
    if (
      slug &&
      bracketStore.provider === 'challonge' &&
      bracketStore.challongeTournamentSlug !== slug
    ) {
      bracketStore.fetchChallongeMatches(slug);
    }
  },
);

watch(
  () => bracketStore.startggTournamentSlug,
  (slug) => {
    if (slug && startgg.selectedTournamentSlug !== slug) {
      startgg.selectedTournamentSlug = slug;
    }
  },
  { immediate: true },
);

watch(
  () => bracketStore.challongeTournamentSlug,
  (slug) => {
    if (slug && challonge.selectedTournamentSlug !== slug) {
      challonge.selectedTournamentSlug = slug;
    }
  },
  { immediate: true },
);

type HubTab = 'matches' | 'streamQueue' | 'stations' | 'participants' | 'standings' | 'manage';

const showOnlyPlayable = ref(true);
const showOnlyReady = ref(false);
const hideCompleted = ref(false);
const searchQuery = ref('');
const viewMode = ref<'grid' | 'bracket'>('grid');
const activeHubTab = ref<HubTab>('matches');

const hasRealPinnedTournament = computed(() => bracketStore.attached.provider !== null);
const isTourDemo = computed(
  () =>
    ux.activeTourId.value === 'tournament' &&
    (!hasRealPinnedTournament.value || bracketStore.matches.length === 0),
);
const sourceMatches = computed<readonly BracketSet[]>(() =>
  isTourDemo.value ? TOUR_DEMO_TOURNAMENT_MATCHES : bracketStore.matches,
);

const busyPlayerIndex = computed(() =>
  buildBusyPlayerIndex(
    sourceMatches.value as BracketSet[],
    bracketStore.activeMatchId,
    bracketStore.stationAssignments,
  ),
);

const availabilityByMatchId = computed(() => {
  const map = new Map<string, MatchAvailabilityResult>();
  for (const match of sourceMatches.value) {
    map.set(match.id, getMatchAvailability(match, busyPlayerIndex.value));
  }
  return map;
});

const getCardAvailability = (match: BracketSet) => availabilityByMatchId.value.get(match.id);

const isSearchActive = computed(
  () =>
    searchQuery.value.trim().length > 0 ||
    bracketStore.selectedStationFilter !== STATION_FILTER_ALL,
);
const isMatchHighlighted = (match: BracketSet) => {
  const { stationName, streamName } = bracketStore.getMatchStationAndStream(match);
  return (
    matchesStationFilter(bracketStore.selectedStationFilter, stationName, streamName) &&
    matchesQuickSearch(match, searchQuery.value, streamName, stationName)
  );
};

const hubStationFilterOptions = computed(() => [
  { label: t('stationFilterAll'), value: STATION_FILTER_ALL },
  ...(bracketStore.provider === 'startgg'
    ? [{ label: t('stationFilterStreamOnly'), value: STATION_FILTER_STREAM }]
    : []),
  ...bracketStore.availableStationFilters.map((name) => ({ label: name, value: name })),
]);

watch(
  () => bracketStore.provider,
  (newProvider) => {
    if (newProvider !== 'startgg' && activeHubTab.value === 'streamQueue') {
      activeHubTab.value = 'matches';
    }
    if (newProvider !== 'challonge' && activeHubTab.value === 'manage') {
      activeHubTab.value = 'matches';
    }
  },
);

watch(activeHubTab, (newTab) => {
  if (newTab === 'streamQueue' && bracketStore.provider === 'startgg') {
    void bracketStore.fetchStartggStreamQueue();
  }
});

const filteredMatches = computed(() => {
  let matches = [...sourceMatches.value];
  if (showOnlyPlayable.value) {
    matches = matches.filter((m: BracketSet) => {
      const isPlayable = Boolean(m.player1?.id && m.player2?.id);
      return (
        isPlayable || m.state === 'in_progress' || m.state === 'called' || m.state === 'completed'
      );
    });
  }
  if (showOnlyReady.value) {
    matches = matches.filter(
      (m: BracketSet) => availabilityByMatchId.value.get(m.id)?.status === 'ready',
    );
  }
  if (hideCompleted.value) {
    matches = matches.filter((m: BracketSet) => m.state !== 'completed');
  }
  return matches;
});

const getGridCardOrder = (match: BracketSet): number => {
  if (bracketStore.activeMatchId && match.id === bracketStore.activeMatchId) return 0;
  if (match.state === 'in_progress') return 1;
  if (match.state === 'called') return 2;
  if (match.state === 'pending') {
    return availabilityByMatchId.value.get(match.id)?.status === 'busy' ? 4 : 3;
  }
  return 5;
};

const newPlayableMatchIdSet = computed(() => new Set(bracketStore.newPlayableMatchIds));

const gridMatches = computed(() => {
  if (activeHubTab.value !== 'matches' || viewMode.value !== 'grid') return [];
  const searched = isSearchActive.value
    ? filteredMatches.value.filter(isMatchHighlighted)
    : filteredMatches.value;

  const reversed = [...searched].reverse();
  return reversed.sort((a, b) => getGridCardOrder(a) - getGridCardOrder(b));
});

const hasActiveBracketFilter = computed(
  () => showOnlyPlayable.value || showOnlyReady.value || hideCompleted.value,
);

const bracketHighlightedIds = computed(() => {
  if (!isSearchActive.value) return new Set<string>();
  const ids = new Set<string>();
  for (const match of bracketStore.matches) {
    if (isMatchHighlighted(match)) ids.add(match.id);
  }
  return ids;
});

const bracketDimmedIds = computed(() => {
  if (!isSearchActive.value && !hasActiveBracketFilter.value) return new Set<string>();
  const visibleIds = new Set(filteredMatches.value.map((m) => m.id));
  const ids = new Set<string>();
  for (const match of bracketStore.matches) {
    const passesFilter = !hasActiveBracketFilter.value || visibleIds.has(match.id);
    const passesSearch = !isSearchActive.value || isMatchHighlighted(match);
    if (!passesFilter || !passesSearch) {
      ids.add(match.id);
    }
  }
  return ids;
});

const hasPinnedTournament = computed(() => hasRealPinnedTournament.value || isTourDemo.value);
const isStartgg = computed(
  () => bracketStore.provider === 'startgg' || (isTourDemo.value && !hasRealPinnedTournament.value),
);
const isChallonge = computed(() => bracketStore.provider === 'challonge');

const hasAnyApiAccount = computed(() => startgg.hasTokenConfigured || challonge.hasTokenConfigured);

const recentSavedTournaments = computed(() => bracketStore.savedTournaments.slice(0, 4));

const streamQueueCount = computed(() =>
  bracketStore.streamQueue.reduce((acc, i) => acc + (i.sets?.length || 0), 0),
);

const matchStats = computed(() => {
  let live = 0;
  let ready = 0;
  let completed = 0;
  for (const m of sourceMatches.value) {
    if (m.state === 'completed') completed += 1;
    else if (m.state === 'in_progress' || m.state === 'called') live += 1;
    else if (availabilityByMatchId.value.get(m.id)?.status === 'ready') ready += 1;
  }
  return { live, ready, completed, total: sourceMatches.value.length };
});

const challongeStateChip = computed<{ label: string; cls: string } | null>(() => {
  if (!isChallonge.value || !bracketStore.challongeDetails?.state) return null;
  const st = bracketStore.challongeDetails.state;
  if (st === 'pending') return { label: t('challongeStatePending'), cls: 'app-chip--neutral' };
  if (st === 'checking_in' || st === 'checked_in')
    return { label: t('challongeStateCheckIn'), cls: 'app-chip--warning' };
  if (st === 'underway' || st === 'group_stages_underway')
    return { label: t('challongeStateUnderway'), cls: 'app-chip--primary' };
  if (st === 'awaiting_review')
    return { label: t('challongeStateAwaitingReview'), cls: 'app-chip--warning' };
  if (st === 'complete') return { label: t('challongeStateComplete'), cls: 'app-chip--positive' };
  return { label: st, cls: 'app-chip--neutral' };
});

const challongeQuickAction = computed<{
  action: TournamentStateAction;
  label: string;
  icon: string;
  color: string;
} | null>(() => {
  if (!isChallonge.value || !bracketStore.challongeDetails?.state) return null;
  const st = bracketStore.challongeDetails.state;
  if (st === 'pending') {
    return {
      action: 'start',
      label: t('challongeBtnStartTournament'),
      icon: 'play_arrow',
      color: 'primary',
    };
  }
  if (st === 'checking_in') {
    return {
      action: 'process_check_in',
      label: t('challongeBtnProcessCheckIn'),
      icon: 'how_to_reg',
      color: 'primary',
    };
  }
  if (st === 'awaiting_review') {
    return {
      action: 'finalize',
      label: t('challongeBtnFinalizeTournament'),
      icon: 'emoji_events',
      color: 'positive',
    };
  }
  return null;
});

const isRunningQuickState = ref(false);
const handleQuickChallongeState = async (action: TournamentStateAction) => {
  const slug = bracketStore.challongeTournamentSlug || bracketStore.attached.tournamentSlug;
  if (!slug) return;
  const label =
    action === 'start'
      ? t('challongeActionStart')
      : action === 'process_check_in'
        ? t('challongeActionProcessCheckIn')
        : t('challongeActionFinalize');
  const confirmed = await confirmAction({
    title: t('challongeConfirmStateTitle'),
    message: t('challongeConfirmStateMsg', { action: label }),
    cancelLabel: t('cancel'),
    confirmLabel: t('dialogConfirm'),
  });
  if (!confirmed) return;

  isRunningQuickState.value = true;
  try {
    await bracketStore.changeChallongeTournamentState(slug, action);
  } finally {
    isRunningQuickState.value = false;
  }
};

const canInlineRefresh = computed(
  () =>
    (bracketStore.provider === 'startgg' && Boolean(bracketStore.startggGroupId)) ||
    (bracketStore.provider === 'challonge' &&
      Boolean(challonge.selectedTournamentSlug || bracketStore.attached.tournamentSlug)),
);

const pinnedTournamentName = computed(() => {
  if (isTourDemo.value && !hasRealPinnedTournament.value) return TOUR_DEMO_TOURNAMENT_NAME;
  if (bracketStore.pinnedTournamentName) return bracketStore.pinnedTournamentName;
  const slug = bracketStore.attached.tournamentSlug;
  if (!slug) return '';
  if (bracketStore.attached.provider === 'startgg') {
    return startgg.tournamentOptions.find((o) => o.value === slug)?.label || slug;
  }
  if (bracketStore.attached.provider === 'challonge') {
    return challonge.tournamentOptions.find((o) => o.value === slug)?.label || slug;
  }
  return slug;
});

const isSetupDialogOpen = ref(false);
const isHistoryDialogOpen = ref(false);
const isSyncingProfiles = ref(false);

const unresolvedPlayersCount = computed(() => {
  const prov = bracketStore.attached.provider;
  if (!prov) return 0;
  const missingKeys = new Set<string>();
  for (const match of bracketStore.matches) {
    if (match.state === 'completed') continue;
    for (const sidePlayer of [match.player1, match.player2]) {
      if (!sidePlayer?.id && !sidePlayer?.gamertag) continue;
      if (!findBracketPlayerId(sidePlayer, playersStore, prov)) {
        missingKeys.add(sidePlayer.id || sidePlayer.gamertag.trim().toLowerCase());
      }
    }
  }
  return missingKeys.size;
});

const handleSyncProfiles = async (silent = false) => {
  const prov = bracketStore.attached.provider;
  const slug = bracketStore.attached.tournamentSlug;
  if (!prov || !slug || isSyncingProfiles.value) return;

  isSyncingProfiles.value = true;
  try {
    const integration = prov === 'startgg' ? startgg : challonge;
    const targetTournament = integration.selectedTournamentOption ?? {
      slug,
      name: pinnedTournamentName.value || slug,
    };
    const result = await integration.syncAndEnrichPlayers(targetTournament, { silent: true });
    if (!silent) {
      if (result.added > 0 || result.updated > 0) {
        notifySuccess(t('profilesSyncSuccess', result));
      } else {
        notifyInfo(t('profilesSyncUpToDate'));
      }
    }
  } catch {
    if (!silent) {
      notifyError(t('profilesSyncFailed'));
    }
  } finally {
    isSyncingProfiles.value = false;
  }
};

const handleInlineRefresh = async () => {
  await bracketStore.refreshActiveBracket({ includeStreamQueue: true });
  if (isChallonge.value) {
    void bracketStore.fetchChallongeTournamentDetails(undefined, { silent: true });
  } else if (isStartgg.value) {
    void bracketStore.fetchStartggTournamentDetails(undefined, { silent: true });
  }
  if (unresolvedPlayersCount.value > 0) {
    void handleSyncProfiles(true);
  }
};

const hubFormatButtonLabel = computed(() => {
  const pref = bracketStore.matchFormatPreference;
  if (pref === 'auto') {
    return `${t('matchFormatAuto')} · Bo${bracketStore.activeMatchFormat.bestOf}`;
  }
  return `Bo${bracketStore.activeMatchFormat.bestOf} (${t('matchFormatFtLabel', { wins: bracketStore.activeMatchFormat.targetWins })})`;
});

const handleQuickSwitch = async (entry: SavedTournamentEntry) => {
  await bracketStore.quickSwitchTournament(entry);
  if (unresolvedPlayersCount.value > 0) {
    void handleSyncProfiles(true);
  }
};

let tourTimer: ReturnType<typeof setTimeout> | null = null;

watch(
  () =>
    hasRealPinnedTournament.value && activeHubTab.value === 'matches' && !isSetupDialogOpen.value,
  (ready) => {
    if (tourTimer !== null) {
      clearTimeout(tourTimer);
      tourTimer = null;
    }
    if (!ready || ux.hasCompletedTour('tournament')) return;
    void nextTick(() => {
      tourTimer = setTimeout(() => {
        tourTimer = null;
        ux.maybeAutoStartTour('tournament');
      }, 380);
    });
  },
  { immediate: true },
);

onUnmounted(() => {
  if (tourTimer !== null) {
    clearTimeout(tourTimer);
    tourTimer = null;
  }
});
</script>

<template>
  <QPage class="app-page">
    <QBanner v-if="bracketStore.error" class="bg-negative text-white q-mb-md rounded-borders">
      <template #avatar>
        <QIcon name="error" color="white" />
      </template>
      {{ bracketStore.error }}
    </QBanner>

    <div class="bracket-content app-page__inner">
      <TournamentSetupDialog
        v-model="isSetupDialogOpen"
        v-model:startgg-slug="startgg.selectedTournamentSlug"
        v-model:challonge-slug="challonge.selectedTournamentSlug"
        :startgg="startgg"
        :challonge="challonge"
        @pinned="activeHubTab = 'matches'"
      />

      <QCard class="glass-panel card-accent-top matches-card full-width dashboard-stagger-1">
        <QCardSection>
          <div class="hub-header-stack q-mb-md">
            <div
              class="row items-center justify-between panel-header hub-header-top q-pb-sm q-gutter-sm wrap"
            >
              <div class="row items-center q-gutter-x-sm min-w-0 wrap">
                <img
                  v-if="hasPinnedTournament"
                  :src="isStartgg ? startggSvgUrl : challongeIcoUrl"
                  :alt="isStartgg ? 'start.gg' : 'Challonge'"
                  class="hub-provider-icon"
                />
                <div class="text-h6 text-weight-bold text-base ellipsis hub-title-text">
                  {{ hasPinnedTournament ? pinnedTournamentName : t('menuTournament') }}
                </div>

                <span v-if="challongeStateChip" class="app-chip" :class="challongeStateChip.cls">
                  {{ challongeStateChip.label }}
                </span>

                <span
                  v-else-if="isStartgg && bracketStore.startggDetails?.numAttendees"
                  class="app-chip app-chip--neutral app-chip--mono"
                >
                  <QIcon name="groups" size="13px" />
                  {{ bracketStore.startggDetails.numAttendees }}
                </span>

                <QBtn
                  v-if="hasPinnedTournament && bracketStore.pinnedTournamentUrl"
                  tag="a"
                  :href="bracketStore.pinnedTournamentUrl"
                  target="_blank"
                  rel="noopener noreferrer"
                  flat
                  round
                  dense
                  size="sm"
                  icon="open_in_new"
                  color="grey-5"
                  class="subtle-action-btn"
                >
                  <QTooltip class="glass-tooltip">
                    {{ t('hubOpenExternalTooltip') }}
                  </QTooltip>
                </QBtn>
              </div>

              <div
                v-if="hasPinnedTournament"
                class="row items-center q-gutter-x-xs wrap"
                data-tour="tournament-header-actions"
              >
                <QBtn
                  v-if="bracketStore.savedTournaments.length > 0"
                  outline
                  dense
                  no-caps
                  color="primary"
                  icon="swap_horiz"
                  :label="t('quickSwitchTournament')"
                  class="subtle-action-btn"
                >
                  <QTooltip class="glass-tooltip">
                    {{ t('quickSwitchTooltip') }}
                  </QTooltip>
                  <TournamentSwitcherMenu @select="handleQuickSwitch" />
                </QBtn>

                <QBtn
                  outline
                  dense
                  no-caps
                  color="grey-4"
                  icon="settings"
                  :label="t('tournamentBtnChange')"
                  class="subtle-action-btn"
                  @click="isSetupDialogOpen = true"
                />

                <QBtn
                  flat
                  round
                  dense
                  icon="person_add"
                  :color="unresolvedPlayersCount > 0 ? 'warning' : 'grey-4'"
                  :loading="isSyncingProfiles"
                  class="subtle-action-btn"
                  @click="handleSyncProfiles(false)"
                >
                  <QBadge
                    v-if="unresolvedPlayersCount > 0"
                    color="warning"
                    text-color="dark"
                    floating
                    rounded
                  >
                    {{ unresolvedPlayersCount }}
                  </QBadge>
                  <QTooltip class="glass-tooltip">
                    {{ t('profilesSyncBtn') }}
                  </QTooltip>
                </QBtn>

                <QBtn
                  flat
                  round
                  dense
                  icon="history"
                  color="grey-4"
                  class="subtle-action-btn"
                  @click="isHistoryDialogOpen = true"
                >
                  <QBadge
                    v-if="bracketStore.combinedReportHistory.length > 0"
                    color="primary"
                    floating
                    rounded
                  >
                    {{ bracketStore.combinedReportHistory.length }}
                  </QBadge>
                  <QTooltip class="glass-tooltip">
                    {{ t('reportHistoryTitle') }}
                  </QTooltip>
                </QBtn>

                <QBtn
                  v-if="canInlineRefresh"
                  icon="refresh"
                  flat
                  round
                  dense
                  :loading="bracketStore.loading"
                  class="subtle-action-btn"
                  @click="handleInlineRefresh"
                >
                  <QTooltip class="glass-tooltip">
                    {{ t('tooltipRefreshMatches') }}
                  </QTooltip>
                </QBtn>

                <QBtn flat round dense icon="more_vert" color="grey-5" class="subtle-action-btn">
                  <QMenu auto-close class="glass-panel glass-dropdown">
                    <QList dense style="min-width: 190px">
                      <QItem clickable @click="bracketStore.detachTournament()">
                        <QItemSection avatar>
                          <QIcon name="link_off" color="negative" size="18px" />
                        </QItemSection>
                        <QItemSection class="text-negative">
                          {{ t('tournamentBtnDetach') }}
                        </QItemSection>
                      </QItem>
                    </QList>
                  </QMenu>
                </QBtn>
              </div>
            </div>

            <div
              v-if="hasPinnedTournament"
              class="hub-nav-segmented"
              role="tablist"
              data-tour="tournament-tabs"
            >
              <button
                type="button"
                role="tab"
                :aria-selected="activeHubTab === 'matches'"
                class="hub-nav-segmented__btn"
                :class="{ 'is-active': activeHubTab === 'matches' }"
                @click="activeHubTab = 'matches'"
              >
                <QIcon name="account_tree" size="15px" />
                <span>{{ t('bracketMatches') }}</span>
                <span v-if="matchStats.total > 0" class="hub-nav-segmented__count">
                  {{ matchStats.completed }}/{{ matchStats.total }}
                </span>
              </button>

              <button
                v-if="isStartgg"
                type="button"
                role="tab"
                :aria-selected="activeHubTab === 'streamQueue'"
                class="hub-nav-segmented__btn"
                :class="{ 'is-active': activeHubTab === 'streamQueue' }"
                @click="activeHubTab = 'streamQueue'"
              >
                <QIcon name="live_tv" size="15px" />
                <span>{{ t('streamQueueTitle') }}</span>
                <span
                  v-if="streamQueueCount > 0"
                  class="hub-nav-segmented__count"
                  :class="{ 'is-highlighted': bracketStore.newStreamQueueSetIds.length > 0 }"
                >
                  {{ streamQueueCount }}
                </span>
              </button>

              <button
                type="button"
                role="tab"
                :aria-selected="activeHubTab === 'stations'"
                class="hub-nav-segmented__btn"
                :class="{ 'is-active': activeHubTab === 'stations' }"
                @click="activeHubTab = 'stations'"
              >
                <QIcon name="desktop_windows" size="15px" />
                <span>{{ t('hubTabStations') }}</span>
                <span
                  v-if="bracketStore.tournamentStations.length > 0"
                  class="hub-nav-segmented__count"
                >
                  {{ bracketStore.tournamentStations.length }}
                </span>
              </button>

              <button
                type="button"
                role="tab"
                :aria-selected="activeHubTab === 'participants'"
                class="hub-nav-segmented__btn"
                :class="{ 'is-active': activeHubTab === 'participants' }"
                @click="activeHubTab = 'participants'"
              >
                <QIcon name="groups" size="15px" />
                <span>{{ t('hubTabParticipants') }}</span>
                <span
                  v-if="
                    isChallonge &&
                    (bracketStore.challongeParticipants.length ||
                      bracketStore.challongeDetails?.participantsCount)
                  "
                  class="hub-nav-segmented__count"
                >
                  {{
                    bracketStore.challongeParticipants.length ||
                    bracketStore.challongeDetails?.participantsCount
                  }}
                </span>
              </button>

              <button
                type="button"
                role="tab"
                :aria-selected="activeHubTab === 'standings'"
                class="hub-nav-segmented__btn"
                :class="{ 'is-active': activeHubTab === 'standings' }"
                @click="activeHubTab = 'standings'"
              >
                <QIcon name="emoji_events" size="15px" />
                <span>{{ t('standingsTitle') }}</span>
              </button>

              <button
                v-if="isChallonge"
                type="button"
                role="tab"
                :aria-selected="activeHubTab === 'manage'"
                class="hub-nav-segmented__btn"
                :class="{ 'is-active': activeHubTab === 'manage' }"
                @click="activeHubTab = 'manage'"
              >
                <QIcon name="tune" size="15px" />
                <span>{{ t('hubTabManage') }}</span>
              </button>
            </div>
          </div>

          <div
            v-if="!hasPinnedTournament"
            class="column items-center justify-center q-py-xl text-center hub-empty-state"
          >
            <QIcon
              name="account_tree"
              size="60px"
              color="primary"
              class="q-mb-md"
              style="opacity: 0.8"
            />
            <div class="text-h6 text-weight-bold q-mb-xs">
              {{ t('hubEmptyTitle') }}
            </div>
            <div class="text-body2 text-grey-5 q-mb-lg" style="max-width: 480px">
              {{
                hasAnyApiAccount
                  ? t('hubEmptySubtitleConnected')
                  : t('hubEmptySubtitleDisconnected')
              }}
            </div>
            <div class="row items-center justify-center q-gutter-sm wrap">
              <QBtn
                v-if="hasAnyApiAccount"
                unelevated
                no-caps
                color="primary"
                icon="add"
                :label="t('hubEmptyCtaAttach')"
                class="primary-action-btn"
                @click="isSetupDialogOpen = true"
              />
              <QBtn
                v-else
                unelevated
                no-caps
                color="primary"
                icon="hub"
                :label="t('hubEmptyCtaConnect')"
                class="primary-action-btn"
                @click="ux.openSettings('integrations')"
              />
              <QBtn
                v-if="hasAnyApiAccount && bracketStore.savedTournaments.length > 0"
                outline
                no-caps
                color="primary"
                icon="swap_horiz"
                :label="t('quickSwitchTournament')"
                class="subtle-action-btn"
              >
                <TournamentSwitcherMenu @select="handleQuickSwitch" />
              </QBtn>
            </div>

            <div
              v-if="hasAnyApiAccount && recentSavedTournaments.length > 0"
              class="q-mt-lg column items-center q-gutter-xs"
            >
              <div class="text-caption text-grey-6">
                {{ t('hubEmptyRecentTitle') }}
              </div>
              <div class="row items-center justify-center q-gutter-xs wrap">
                <QBtn
                  v-for="entry in recentSavedTournaments"
                  :key="`empty-${entry.key}`"
                  outline
                  dense
                  no-caps
                  size="sm"
                  color="grey-4"
                  :icon="entry.isFavorite ? 'star' : 'history'"
                  :label="entry.name"
                  class="subtle-action-btn"
                  @click="handleQuickSwitch(entry)"
                />
              </div>
            </div>
          </div>

          <template v-else>
            <TournamentStreamQueueTab v-if="activeHubTab === 'streamQueue' && isStartgg" />
            <TournamentStationsTab v-else-if="activeHubTab === 'stations'" />
            <TournamentParticipantsTab
              v-else-if="activeHubTab === 'participants'"
              @sync-profiles="handleSyncProfiles(false)"
            />
            <TournamentStandingsTab v-else-if="activeHubTab === 'standings'" />
            <TournamentManageTab v-else-if="activeHubTab === 'manage' && isChallonge" />

            <template v-else>
              <div
                class="quick-context-bar row items-center justify-between q-mb-md wrap"
                data-tour="tournament-context"
              >
                <div v-if="isStartgg" class="quick-context-group row items-center wrap">
                  <QSelect
                    v-if="bracketStore.events.length > 0"
                    :model-value="bracketStore.startggEventId"
                    :options="bracketStore.events"
                    option-value="id"
                    option-label="name"
                    emit-value
                    map-options
                    dense
                    options-dense
                    outlined
                    color="primary"
                    :label="t('bracketEvent')"
                    popup-content-class="glass-panel glass-dropdown"
                    class="desk-field desk-field--compact quick-context-select"
                    @update:model-value="bracketStore.switchStartggEvent"
                  />
                  <QSelect
                    v-if="bracketStore.phases.length > 1"
                    :model-value="bracketStore.startggPhaseId"
                    :options="bracketStore.phases"
                    option-value="id"
                    option-label="name"
                    emit-value
                    map-options
                    dense
                    options-dense
                    outlined
                    color="primary"
                    :label="t('bracketPhase')"
                    popup-content-class="glass-panel glass-dropdown"
                    class="desk-field desk-field--compact quick-context-select"
                    @update:model-value="bracketStore.switchStartggPhase"
                  />
                  <QSelect
                    v-if="bracketStore.groups.length > 1"
                    :model-value="bracketStore.startggGroupId"
                    :options="bracketStore.groups"
                    option-value="id"
                    option-label="name"
                    emit-value
                    map-options
                    dense
                    options-dense
                    outlined
                    color="primary"
                    :label="t('bracketPool')"
                    popup-content-class="glass-panel glass-dropdown"
                    class="desk-field desk-field--compact quick-context-select"
                    @update:model-value="bracketStore.switchStartggGroup"
                  />
                </div>

                <div v-else class="quick-context-group row items-center wrap">
                  <div class="quick-context-stats row items-center wrap">
                    <span
                      v-if="matchStats.live > 0"
                      class="app-chip app-chip--warning app-chip--mono"
                    >
                      {{ t('hubStatsLive', { count: matchStats.live }) }}
                    </span>
                    <span
                      v-if="matchStats.ready > 0"
                      class="app-chip app-chip--positive app-chip--mono"
                    >
                      {{ t('hubStatsReady', { count: matchStats.ready }) }}
                    </span>
                    <span
                      v-if="matchStats.total > 0"
                      class="app-chip app-chip--neutral app-chip--mono"
                    >
                      {{
                        t('hubStatsProgress', {
                          completed: matchStats.completed,
                          total: matchStats.total,
                        })
                      }}
                    </span>
                    <span
                      v-else-if="bracketStore.challongeDetails?.tournamentType"
                      class="text-caption text-grey-5 text-capitalize"
                    >
                      {{ bracketStore.challongeDetails.tournamentType }}
                    </span>
                  </div>

                  <QBtn
                    v-if="challongeQuickAction"
                    unelevated
                    dense
                    no-caps
                    size="sm"
                    :color="challongeQuickAction.color"
                    :icon="challongeQuickAction.icon"
                    :label="challongeQuickAction.label"
                    :loading="isRunningQuickState"
                    class="primary-action-btn"
                    @click="handleQuickChallongeState(challongeQuickAction.action)"
                  />
                </div>

                <div class="quick-context-group row items-center wrap">
                  <div
                    v-if="isStartgg && matchStats.total > 0"
                    class="quick-context-stats row items-center wrap"
                  >
                    <span
                      v-if="matchStats.live > 0"
                      class="app-chip app-chip--warning app-chip--mono"
                    >
                      {{ t('hubStatsLive', { count: matchStats.live }) }}
                    </span>
                    <span
                      v-if="matchStats.ready > 0"
                      class="app-chip app-chip--positive app-chip--mono"
                    >
                      {{ t('hubStatsReady', { count: matchStats.ready }) }}
                    </span>
                  </div>

                  <QBtn
                    outline
                    dense
                    no-caps
                    size="sm"
                    :color="
                      bracketStore.matchFormatPreference !== 'auto' ||
                      bracketStore.activeMatchFormat.bestOf >= 5
                        ? 'primary'
                        : 'grey-4'
                    "
                    icon="emoji_events"
                    icon-right="arrow_drop_down"
                    :label="hubFormatButtonLabel"
                    class="subtle-action-btn quick-format-btn"
                  >
                    <QTooltip class="glass-tooltip">
                      {{
                        t('matchFormatBadgeTooltip', {
                          bestOf: bracketStore.activeMatchFormat.bestOf,
                          wins: bracketStore.activeMatchFormat.targetWins,
                        })
                      }}
                    </QTooltip>
                    <QMenu class="glass-panel glass-dropdown">
                      <QList dense style="min-width: 150px">
                        <QItem
                          v-close-popup
                          clickable
                          :active="bracketStore.matchFormatPreference === 'auto'"
                          active-class="text-primary text-weight-bold"
                          @click="bracketStore.setTournamentMatchFormat('auto')"
                        >
                          <QItemSection>{{ t('matchFormatAuto') }} (Bo3/Bo5)</QItemSection>
                          <QItemSection v-if="bracketStore.matchFormatPreference === 'auto'" side>
                            <QIcon name="check" size="14px" color="primary" />
                          </QItemSection>
                        </QItem>
                        <QSeparator />
                        <QItem
                          v-for="preset in MATCH_FORMAT_PRESETS"
                          :key="preset.preference"
                          v-close-popup
                          clickable
                          :active="bracketStore.matchFormatPreference === preset.preference"
                          active-class="text-primary text-weight-bold"
                          @click="bracketStore.setTournamentMatchFormat(preset.preference)"
                        >
                          <QItemSection>
                            Bo{{ preset.bestOf }} ·
                            {{ t('matchFormatFtLabel', { wins: preset.targetWins }) }}
                          </QItemSection>
                          <QItemSection
                            v-if="bracketStore.matchFormatPreference === preset.preference"
                            side
                          >
                            <QIcon name="check" size="14px" color="primary" />
                          </QItemSection>
                        </QItem>
                      </QList>
                    </QMenu>
                  </QBtn>
                </div>
              </div>

              <div class="hub-filters-row q-mb-md" data-tour="tournament-filters">
                <div class="hub-filters-row__inputs">
                  <QInput
                    v-if="sourceMatches.length > 0"
                    v-model="searchQuery"
                    dense
                    outlined
                    clearable
                    clear-value=""
                    debounce="120"
                    color="primary"
                    :placeholder="t('quickMatchesSearchPlaceholder')"
                    class="desk-field desk-field--compact hub-search-input"
                  >
                    <template #prepend>
                      <QIcon name="search" size="15px" />
                    </template>
                  </QInput>
                  <QSelect
                    v-if="hubStationFilterOptions.length > 1"
                    v-model="bracketStore.selectedStationFilter"
                    emit-value
                    map-options
                    :options="hubStationFilterOptions"
                    dense
                    options-dense
                    outlined
                    color="primary"
                    popup-content-class="glass-panel glass-dropdown"
                    class="desk-field desk-field--compact hub-station-select"
                  />
                </div>

                <div class="hub-filters-row__controls">
                  <button
                    type="button"
                    class="hub-filter-chip"
                    :class="{ 'is-active': showOnlyPlayable }"
                    :aria-pressed="showOnlyPlayable"
                    @click="showOnlyPlayable = !showOnlyPlayable"
                  >
                    <QIcon name="sports_esports" size="14px" />
                    <span>{{ t('bracketPlayableOnly') }}</span>
                  </button>

                  <button
                    type="button"
                    class="hub-filter-chip hub-filter-chip--positive"
                    :class="{ 'is-active': showOnlyReady }"
                    :aria-pressed="showOnlyReady"
                    @click="showOnlyReady = !showOnlyReady"
                  >
                    <QIcon name="check_circle_outline" size="14px" />
                    <span>{{ t('availabilityFilterReadyOnly') }}</span>
                    <QTooltip class="glass-tooltip">
                      {{ t('availabilityFilterReadyOnlyTooltip') }}
                    </QTooltip>
                  </button>

                  <button
                    type="button"
                    class="hub-filter-chip"
                    :class="{ 'is-active': hideCompleted }"
                    :aria-pressed="hideCompleted"
                    @click="hideCompleted = !hideCompleted"
                  >
                    <QIcon name="visibility_off" size="14px" />
                    <span>{{ t('bracketHideCompleted') }}</span>
                  </button>

                  <div class="hub-view-segmented" role="group">
                    <button
                      type="button"
                      class="hub-view-segmented__btn"
                      :class="{ 'is-active': viewMode === 'grid' }"
                      :aria-pressed="viewMode === 'grid'"
                      :aria-label="t('bracketViewGrid')"
                      @click="viewMode = 'grid'"
                    >
                      <QIcon name="grid_view" size="15px" />
                      <QTooltip class="glass-tooltip">
                        {{ t('bracketViewGrid') }}
                      </QTooltip>
                    </button>
                    <button
                      type="button"
                      class="hub-view-segmented__btn"
                      :class="{ 'is-active': viewMode === 'bracket' }"
                      :aria-pressed="viewMode === 'bracket'"
                      :aria-label="t('bracketViewTree')"
                      @click="viewMode = 'bracket'"
                    >
                      <QIcon name="account_tree" size="15px" />
                      <QTooltip class="glass-tooltip">
                        {{ t('bracketViewTree') }}
                      </QTooltip>
                    </button>
                  </div>
                </div>
              </div>

              <div v-if="bracketStore.loading" class="row justify-center q-pa-xl">
                <QSpinner color="primary" size="3em" />
              </div>

              <div
                v-else-if="!sourceMatches.length"
                class="column items-center justify-center text-grey-5 q-py-xl text-center"
              >
                <QIcon name="sports_esports" size="44px" color="grey-7" class="q-mb-sm" />
                <div class="text-body2">
                  {{ t('bracketNoActiveMatches') }}
                </div>
                <QBtn
                  v-if="isChallonge && bracketStore.challongeDetails?.state === 'pending'"
                  flat
                  no-caps
                  color="primary"
                  icon="groups"
                  :label="t('hubEmptyGoToParticipants')"
                  class="q-mt-sm"
                  @click="activeHubTab = 'participants'"
                />
              </div>

              <div v-else-if="viewMode === 'grid'" class="match-grid-container q-mt-sm">
                <div
                  v-if="bracketStore.matches.length > 0 && gridMatches.length === 0"
                  class="text-grey-6 q-pa-md text-center full-width"
                >
                  {{ t('quickMatchesNoSearchResults') }}
                </div>
                <div v-for="match in gridMatches" :key="match.id" class="match-grid-wrapper">
                  <BracketMatchCard
                    :match="match"
                    :availability="getCardAvailability(match)"
                    :is-new="newPlayableMatchIdSet.has(match.id)"
                  />
                </div>
              </div>

              <BracketTreeView
                v-else-if="viewMode === 'bracket'"
                :matches="bracketStore.matches"
                :highlighted-ids="bracketHighlightedIds"
                :dimmed-ids="bracketDimmedIds"
                :availability-by-match-id="availabilityByMatchId"
                :new-playable-match-ids="newPlayableMatchIdSet"
              />
            </template>
          </template>
        </QCardSection>
      </QCard>

      <ReportHistoryDialog v-model="isHistoryDialogOpen" />
    </div>
  </QPage>
</template>

<style scoped lang="scss">
.hub-provider-icon {
  width: 20px;
  height: 20px;
  object-fit: contain;
  flex-shrink: 0;
}

.hub-title-text {
  max-width: min(460px, 60vw);
  line-height: 1.2;
}

.hub-nav-segmented {
  display: inline-flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px;
  margin-top: 10px;
  padding: 4px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  max-width: 100%;
}

.hub-nav-segmented__btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 30px;
  padding: 0 11px;
  border-radius: 7px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  font-size: 0.78rem;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background-color 0.14s ease,
    color 0.14s ease,
    border-color 0.14s ease;

  &:hover:not(.is-active) {
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-base);
  }

  &.is-active {
    background: var(--bg-primary-transparent);
    border-color: rgba(230, 107, 60, 0.45);
    color: var(--q-primary);
  }
}

.hub-nav-segmented__count {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
  font-size: 0.68rem;
  padding: 1px 6px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.06);
  color: inherit;

  &.is-highlighted {
    background: var(--q-primary);
    color: #fff;
  }
}

.hub-filters-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  flex-wrap: wrap;
}

.hub-filters-row__inputs,
.hub-filters-row__controls {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.hub-search-input {
  width: 220px;
}

.hub-station-select {
  min-width: 155px;
}

.hub-filter-chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 34px;
  padding: 0 11px;
  border-radius: 8px;
  border: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.22);
  color: var(--text-muted);
  font-size: 0.76rem;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background-color 0.14s ease,
    color 0.14s ease,
    border-color 0.14s ease;

  &:hover:not(.is-active) {
    border-color: var(--border-medium);
    color: var(--text-base);
  }

  &.is-active {
    background: var(--bg-primary-transparent);
    border-color: rgba(230, 107, 60, 0.45);
    color: var(--q-primary);
  }

  &--positive.is-active {
    background: rgba(76, 175, 80, 0.16);
    border-color: rgba(76, 175, 80, 0.45);
    color: #81c784;
  }
}

.hub-view-segmented {
  display: inline-grid;
  grid-template-columns: repeat(2, 32px);
  gap: 2px;
  height: 34px;
  padding: 3px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.hub-view-segmented__btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  transition:
    background-color 0.14s ease,
    color 0.14s ease,
    border-color 0.14s ease;

  &:hover:not(.is-active) {
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-base);
  }

  &.is-active {
    background: var(--bg-primary-transparent);
    border-color: rgba(230, 107, 60, 0.45);
    color: var(--q-primary);
  }
}

.hub-header-top {
  border-bottom: 1px solid var(--border-subtle);
  margin-bottom: 0;
}

.hub-empty-state {
  width: 100%;
  min-height: 280px;
}

.quick-context-bar {
  padding: 8px 12px;
  gap: 8px;
  border: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.22);
  border-radius: 10px;
}

.quick-context-group {
  gap: 8px;
}

.quick-context-stats {
  gap: 4px;
}

.quick-context-select {
  min-width: 185px;
  max-width: 260px;
}

.quick-format-btn {
  height: 34px;
  padding: 0 10px;
  white-space: nowrap;
}

.matches-card {
  min-height: 440px;
}

.match-grid-container {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(245px, 1fr));
  gap: 14px;
}

.match-grid-container .match-grid-wrapper {
  width: 100%;
  content-visibility: auto;
  contain-intrinsic-size: auto 156px;
}

.min-w-0 {
  min-width: 0;
}
</style>
