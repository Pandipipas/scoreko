<script setup lang="ts">
import { computed, ref } from 'vue';
import type { BracketSet } from '@/types';
import { useBracketStore } from '../../stores/bracket';
import { t } from '../../i18n';
import { useConfirmDialog } from '../../composables/useConfirmDialog';
import { formatBracketPlayerName, useMatchCoverage } from '../../composables/useMatchCoverage';
import { getBusyTooltipParts, type MatchAvailabilityResult } from '../../util/player-availability';
import MatchReportMenu from './MatchReportMenu.vue';
import StationAssignMenu from './StationAssignMenu.vue';

defineOptions({ name: 'BracketMatchCard' });

interface Props {
  match: BracketSet;
  variant?: 'grid' | 'bracket';
  isActive?: boolean;
  highlighted?: boolean;
  dimmed?: boolean;
  availability?: MatchAvailabilityResult;
  isNew?: boolean;
}

const props = defineProps<Props>();

const bracketStore = useBracketStore();
const { confirmAction } = useConfirmDialog();

const isMatchActive = computed(() =>
  props.isActive !== undefined ? props.isActive : bracketStore.activeMatchId === props.match.id,
);

const busyTooltip = computed(() => {
  const parts = getBusyTooltipParts(props.availability);
  return parts ? t('availabilityBusyTooltip', parts) : '';
});

const stationInfo = computed(() => bracketStore.getMatchStationAndStream(props.match));
const isNewPlayable = computed(() =>
  props.isNew !== undefined
    ? props.isNew
    : bracketStore.newPlayableMatchIds.includes(props.match.id),
);

const { coverMatchSet } = useMatchCoverage();
const coverMatch = () => coverMatchSet(props.match);

type CardMenuKind = 'station' | 'report' | 'actions';
const openMenu = ref<CardMenuKind | null>(null);
const menuVisible = ref(false);

const toggleMenu = (kind: CardMenuKind) => {
  if (openMenu.value === kind && menuVisible.value) {
    menuVisible.value = false;
    return;
  }
  openMenu.value = kind;
  menuVisible.value = true;
};

const onMenuHide = (kind: CardMenuKind) => {
  if (openMenu.value === kind) {
    openMenu.value = null;
  }
};

const statusLabel = computed(() =>
  props.match.state === 'completed'
    ? t('bracketStateCompleted')
    : props.match.state === 'in_progress'
      ? t('bracketStateInProgress')
      : props.match.state === 'called'
        ? t('bracketStateCalled')
        : t('bracketStateUpcoming'),
);

const isPlayable = computed(() => Boolean(props.match.player1?.id && props.match.player2?.id));
const isStartgg = computed(() => bracketStore.provider === 'startgg');
const isChallonge = computed(() => bracketStore.provider === 'challonge');
const hasActions = computed(
  () =>
    ((props.match.state === 'pending' || props.match.state === 'called') && isPlayable.value) ||
    props.match.state === 'completed' ||
    props.match.state === 'in_progress' ||
    (isStartgg.value && bracketStore.tournamentStreams.length > 0),
);

const handleMarkCalled = async () => {
  await bracketStore.markMatchCalled(props.match.id);
};

const handleAssignStream = async (streamId: string) => {
  await bracketStore.assignMatchStream(props.match.id, streamId);
};

const handleMarkInProgress = async () => {
  await bracketStore.markMatchInProgress(props.match.id);
};

const handleUnmarkUnderway = async () => {
  await bracketStore.resetMatch(props.match.id, 'unmark_as_underway');
};

const promptResetMatch = async () => {
  const confirmed = await confirmAction({
    title: t('matchActionResetConfirmTitle'),
    message: t('matchActionResetConfirmMsg'),
    cancelLabel: t('settingsManualCancel'),
    confirmLabel: isChallonge.value ? t('matchActionReopen') : t('matchActionReset'),
    confirmColor: 'warning',
  });
  if (!confirmed) return;
  await bracketStore.resetMatch(props.match.id, isChallonge.value ? 'reopen' : undefined);
};
</script>

<template>
  <div
    v-if="variant === 'bracket'"
    class="bracket-node-card"
    :class="{
      'active-match-border': isMatchActive,
      'search-highlighted': highlighted,
      'search-dimmed': dimmed,
      'is-completed': match.state === 'completed',
    }"
  >
    <div class="bracket-node-card__header">
      <div class="bracket-node-card__meta">
        <span
          class="bracket-status-dot"
          :class="`bracket-status-dot--${match.state}`"
          :title="statusLabel"
        />
        <span v-if="match.identifier" class="bracket-node-card__id"> #{{ match.identifier }} </span>
        <span
          v-if="stationInfo.streamName"
          class="card-chip card-chip--stream bracket-node-card__chip"
          :title="stationInfo.streamName"
        >
          {{ stationInfo.streamName }}
        </span>
        <span
          v-else-if="stationInfo.stationName"
          class="card-chip card-chip--station bracket-node-card__chip"
          :title="stationInfo.stationName"
        >
          {{ stationInfo.stationName }}
        </span>
        <span v-else-if="isNewPlayable" class="card-chip card-chip--new bracket-node-card__chip">
          {{ t('queueAlertNewBadge') }}
        </span>
      </div>

      <div class="bracket-node-card__actions">
        <QBtn
          flat
          round
          dense
          size="xs"
          icon="desktop_windows"
          :color="stationInfo.stationName ? 'primary' : 'grey-4'"
          :title="t('stationAssignTooltip')"
          :aria-label="t('stationAssignTooltip')"
          class="bracket-node-card__btn"
          @click.stop="toggleMenu('station')"
        >
          <StationAssignMenu
            v-if="openMenu === 'station'"
            v-model="menuVisible"
            :current-station="stationInfo.stationName || ''"
            :presets="bracketStore.stationMenuPresets"
            anchor="bottom right"
            self="top right"
            @hide="onMenuHide('station')"
            @assign="
              (val) => {
                void bracketStore.setMatchStation(match.id, val);
              }
            "
          />
        </QBtn>

        <QBtn
          flat
          round
          dense
          size="xs"
          icon="edit"
          color="primary"
          :title="t('bracketEditMatch')"
          :aria-label="t('bracketEditMatch')"
          class="bracket-node-card__btn"
          @click.stop="toggleMenu('report')"
        >
          <MatchReportMenu
            v-if="openMenu === 'report'"
            v-model="menuVisible"
            :match="match"
            anchor="bottom right"
            self="top right"
            @hide="onMenuHide('report')"
          />
        </QBtn>

        <QBtn
          v-if="match.state !== 'completed' || isMatchActive"
          flat
          round
          dense
          size="xs"
          :color="isMatchActive ? 'negative' : 'primary'"
          :icon="isMatchActive ? 'close' : 'videocam'"
          :title="isMatchActive ? t('bracketUncover') : t('bracketCover')"
          :aria-label="isMatchActive ? t('bracketUncover') : t('bracketCover')"
          class="bracket-node-card__btn"
          @click.stop="coverMatch"
        />

        <QBtn
          v-if="hasActions"
          flat
          round
          dense
          size="xs"
          color="grey-4"
          icon="more_vert"
          :title="t('matchActions')"
          :aria-label="t('matchActions')"
          class="bracket-node-card__btn"
          @click.stop="toggleMenu('actions')"
        >
          <QMenu
            v-if="openMenu === 'actions'"
            v-model="menuVisible"
            no-parent-event
            class="glass-panel glass-dropdown"
            @hide="onMenuHide('actions')"
          >
            <QList dense style="min-width: 190px">
              <QItem
                v-if="isStartgg && match.state === 'pending' && isPlayable"
                v-close-popup
                clickable
                @click="handleMarkCalled"
              >
                <QItemSection avatar style="min-width: 28px">
                  <QIcon name="campaign" color="info" size="18px" />
                </QItemSection>
                <QItemSection>
                  <QItemLabel>{{ t('matchActionCallMatch') }}</QItemLabel>
                </QItemSection>
              </QItem>

              <QItem
                v-if="(match.state === 'pending' || match.state === 'called') && isPlayable"
                v-close-popup
                clickable
                @click="handleMarkInProgress"
              >
                <QItemSection avatar style="min-width: 28px">
                  <QIcon name="play_circle" color="primary" size="18px" />
                </QItemSection>
                <QItemSection>
                  <QItemLabel>{{ t('matchActionMarkInProgress') }}</QItemLabel>
                </QItemSection>
              </QItem>

              <QItem
                v-if="
                  isStartgg &&
                  bracketStore.tournamentStreams.length > 0 &&
                  match.state !== 'completed'
                "
                clickable
              >
                <QItemSection avatar style="min-width: 28px">
                  <QIcon name="live_tv" color="primary" size="18px" />
                </QItemSection>
                <QItemSection>
                  <QItemLabel>{{ t('streamAssignMenuLabel') }}</QItemLabel>
                </QItemSection>
                <QItemSection side>
                  <QIcon name="keyboard_arrow_right" size="16px" />
                </QItemSection>
                <QMenu anchor="top end" self="top start" class="glass-panel glass-dropdown">
                  <QList dense style="min-width: 160px">
                    <QItem
                      v-for="stream in bracketStore.tournamentStreams"
                      :key="stream.id"
                      v-close-popup="2"
                      clickable
                      @click="handleAssignStream(stream.id)"
                    >
                      <QItemSection>{{ stream.streamName }}</QItemSection>
                    </QItem>
                  </QList>
                </QMenu>
              </QItem>

              <QItem
                v-if="isChallonge && match.state === 'in_progress'"
                v-close-popup
                clickable
                @click="handleUnmarkUnderway"
              >
                <QItemSection avatar style="min-width: 28px">
                  <QIcon name="pause_circle" color="warning" size="18px" />
                </QItemSection>
                <QItemSection>
                  <QItemLabel class="text-warning">
                    {{ t('matchActionUnmarkUnderway') }}
                  </QItemLabel>
                </QItemSection>
              </QItem>

              <QItem
                v-if="
                  match.state === 'completed' ||
                  (isStartgg && (match.state === 'in_progress' || match.state === 'called'))
                "
                v-close-popup
                clickable
                @click="promptResetMatch"
              >
                <QItemSection avatar style="min-width: 28px">
                  <QIcon name="replay" color="warning" size="18px" />
                </QItemSection>
                <QItemSection>
                  <QItemLabel class="text-warning">
                    {{ isChallonge ? t('matchActionReopen') : t('matchActionReset') }}
                  </QItemLabel>
                </QItemSection>
              </QItem>
            </QList>
          </QMenu>
        </QBtn>
      </div>
    </div>

    <div class="bracket-node-card__players">
      <div
        class="bracket-player-row"
        :class="{
          'is-winner': Boolean(match.winnerId && match.winnerId === match.player1?.id),
          'is-loser': Boolean(
            match.state === 'completed' && match.winnerId && match.winnerId !== match.player1?.id,
          ),
        }"
      >
        <span class="gamertag-text ellipsis" :title="formatBracketPlayerName(match.player1)">
          {{ formatBracketPlayerName(match.player1) }}
        </span>
        <span
          v-if="match.state === 'completed' && match.player1?.score != null"
          class="bracket-score-pill"
          :class="match.winnerId === match.player1?.id ? 'is-winner' : 'is-loser'"
        >
          {{ Number(match.player1.score) === -1 ? 'DQ' : match.player1.score }}
        </span>
      </div>
      <div class="bracket-player-divider" />
      <div
        class="bracket-player-row"
        :class="{
          'is-winner': Boolean(match.winnerId && match.winnerId === match.player2?.id),
          'is-loser': Boolean(
            match.state === 'completed' && match.winnerId && match.winnerId !== match.player2?.id,
          ),
        }"
      >
        <span class="gamertag-text ellipsis" :title="formatBracketPlayerName(match.player2)">
          {{ formatBracketPlayerName(match.player2) }}
        </span>
        <span
          v-if="match.state === 'completed' && match.player2?.score != null"
          class="bracket-score-pill"
          :class="match.winnerId === match.player2?.id ? 'is-winner' : 'is-loser'"
        >
          {{ Number(match.player2.score) === -1 ? 'DQ' : match.player2.score }}
        </span>
      </div>
    </div>
  </div>

  <QCard
    v-else
    class="match-grid-card glass-panel"
    :class="{
      'active-match-border': bracketStore.activeMatchId === match.id,
      'search-highlighted': highlighted,
      'search-dimmed': dimmed,
    }"
    :bordered="bracketStore.activeMatchId === match.id"
  >
    <div class="match-card-top-border" />

    <QCardSection class="q-py-sm">
      <div class="row items-center justify-between no-wrap q-gutter-x-xs">
        <div class="text-caption text-grey-6 ellipsis">
          {{ match.fullRoundText }}
        </div>
        <div class="row items-center q-gutter-x-xs no-wrap">
          <span v-if="isNewPlayable" class="card-chip card-chip--new">
            {{ t('queueAlertNewBadge') }}
          </span>
          <span v-if="availability?.status === 'ready'" class="card-chip card-chip--ready">
            {{ t('availabilityReady') }}
          </span>
          <span
            v-else-if="availability?.status === 'busy'"
            class="card-chip card-chip--busy"
            :title="busyTooltip || undefined"
          >
            {{ t('availabilityBusy') }}
          </span>
          <span v-if="stationInfo.stationName" class="card-chip card-chip--station">
            {{ stationInfo.stationName }}
          </span>
          <span v-if="stationInfo.streamName" class="card-chip card-chip--stream">
            {{ stationInfo.streamName }}
          </span>
        </div>
      </div>
    </QCardSection>

    <QCardSection class="q-pt-none q-pb-sm relative-position">
      <div class="match-players-box">
        <div
          class="row items-center justify-between player-row q-px-sm q-py-xs no-wrap"
          :class="{ 'text-weight-bold': match.winnerId === match.player1?.id }"
        >
          <div class="gamertag-text ellipsis" :title="formatBracketPlayerName(match.player1)">
            {{ formatBracketPlayerName(match.player1) }}
          </div>
          <div
            v-if="match.state === 'completed' && match.player1?.score != null"
            class="score-text q-px-sm rounded-borders text-white"
            :class="match.winnerId === match.player1?.id ? 'bg-positive' : 'bg-accent'"
            style="min-width: 28px; text-align: center; line-height: 1.5"
          >
            {{ Number(match.player1.score) === -1 ? 'DQ' : match.player1.score }}
          </div>
        </div>
        <QSeparator />
        <div
          class="row items-center justify-between player-row q-px-sm q-py-xs no-wrap"
          :class="{ 'text-weight-bold': match.winnerId === match.player2?.id }"
        >
          <div class="gamertag-text ellipsis" :title="formatBracketPlayerName(match.player2)">
            {{ formatBracketPlayerName(match.player2) }}
          </div>
          <div
            v-if="match.state === 'completed' && match.player2?.score != null"
            class="score-text q-px-sm rounded-borders text-white"
            :class="match.winnerId === match.player2?.id ? 'bg-positive' : 'bg-accent'"
            style="min-width: 28px; text-align: center; line-height: 1.5"
          >
            {{ Number(match.player2.score) === -1 ? 'DQ' : match.player2.score }}
          </div>
        </div>
      </div>
    </QCardSection>

    <QCardSection class="match-card__footer">
      <div
        class="match-card__status text-caption text-weight-medium ellipsis"
        :class="{
          'text-positive': match.state === 'completed',
          'text-warning': match.state === 'in_progress',
          'text-info': match.state === 'called',
          'text-grey-5': match.state === 'pending',
        }"
      >
        {{ statusLabel }}
      </div>

      <div class="match-card__actions">
        <QBtn
          flat
          round
          dense
          size="sm"
          icon="desktop_windows"
          :color="stationInfo.stationName ? 'primary' : 'grey-4'"
          :title="t('stationAssignTooltip')"
          :aria-label="t('stationAssignTooltip')"
          class="match-card__action-btn"
          @click.stop="toggleMenu('station')"
        >
          <StationAssignMenu
            v-if="openMenu === 'station'"
            v-model="menuVisible"
            :current-station="stationInfo.stationName || ''"
            :presets="bracketStore.stationMenuPresets"
            anchor="bottom right"
            self="top right"
            @hide="onMenuHide('station')"
            @assign="
              (val) => {
                void bracketStore.setMatchStation(match.id, val);
              }
            "
          />
        </QBtn>

        <QBtn
          flat
          round
          dense
          size="sm"
          icon="edit"
          color="primary"
          :title="t('bracketEditMatch')"
          :aria-label="t('bracketEditMatch')"
          class="match-card__action-btn"
          @click.stop="toggleMenu('report')"
        >
          <MatchReportMenu
            v-if="openMenu === 'report'"
            v-model="menuVisible"
            :match="match"
            anchor="bottom right"
            self="top right"
            @hide="onMenuHide('report')"
          />
        </QBtn>

        <QBtn
          v-if="match.state !== 'completed' || isMatchActive"
          flat
          round
          dense
          size="sm"
          :color="isMatchActive ? 'negative' : 'primary'"
          :icon="isMatchActive ? 'close' : 'videocam'"
          :title="isMatchActive ? t('bracketUncover') : t('bracketCover')"
          :aria-label="isMatchActive ? t('bracketUncover') : t('bracketCover')"
          class="match-card__action-btn"
          @click.stop="coverMatch"
        />

        <QBtn
          v-if="hasActions"
          flat
          round
          dense
          size="sm"
          color="grey-4"
          icon="more_vert"
          :title="t('matchActions')"
          :aria-label="t('matchActions')"
          class="match-card__action-btn"
          @click.stop="toggleMenu('actions')"
        >
          <QMenu
            v-if="openMenu === 'actions'"
            v-model="menuVisible"
            no-parent-event
            class="glass-panel glass-dropdown"
            @hide="onMenuHide('actions')"
          >
            <QList dense style="min-width: 190px">
              <QItem
                v-if="isStartgg && match.state === 'pending' && isPlayable"
                v-close-popup
                clickable
                @click="handleMarkCalled"
              >
                <QItemSection avatar style="min-width: 28px">
                  <QIcon name="campaign" color="info" size="18px" />
                </QItemSection>
                <QItemSection>
                  <QItemLabel>{{ t('matchActionCallMatch') }}</QItemLabel>
                </QItemSection>
              </QItem>

              <QItem
                v-if="(match.state === 'pending' || match.state === 'called') && isPlayable"
                v-close-popup
                clickable
                @click="handleMarkInProgress"
              >
                <QItemSection avatar style="min-width: 28px">
                  <QIcon name="play_circle" color="primary" size="18px" />
                </QItemSection>
                <QItemSection>
                  <QItemLabel>{{ t('matchActionMarkInProgress') }}</QItemLabel>
                </QItemSection>
              </QItem>

              <QItem
                v-if="
                  isStartgg &&
                  bracketStore.tournamentStreams.length > 0 &&
                  match.state !== 'completed'
                "
                clickable
              >
                <QItemSection avatar style="min-width: 28px">
                  <QIcon name="live_tv" color="primary" size="18px" />
                </QItemSection>
                <QItemSection>
                  <QItemLabel>{{ t('streamAssignMenuLabel') }}</QItemLabel>
                </QItemSection>
                <QItemSection side>
                  <QIcon name="keyboard_arrow_right" size="16px" />
                </QItemSection>
                <QMenu anchor="top end" self="top start" class="glass-panel glass-dropdown">
                  <QList dense style="min-width: 160px">
                    <QItem
                      v-for="stream in bracketStore.tournamentStreams"
                      :key="stream.id"
                      v-close-popup="2"
                      clickable
                      @click="handleAssignStream(stream.id)"
                    >
                      <QItemSection>{{ stream.streamName }}</QItemSection>
                    </QItem>
                  </QList>
                </QMenu>
              </QItem>

              <QItem
                v-if="isChallonge && match.state === 'in_progress'"
                v-close-popup
                clickable
                @click="handleUnmarkUnderway"
              >
                <QItemSection avatar style="min-width: 28px">
                  <QIcon name="pause_circle" color="warning" size="18px" />
                </QItemSection>
                <QItemSection>
                  <QItemLabel class="text-warning">
                    {{ t('matchActionUnmarkUnderway') }}
                  </QItemLabel>
                </QItemSection>
              </QItem>

              <QItem
                v-if="
                  match.state === 'completed' ||
                  (isStartgg && (match.state === 'in_progress' || match.state === 'called'))
                "
                v-close-popup
                clickable
                @click="promptResetMatch"
              >
                <QItemSection avatar style="min-width: 28px">
                  <QIcon name="replay" color="warning" size="18px" />
                </QItemSection>
                <QItemSection>
                  <QItemLabel class="text-warning">
                    {{ isChallonge ? t('matchActionReopen') : t('matchActionReset') }}
                  </QItemLabel>
                </QItemSection>
              </QItem>
            </QList>
          </QMenu>
        </QBtn>
      </div>
    </QCardSection>
  </QCard>
</template>

<style scoped lang="scss">
.bracket-node-card {
  width: 248px;
  height: 98px;
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
  border-radius: 8px;
  border: 1px solid var(--border-subtle);
  background: rgba(16, 18, 25, 0.94);
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.28);
  overflow: hidden;
  transition:
    border-color 0.14s ease,
    box-shadow 0.14s ease,
    opacity 0.14s ease;

  &:hover,
  &:focus-within {
    border-color: var(--border-medium);
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.36);

    .bracket-node-card__actions {
      opacity: 1;
    }
  }
}

.bracket-node-card__header {
  height: 26px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  padding: 0 6px 0 8px;
  background: rgba(255, 255, 255, 0.03);
  border-bottom: 1px solid var(--border-subtle);
}

.bracket-node-card__meta {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  flex: 1;
}

.bracket-status-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex-shrink: 0;

  &--completed {
    background: var(--q-positive);
  }

  &--in_progress {
    background: var(--q-warning);
    box-shadow: 0 0 6px rgba(255, 193, 7, 0.6);
  }

  &--called {
    background: var(--q-info);
  }

  &--pending {
    background: rgba(255, 255, 255, 0.25);
  }
}

.bracket-node-card__id {
  font-family: var(--font-mono);
  font-size: 0.68rem;
  color: var(--text-muted);
  flex-shrink: 0;
}

.bracket-node-card__chip {
  overflow: hidden;
  text-overflow: ellipsis;
  min-width: 0;
}

.bracket-node-card__actions {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
  opacity: 0.6;
  transition: opacity 0.14s ease;
}

.bracket-node-card__btn {
  width: 22px;
  height: 22px;
  min-width: 22px;
  min-height: 22px;
}

.bracket-node-card__players {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.bracket-player-row {
  height: 34px;
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 0 8px 0 9px;
  border-left: 3px solid transparent;
  min-width: 0;

  &.is-winner {
    border-left-color: var(--q-positive);
    background: rgba(33, 186, 69, 0.06);

    .gamertag-text {
      font-weight: 700;
      color: var(--text-base);
    }
  }

  &.is-loser {
    .gamertag-text {
      color: var(--text-muted);
    }
  }
}

.bracket-player-divider {
  height: 1px;
  background: var(--border-subtle);
  flex-shrink: 0;
}

.bracket-score-pill {
  font-family: var(--font-mono);
  font-size: 0.74rem;
  font-weight: 700;
  min-width: 24px;
  height: 20px;
  line-height: 20px;
  padding: 0 5px;
  border-radius: 4px;
  text-align: center;
  flex-shrink: 0;

  &.is-winner {
    background: var(--q-positive);
    color: #fff;
  }

  &.is-loser {
    background: rgba(255, 255, 255, 0.08);
    color: var(--text-muted);
  }
}

.match-grid-card {
  position: relative;
  display: flex;
  flex-direction: column;
  border-radius: 10px !important;
  transition:
    transform 0.16s ease,
    border-color 0.16s ease,
    box-shadow 0.16s ease;
  height: 100%;
}
.match-grid-card:hover {
  transform: translateY(-1px);
  border-color: var(--border-medium) !important;
  box-shadow: 0 6px 16px rgba(0, 0, 0, 0.28) !important;
}
.match-card-top-border {
  height: 2px;
  width: 100%;
  background: linear-gradient(
    90deg,
    rgba(230, 107, 60, 0.9) 0%,
    rgba(230, 107, 60, 0.25) 70%,
    transparent 100%
  );
}
.match-players-box {
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background-color: rgba(0, 0, 0, 0.22);
  overflow: hidden;
}
.player-row {
  min-height: 32px;
  gap: 8px;
}
.gamertag-text {
  min-width: 0;
  flex: 1;
  font-size: 0.84rem;
}
.score-text {
  font-family: var(--font-mono);
  font-size: 0.78rem;
  font-weight: 700;
  flex-shrink: 0;
}
.match-card__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-top: auto;
  padding: 6px 12px;
  border-top: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.22);
}
.match-card__status {
  font-size: 0.72rem;
  min-width: 0;
}
.match-card__actions {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
}
.match-card__action-btn {
  opacity: 0.84;
  transition:
    opacity 0.14s ease,
    background-color 0.14s ease;

  &:hover {
    opacity: 1;
    background: rgba(255, 255, 255, 0.06);
  }
}
.active-match-border {
  border: 1px solid rgba(76, 175, 80, 0.5) !important;
  box-shadow:
    0 4px 16px rgba(0, 0, 0, 0.28),
    inset 0 1px 0 rgba(76, 175, 80, 0.16) !important;
  z-index: 1;
}
.search-highlighted {
  border: 1px solid var(--q-primary) !important;
  box-shadow: 0 0 10px rgba(230, 107, 60, 0.3) !important;
}
.search-dimmed {
  opacity: 0.32;
}
.card-chip {
  font-size: 0.65rem;
  font-weight: 500;
  line-height: 1.2;
  padding: 1px 5px;
  border-radius: 4px;
  white-space: nowrap;

  &--station {
    background: var(--bg-subtle);
    color: var(--text-base);
    border: 1px solid var(--border-medium);
  }

  &--stream {
    background: var(--bg-primary-transparent);
    color: var(--q-primary);
    border: 1px solid rgba(230, 107, 60, 0.35);
  }

  &--new {
    background: var(--q-primary);
    color: #fff;
    font-weight: 700;
    letter-spacing: 0.04em;
  }

  &--ready {
    background: rgba(33, 186, 69, 0.14);
    color: var(--q-positive);
    border: 1px solid rgba(33, 186, 69, 0.35);
  }

  &--busy {
    background: rgba(255, 193, 7, 0.14);
    color: var(--q-warning);
    border: 1px solid rgba(255, 193, 7, 0.35);
  }
}
</style>
