<script setup lang="ts">
import { computed, ref } from 'vue';
import type { BracketSet } from '@/types';
import { useBracketStore } from '../../stores/bracket';
import { t } from '../../i18n';
import { formatBracketPlayerName, useMatchCoverage } from '../../composables/useMatchCoverage';
import { getBusyTooltipParts, type MatchAvailabilityResult } from '../../util/player-availability';
import MatchReportMenu from './MatchReportMenu.vue';
import StationAssignMenu from './StationAssignMenu.vue';

defineOptions({ name: 'QuickMatchItem' });

interface Props {
  match: BracketSet;
  streamBadge?: string;
  stationBadge?: string;
  isNew?: boolean;
  availability?: MatchAvailabilityResult;
}

const props = defineProps<Props>();

const bracketStore = useBracketStore();

const isActiveOnScoreboard = computed(() => bracketStore.activeMatchId === props.match.id);

const busyTooltip = computed(() => {
  const parts = getBusyTooltipParts(props.availability);
  return parts ? t('availabilityBusyTooltip', parts) : '';
});

const { coverMatchSet } = useMatchCoverage();
const coverMatch = () => coverMatchSet(props.match);

type QuickMenuKind = 'station' | 'report';
const openMenu = ref<QuickMenuKind | null>(null);
const menuVisible = ref(false);

const toggleMenu = (kind: QuickMenuKind) => {
  if (openMenu.value === kind && menuVisible.value) {
    menuVisible.value = false;
    return;
  }
  openMenu.value = kind;
  menuVisible.value = true;
};

const onMenuHide = (kind: QuickMenuKind) => {
  if (openMenu.value === kind) {
    openMenu.value = null;
  }
};
</script>

<template>
  <div
    class="queue-card"
    :class="{ 'is-live': isActiveOnScoreboard }"
    role="button"
    tabindex="0"
    @click="coverMatch"
    @keydown.enter.prevent="coverMatch"
  >
    <div class="queue-card__main">
      <div class="queue-card__meta">
        <span v-if="isNew" class="status-chip status-chip--new">
          {{ t('queueAlertNewBadge') }}
        </span>
        <span v-if="match.state === 'in_progress'" class="status-chip status-chip--progress">
          {{ t('bracketStateInProgress') }}
        </span>
        <span v-else-if="match.state === 'called'" class="status-chip status-chip--called">
          {{ t('bracketStateCalled') }}
        </span>
        <span v-else-if="availability?.status === 'ready'" class="status-chip status-chip--ready">
          {{ t('availabilityReady') }}
        </span>
        <span
          v-else-if="availability?.status === 'busy'"
          class="status-chip status-chip--busy"
          :title="busyTooltip || undefined"
        >
          {{ t('availabilityBusy') }}
        </span>
        <span v-if="stationBadge" class="status-chip status-chip--station">
          {{ stationBadge }}
        </span>
        <span v-if="streamBadge" class="status-chip status-chip--stream">
          {{ streamBadge }}
        </span>
        <span class="queue-card__round ellipsis" :title="match.fullRoundText">
          {{ match.fullRoundText }}
        </span>
      </div>

      <div
        class="queue-card__players ellipsis"
        :title="`${formatBracketPlayerName(match.player1)} ${t('quickMatchVs')} ${formatBracketPlayerName(match.player2)}`"
      >
        <span class="queue-card__gamertag">{{ formatBracketPlayerName(match.player1) }}</span>
        <span class="queue-card__vs">{{ t('quickMatchVs') }}</span>
        <span class="queue-card__gamertag">{{ formatBracketPlayerName(match.player2) }}</span>
      </div>
    </div>

    <div class="queue-card__actions" @click.stop @keydown.enter.stop @keydown.space.stop>
      <QBtn
        flat
        round
        dense
        size="xs"
        color="grey-5"
        icon="desktop_windows"
        :title="t('stationAssignTooltip')"
        :aria-label="t('stationAssignTooltip')"
        class="subtle-action-btn"
        @click.stop="toggleMenu('station')"
      >
        <StationAssignMenu
          v-if="openMenu === 'station'"
          v-model="menuVisible"
          :current-station="stationBadge || ''"
          :presets="bracketStore.stationMenuPresets"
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
        color="grey-4"
        icon="edit"
        :title="t('bracketEditMatch')"
        :aria-label="t('bracketEditMatch')"
        class="subtle-action-btn"
        @click.stop="toggleMenu('report')"
      >
        <MatchReportMenu
          v-if="openMenu === 'report'"
          v-model="menuVisible"
          :match="match"
          anchor="top right"
          self="top right"
          @hide="onMenuHide('report')"
        />
      </QBtn>

      <QBtn
        flat
        round
        dense
        size="xs"
        :color="isActiveOnScoreboard ? 'negative' : 'primary'"
        :icon="isActiveOnScoreboard ? 'close' : 'videocam'"
        :title="isActiveOnScoreboard ? t('bracketUncover') : t('bracketCover')"
        :aria-label="isActiveOnScoreboard ? t('bracketUncover') : t('bracketCover')"
        class="queue-card__cover-btn"
        :class="{ 'is-active': isActiveOnScoreboard }"
        @click.stop="coverMatch"
      />
    </div>
  </div>
</template>

<style scoped lang="scss">
.queue-card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 10px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  border-left: 3px solid transparent;
  cursor: pointer;
  content-visibility: auto;
  contain-intrinsic-size: auto 60px;
  transition:
    background-color 0.16s ease,
    border-color 0.16s ease,
    transform 0.14s ease;

  &:hover {
    background: rgba(255, 255, 255, 0.045);
    border-color: var(--border-medium);
    border-left-color: rgba(230, 107, 60, 0.55);
  }

  &.is-live {
    background: rgba(230, 107, 60, 0.09);
    border-color: rgba(230, 107, 60, 0.35);
    border-left-color: var(--q-primary);
  }
}

.queue-card__main {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
  flex: 1;
}

.queue-card__meta {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
  overflow: hidden;
}

.queue-card__round {
  font-size: 0.68rem;
  color: var(--text-muted);
  min-width: 0;
}

.queue-card__players {
  font-size: 0.84rem;
  font-weight: 600;
  color: var(--text-base);
  line-height: 1.25;
}

.queue-card__vs {
  font-family: var(--font-mono);
  font-size: 0.68rem;
  font-weight: 800;
  color: var(--q-primary);
  opacity: 0.85;
  margin: 0 6px;
}

.queue-card__actions {
  display: flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
}

.queue-card__cover-btn {
  background: var(--bg-primary-transparent);

  &.is-active {
    background: rgba(255, 82, 82, 0.14);
  }
}

.status-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 0.63rem;
  font-weight: 600;
  line-height: 1.2;
  padding: 1px 5px;
  border-radius: 4px;
  white-space: nowrap;
  flex-shrink: 0;

  &--progress {
    background: rgba(255, 193, 7, 0.14);
    color: var(--q-warning);
    border: 1px solid rgba(255, 193, 7, 0.35);
  }

  &--called {
    background: rgba(49, 204, 236, 0.14);
    color: var(--q-info);
    border: 1px solid rgba(49, 204, 236, 0.35);
  }

  &--stream {
    background: var(--bg-primary-transparent);
    color: var(--q-primary);
    border: 1px solid rgba(230, 107, 60, 0.35);
  }

  &--station {
    background: var(--bg-subtle);
    color: var(--text-base);
    border: 1px solid var(--border-medium);
  }

  &--new {
    background: var(--q-primary);
    color: #fff;
    border: 1px solid var(--q-primary);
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
