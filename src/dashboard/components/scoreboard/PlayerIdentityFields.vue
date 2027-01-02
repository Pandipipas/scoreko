<script setup lang="ts">
import { computed } from 'vue';
import { useNotify } from '../../composables/useNotify';
import { usePlayerSide } from '../../composables/usePlayerSide';
import { t } from '../../i18n';
import { resolveCountryCode } from '@/shared/countries';
import { getFlagSvgUrl } from '../../util/flags';
import { getBannerCountryCode } from '../../util/scoreboard-banner';
import { TOUR_DEMO_SCOREBOARD } from '../../util/tour-demo-data';
import challongeIcoUrl from '../../assets/challonge.ico';
import startggSvgUrl from '../../assets/startgg.svg';

defineOptions({ name: 'PlayerIdentityFields' });

interface Props {
  side: 'left' | 'right';
  playerSlot?: 'primary' | 'partner';
  isTourDemo?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  playerSlot: 'primary',
  isTourDemo: false,
});

const player = usePlayerSide(props.side, props.playerSlot);
const { notifySuccess } = useNotify();

const isLeft = computed(() => props.side === 'left');
const isDemoActive = computed(() => props.isTourDemo && props.playerSlot === 'primary');

const resolvedCountryCode = computed(() =>
  isDemoActive.value
    ? isLeft.value
      ? TOUR_DEMO_SCOREBOARD.leftCountry
      : TOUR_DEMO_SCOREBOARD.rightCountry
    : getBannerCountryCode(player.countryOverride.value, player.selectedPlayer.value?.country),
);

const selectedFlagUrl = computed(() =>
  resolvedCountryCode.value ? getFlagSvgUrl(resolvedCountryCode.value) : null,
);

const countryOptions = computed(() =>
  player.filteredCountryOptions.value.map((opt) => ({
    ...opt,
    flagUrl: getFlagSvgUrl(opt.value),
  })),
);

const hasUnsavedLocalChanges = computed(
  () => player.showsNameSave.value || player.teamChanged.value || player.countryChanged.value,
);

const displayedPlayerModel = computed(() => {
  if (!isDemoActive.value) return player.playerId.value;
  return isLeft.value ? TOUR_DEMO_SCOREBOARD.leftPlayer : TOUR_DEMO_SCOREBOARD.rightPlayer;
});

const displayedPlayerInput = computed(() => {
  if (!isDemoActive.value) return player.inputValue.value;
  return isLeft.value ? TOUR_DEMO_SCOREBOARD.leftPlayer : TOUR_DEMO_SCOREBOARD.rightPlayer;
});

const displayedTeam = computed(() => {
  if (!isDemoActive.value) return player.teamOverride.value;
  return isLeft.value ? TOUR_DEMO_SCOREBOARD.leftTeam : TOUR_DEMO_SCOREBOARD.rightTeam;
});

const displayedCountry = computed(() => {
  if (!isDemoActive.value) return resolveCountryCode(player.countryOverride.value);
  return isLeft.value ? TOUR_DEMO_SCOREBOARD.leftCountry : TOUR_DEMO_SCOREBOARD.rightCountry;
});

const handleSaveLocalChanges = () => {
  if (player.showsNameSave.value) {
    player.onNameSave();
  }
  if (player.teamChanged.value) {
    player.saveTeamChange();
  }
  if (player.countryChanged.value) {
    player.saveCountryChange();
  }
  notifySuccess(t('scoreboardSavedLocally'));
};
</script>

<template>
  <div class="player-identity" :class="`player-identity--${side}`">
    <QSelect
      :model-value="displayedPlayerModel"
      :input-value="displayedPlayerInput"
      :options="player.playerOptions.value"
      :label="t('scoreboardLabelPlayer')"
      outlined
      dense
      emit-value
      map-options
      use-input
      input-debounce="250"
      hide-selected
      fill-input
      options-dense
      :virtual-scroll-item-size="32"
      :virtual-scroll-slice-size="20"
      color="primary"
      popup-content-class="glass-panel glass-dropdown"
      class="desk-field"
      @filter="player.onFilter"
      @focus="player.onFocus"
      @blur="player.onBlur"
      @update:input-value="player.inputValue.value = $event"
      @update:model-value="player.onSelect"
    >
      <template #prepend>
        <QIcon name="person" size="18px" />
      </template>
      <template #before-options>
        <div class="text-caption text-grey-5 q-pa-sm text-center">
          {{ t('scoreboardPlayerHint') }}
        </div>
      </template>
      <template #option="scope">
        <QItem v-bind="scope.itemProps">
          <QItemSection>
            <QItemLabel class="player-identity__player-option">
              <span class="ellipsis">{{ scope.opt.label }}</span>
              <span
                v-if="scope.opt.tournamentName"
                class="player-identity__tournament-pill"
                :class="{
                  'player-identity__tournament-pill--active': scope.opt.isInActiveTournament,
                }"
                :title="t('playersParticipatingIn', { tournament: scope.opt.tournamentName })"
              >
                <img
                  v-if="scope.opt.source === 'startgg'"
                  :src="startggSvgUrl"
                  alt="start.gg"
                  class="player-identity__source-icon"
                />
                <img
                  v-else-if="scope.opt.source === 'challonge'"
                  :src="challongeIcoUrl"
                  alt="Challonge"
                  class="player-identity__source-icon"
                />
                <QIcon v-else name="emoji_events" size="11px" />
                <span class="player-identity__tournament-name">{{ scope.opt.tournamentName }}</span>
              </span>
            </QItemLabel>
          </QItemSection>
        </QItem>
      </template>
    </QSelect>

    <div class="player-identity__meta-row">
      <QInput
        :model-value="displayedTeam"
        :label="t('scoreboardLabelTeam')"
        :placeholder="t('scoreboardTeamHint')"
        outlined
        dense
        debounce="300"
        color="primary"
        class="desk-field"
        @update:model-value="player.teamOverride.value = String($event ?? '')"
      >
        <template #prepend>
          <QIcon name="groups" size="17px" />
        </template>
      </QInput>

      <QSelect
        :model-value="displayedCountry"
        :input-value="player.countryInput.value"
        :options="countryOptions"
        option-value="value"
        option-label="label"
        emit-value
        map-options
        use-input
        input-debounce="250"
        hide-selected
        fill-input
        :label="t('scoreboardLabelCountry')"
        outlined
        dense
        options-dense
        color="primary"
        popup-content-class="glass-panel glass-dropdown"
        class="desk-field"
        @filter="player.onCountryFilter"
        @focus="player.onCountryFocus"
        @blur="player.onCountryBlur"
        @update:input-value="player.countryInput.value = $event"
        @update:model-value="player.countryOverride.value = String($event ?? '')"
      >
        <template #prepend>
          <img
            v-if="selectedFlagUrl"
            :src="selectedFlagUrl"
            :alt="resolvedCountryCode"
            decoding="async"
            class="player-identity__flag-thumb"
          />
          <QIcon v-else name="flag" size="17px" />
        </template>
        <template #option="scope">
          <QItem v-bind="scope.itemProps">
            <QItemSection>
              <QItemLabel class="player-identity__country-option">
                <img
                  v-if="scope.opt.flagUrl"
                  :src="scope.opt.flagUrl"
                  :alt="scope.opt.value"
                  loading="lazy"
                  decoding="async"
                  class="player-identity__flag-thumb"
                />
                <span>{{ scope.opt.label }}</span>
              </QItemLabel>
            </QItemSection>
          </QItem>
        </template>
        <template #before-options>
          <div class="text-caption text-grey-5 q-pa-sm text-center">
            {{ t('scoreboardCountryHint') }}
          </div>
        </template>
      </QSelect>
    </div>

    <slot name="after-fields" />

    <Transition name="fade-slide">
      <button
        v-if="hasUnsavedLocalChanges"
        type="button"
        class="player-identity__save-pill"
        @click="handleSaveLocalChanges"
      >
        <QIcon name="save" size="14px" />
        <span>{{ t('scoreboardSaveLocalChanges') }}</span>
        <QTooltip class="glass-tooltip" anchor="top middle" self="bottom middle" :offset="[0, 6]">
          {{ t('tooltipSaveLocalOverride') }}
        </QTooltip>
      </button>
    </Transition>
  </div>
</template>

<style scoped lang="scss">
.player-identity {
  display: flex;
  flex-direction: column;
  gap: 10px;

  &--right .player-identity__meta-row {
    > :first-child {
      order: 2;
    }

    > :last-child {
      order: 1;
    }
  }
}

.player-identity__meta-row {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.player-identity__save-pill {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  width: 100%;
  padding: 5px 10px;
  border-radius: 7px;
  font-size: 0.74rem;
  font-weight: 600;
  color: var(--q-primary);
  background: var(--bg-primary-transparent);
  border: 1px solid rgba(230, 107, 60, 0.38);
  cursor: pointer;
  transition:
    background-color 0.18s ease,
    border-color 0.18s ease,
    transform 0.12s ease;

  &:hover {
    background: rgba(230, 107, 60, 0.22);
    border-color: rgba(230, 107, 60, 0.62);
  }

  &:active {
    transform: scale(0.98);
  }
}

.player-identity__player-option,
.player-identity__country-option {
  display: flex;
  align-items: center;
  gap: 8px;
}

.player-identity__flag-thumb {
  width: 18px;
  height: 13px;
  border-radius: 2px;
  object-fit: cover;
  border: 1px solid rgba(255, 255, 255, 0.2);
  flex-shrink: 0;
}

.player-identity__source-icon {
  width: 11px;
  height: 11px;
  border-radius: 2px;
  flex-shrink: 0;
}

.player-identity__tournament-pill {
  margin-left: auto;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 1px 6px;
  border-radius: 999px;
  font-size: 0.68rem;
  font-weight: 500;
  color: var(--text-muted);
  background: var(--bg-subtle);
  border: 1px solid var(--border-subtle);
  flex-shrink: 0;
}

.player-identity__tournament-pill--active {
  color: #90caf9;
  background: rgba(33, 150, 243, 0.16);
  border-color: rgba(33, 150, 243, 0.42);
}

.player-identity__tournament-name {
  max-width: 120px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.fade-slide-enter-active,
.fade-slide-leave-active {
  transition:
    opacity 0.18s ease,
    transform 0.18s ease;
}

.fade-slide-enter-from,
.fade-slide-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}

@media (max-width: 520px) {
  .player-identity .player-identity__meta-row {
    grid-template-columns: 1fr;

    > :first-child,
    > :last-child {
      order: 0;
    }
  }
}
</style>
