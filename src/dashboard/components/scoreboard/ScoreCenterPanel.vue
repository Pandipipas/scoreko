<script setup lang="ts">
import { computed, inject, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { RouterLink } from 'vue-router';
import { CHARACTER_GAME_KEY } from '../../composables/useCharacterGame';
import { useConfirmDialog } from '../../composables/useConfirmDialog';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { useNotify } from '../../composables/useNotify';
import { useTourDemoAssets } from '../../composables/useTourDemoAssets';
import { t } from '../../i18n';
import { useBracketStore } from '../../stores/bracket';
import { usePacksStore } from '../../stores/packs';
import { useScoreboardStore } from '../../stores/scoreboard';
import { useShortcutSettingsStore } from '../../stores/shortcut-settings';
import { resolvePackFormat } from '@/shared/packs';
import type { PackRegistryEntry } from '@/types/packs';
import { MATCH_FORMAT_PRESETS, type MatchFormatPreference } from '../../util/match-format';
import { findPackByGameName } from '../../util/scoreboard-banner';
import { TOUR_DEMO_SCOREBOARD } from '../../util/tour-demo-data';
import KeycapHint from '../common/KeycapHint.vue';

defineOptions({ name: 'ScoreCenterPanel' });

const isSwapping = ref(false);
let swapResetTimer: ReturnType<typeof setTimeout> | null = null;

const bracketStore = useBracketStore();
const scoreboardStore = useScoreboardStore();
const packRegistry = usePacksStore();
const shortcutSettingsStore = useShortcutSettingsStore();
const ux = useDashboardUi();
const demoAssets = useTourDemoAssets();
const { confirmAction } = useConfirmDialog();
const { notifyInfo } = useNotify();

const { characterOptions, assistOptions, assistLabel } = inject(CHARACTER_GAME_KEY)!;

const gameMenuOpen = ref(false);
const gameSearchQuery = ref('');
const heroLoadError = ref(false);
const logoLoadError = ref(false);
const optionLogoErrors = ref<Record<string, boolean>>({});

onMounted(() => {
  packRegistry.fetchRegistry();
});

const activePack = computed(() =>
  findPackByGameName(scoreboardStore.scoreboard.game, packRegistry.registry?.packs),
);

const isActivePackInstalled = computed(() =>
  Boolean(activePack.value && packRegistry.installedPackIds.includes(activePack.value.id)),
);

watch(
  () => activePack.value?.id,
  () => {
    heroLoadError.value = false;
    logoLoadError.value = false;
  },
);

watch(gameMenuOpen, (open) => {
  if (!open) {
    gameSearchQuery.value = '';
  }
});

const isTourDemo = computed(
  () => ux.activeTourId.value === 'dashboard' && !scoreboardStore.scoreboard.game.trim(),
);

watch(isTourDemo, () => {
  heroLoadError.value = false;
  logoLoadError.value = false;
});

const activeHeroUrl = computed(() => {
  if (isTourDemo.value && !heroLoadError.value) return demoAssets.heroUrl.value;
  return isActivePackInstalled.value && activePack.value && !heroLoadError.value
    ? packRegistry.getLocalHeroUrl(activePack.value.id)
    : '';
});

const activeLogoUrl = computed(() => {
  if (isTourDemo.value && !logoLoadError.value) return demoAssets.logoUrl.value;
  return isActivePackInstalled.value && activePack.value && !logoLoadError.value
    ? packRegistry.getLocalLogoUrl(activePack.value.id)
    : '';
});

const getOptionRosterMeta = (entry: PackRegistryEntry): string => {
  const parts: string[] = [];
  if (entry.assistCount && entry.assistCount > 0) {
    const label = packRegistry.resolveLocalizedAssistLabel(entry.assistLabel);
    parts.push(
      t('scoreboardRosterCountWithAssists', {
        count: entry.characterCount,
        assists: entry.assistCount,
        role: label.plural,
      }),
    );
  } else {
    parts.push(t('scoreboardRosterCount', { count: entry.characterCount }));
  }

  const fmt = resolvePackFormat(entry.format);
  if (fmt.charactersPerSide > 1) {
    parts.push(t('packsFormatTagBadge', { count: fmt.charactersPerSide }));
    if (fmt.maxPlayersPerSide > 1) {
      parts.push(t('packsFormatDuoSuffix'));
    }
  }
  return parts.join(' · ');
};

const installedGameOptions = computed(() =>
  packRegistry.allGameOptions
    .filter((option) => option.available)
    .map((option) => ({
      ...option,
      rosterMeta: getOptionRosterMeta(option.registryEntry),
      logoUrl: optionLogoErrors.value[option.registryEntry.id]
        ? ''
        : packRegistry.getLocalLogoUrl(option.registryEntry.id),
    })),
);

const filteredGameOptions = computed(() => {
  if (!gameMenuOpen.value) return [];
  const needle = gameSearchQuery.value.trim().toLowerCase();
  if (!needle) return installedGameOptions.value;
  return installedGameOptions.value.filter((option) => option.label.toLowerCase().includes(needle));
});

const activeGameName = computed(() =>
  isTourDemo.value ? TOUR_DEMO_SCOREBOARD.game : scoreboardStore.scoreboard.game.trim(),
);

const rosterCount = computed(
  () => characterOptions.value.length || activePack.value?.characterCount || 0,
);

const activeAssistCount = computed(
  () => assistOptions.value.length || activePack.value?.assistCount || 0,
);

const activeRosterSummary = computed(() => {
  if (activeAssistCount.value > 0) {
    return t('scoreboardRosterCountWithAssists', {
      count: rosterCount.value,
      assists: activeAssistCount.value,
      role: assistLabel.value.plural,
    });
  }
  return t('scoreboardRosterCount', { count: rosterCount.value });
});

const selectGameFromMenu = (gameName: string) => {
  scoreboardStore.updateGame(gameName);
  gameMenuOpen.value = false;
};

const clearSelectedGame = () => {
  scoreboardStore.updateGame('');
};

const markOptionLogoError = (packId: string) => {
  optionLogoErrors.value = { ...optionLogoErrors.value, [packId]: true };
};

const extendedPresets = computed(() =>
  MATCH_FORMAT_PRESETS.filter(
    (preset) => preset.preference !== 'bo3' && preset.preference !== 'bo5',
  ),
);

const activeExtendedPreset = computed(() =>
  extendedPresets.value.find((preset) => preset.preference === bracketStore.matchFormatPreference),
);

const selectFormat = (preference: MatchFormatPreference) => {
  bracketStore.setTournamentMatchFormat(preference);
};

const matchFormatSummary = computed(() => {
  const pref = bracketStore.matchFormatPreference;
  const resolved = bracketStore.activeMatchFormat;
  const ft = t('matchFormatFtLabel', { wins: resolved.targetWins });
  if (pref === 'auto') {
    return bracketStore.attached.provider !== null
      ? `${t('matchFormatAuto')} · Bo${resolved.bestOf} (${ft})`
      : `${t('matchFormatAuto')} · Bo3/Bo5`;
  }
  return `Bo${resolved.bestOf} (${ft})`;
});

const missingGamePack = computed(() => {
  if (!packRegistry.registry) return false;
  if (!activeGameName.value) {
    return packRegistry.installedPackIds.length === 0;
  }
  return !packRegistry.isGameAvailable(activeGameName.value);
});

const packsSearchLocation = computed(() =>
  activeGameName.value ? { path: '/packs', query: { q: activeGameName.value } } : '/packs',
);

const isAnythingFilled = computed(() => {
  const sb = scoreboardStore.scoreboard;
  return Boolean(
    bracketStore.activeMatch ||
    sb.leftCharacter ||
    sb.rightCharacter ||
    sb.leftSecondaryCharacters.some(Boolean) ||
    sb.rightSecondaryCharacters.some(Boolean) ||
    sb.leftAssist ||
    sb.rightAssist ||
    sb.leftScore ||
    sb.rightScore ||
    sb.leftPlayerId ||
    sb.rightPlayerId ||
    sb.leftNameOverride ||
    sb.rightNameOverride ||
    sb.leftTeamOverride ||
    sb.rightTeamOverride ||
    sb.leftCountryOverride ||
    sb.rightCountryOverride ||
    sb.leftPartner.playerId ||
    sb.leftPartner.nameOverride ||
    sb.leftPartner.teamOverride ||
    sb.leftPartner.countryOverride ||
    sb.rightPartner.playerId ||
    sb.rightPartner.nameOverride ||
    sb.rightPartner.teamOverride ||
    sb.rightPartner.countryOverride ||
    sb.leftBracketStatus ||
    sb.rightBracketStatus,
  );
});

const handleSwap = () => {
  if (swapResetTimer) {
    clearTimeout(swapResetTimer);
  }
  isSwapping.value = true;
  scoreboardStore.swapPlayers();
  notifyInfo(t('scoreboardPlayersSwapped'));
  swapResetTimer = setTimeout(() => {
    isSwapping.value = false;
    swapResetTimer = null;
  }, 250);
};

onBeforeUnmount(() => {
  if (swapResetTimer) {
    clearTimeout(swapResetTimer);
    swapResetTimer = null;
  }
});

const hasScores = computed(
  () => scoreboardStore.scoreboard.leftScore > 0 || scoreboardStore.scoreboard.rightScore > 0,
);

const handleResetScores = () => {
  scoreboardStore.resetScores();
  notifyInfo(t('scoreboardScoresReset'));
};

const activeShortcut = (action: 'swapSides' | 'resetScores' | 'clearScoreboard') =>
  shortcutSettingsStore.shortcutsEnabled ? shortcutSettingsStore.shortcuts[action] : '';

const handleClear = async () => {
  const confirmed = await confirmAction({
    title: t('scoreboardClear'),
    message: t('scoreboardClearConfirm'),
    destructive: true,
  });
  if (!confirmed) return;

  scoreboardStore.clearAll();
  bracketStore.setActiveMatch(null);
  notifyInfo(t('scoreboardCleared'));
};
</script>

<template>
  <div class="match-console">
    <div class="match-console__header">
      <span class="match-console__title">{{ t('scoreboardConsoleTitle') }}</span>
      <span
        v-if="activeGameName && rosterCount > 0"
        class="app-chip app-chip--neutral app-chip--mono"
      >
        {{ activeRosterSummary }}
      </span>
    </div>

    <div class="match-console__body">
      <div class="game-switcher-wrap">
        <div
          class="game-hero-trigger"
          :class="{ 'is-empty': !activeGameName, 'is-open': gameMenuOpen }"
        >
          <img
            v-if="activeHeroUrl"
            :src="activeHeroUrl"
            alt=""
            decoding="async"
            class="game-hero-trigger__backdrop"
            @error="heroLoadError = true"
          />
          <div class="game-hero-trigger__scrim" aria-hidden="true" />

          <div class="game-hero-trigger__content">
            <button type="button" class="game-hero-trigger__main">
              <div class="game-hero-trigger__emblem">
                <img
                  v-if="activeLogoUrl"
                  :src="activeLogoUrl"
                  alt=""
                  decoding="async"
                  class="game-hero-trigger__logo"
                  @error="logoLoadError = true"
                />
                <QIcon v-else name="sports_esports" size="20px" class="game-hero-trigger__icon" />
              </div>

              <div class="game-hero-trigger__text">
                <span class="game-hero-trigger__eyebrow">{{ t('scoreboardLabelGame') }}</span>
                <span class="game-hero-trigger__name ellipsis">
                  {{ activeGameName || t('scoreboardNoGameSelected') }}
                </span>
              </div>
            </button>

            <div class="game-hero-trigger__trailing">
              <QBtn
                v-if="activeGameName"
                flat
                round
                dense
                size="xs"
                icon="close"
                color="grey-4"
                class="game-hero-trigger__clear"
                :aria-label="t('scoreboardClearGame')"
                @click.stop="clearSelectedGame"
              >
                <QTooltip
                  class="glass-tooltip"
                  anchor="top middle"
                  self="bottom middle"
                  :offset="[0, 6]"
                >
                  {{ t('scoreboardClearGame') }}
                </QTooltip>
              </QBtn>
              <QIcon
                name="expand_more"
                size="18px"
                class="game-hero-trigger__chevron"
                :class="{ 'is-rotated': gameMenuOpen }"
              />
            </div>
          </div>

          <QMenu
            v-model="gameMenuOpen"
            fit
            class="glass-panel glass-dropdown game-switcher-menu"
            :offset="[0, 6]"
          >
            <div class="game-switcher-menu__search">
              <QInput
                v-model="gameSearchQuery"
                dense
                outlined
                autofocus
                clearable
                clear-value=""
                color="primary"
                :placeholder="t('scoreboardSearchGames')"
                class="game-switcher-menu__input"
              >
                <template #prepend>
                  <QIcon name="search" size="16px" />
                </template>
              </QInput>
            </div>

            <QList dense class="game-switcher-menu__list">
              <QItem
                v-for="option in filteredGameOptions"
                :key="option.value"
                clickable
                :active="option.value === activeGameName"
                active-class="game-option--active"
                class="game-option"
                @click="selectGameFromMenu(option.value)"
              >
                <QItemSection avatar class="game-option__avatar">
                  <img
                    v-if="option.logoUrl"
                    :src="option.logoUrl"
                    alt=""
                    loading="lazy"
                    decoding="async"
                    class="game-option__logo"
                    @error="markOptionLogoError(option.registryEntry.id)"
                  />
                  <span
                    v-else
                    class="game-option__swatch"
                    :style="{
                      background: `linear-gradient(135deg, ${option.registryEntry.palette.start}, ${option.registryEntry.palette.end})`,
                    }"
                  />
                </QItemSection>
                <QItemSection>
                  <QItemLabel class="ellipsis game-option__name">{{ option.label }}</QItemLabel>
                  <QItemLabel caption class="game-option__meta">
                    {{ option.rosterMeta }}
                  </QItemLabel>
                </QItemSection>
                <QItemSection v-if="option.value === activeGameName" side>
                  <QIcon name="check" size="15px" color="primary" />
                </QItemSection>
              </QItem>

              <div v-if="filteredGameOptions.length === 0" class="game-switcher-menu__empty">
                {{ t('scoreboardNoGamesFound') }}
              </div>
            </QList>

            <QSeparator />

            <RouterLink
              to="/packs"
              class="game-switcher-menu__footer"
              @click="gameMenuOpen = false"
            >
              <QIcon name="inventory_2" size="14px" />
              <span>{{ t('scoreboardManagePacks') }}</span>
            </RouterLink>
          </QMenu>
        </div>

        <RouterLink
          v-if="missingGamePack"
          :to="packsSearchLocation"
          class="missing-pack-link row items-center q-gutter-x-xs"
        >
          <QIcon name="download" size="14px" />
          <span>{{ t('scoreboardMissingPackHint') }}</span>
        </RouterLink>
      </div>

      <div class="format-section">
        <div class="format-section__header">
          <span class="format-section__label">{{ t('scoreboardFormatLabel') }}</span>
          <span class="format-section__summary">{{ matchFormatSummary }}</span>
        </div>

        <div class="format-segmented">
          <button
            type="button"
            class="format-segmented__btn"
            :class="{ 'is-active': bracketStore.matchFormatPreference === 'auto' }"
            @click="selectFormat('auto')"
          >
            {{ t('matchFormatAuto') }}
          </button>

          <button
            type="button"
            class="format-segmented__btn"
            :class="{ 'is-active': bracketStore.matchFormatPreference === 'bo3' }"
            @click="selectFormat('bo3')"
          >
            Bo3
          </button>

          <button
            type="button"
            class="format-segmented__btn"
            :class="{ 'is-active': bracketStore.matchFormatPreference === 'bo5' }"
            @click="selectFormat('bo5')"
          >
            Bo5
          </button>

          <button
            type="button"
            class="format-segmented__btn format-segmented__btn--more"
            :class="{ 'is-active': Boolean(activeExtendedPreset) }"
          >
            <span>
              {{
                activeExtendedPreset
                  ? t('matchFormatFtLabel', { wins: activeExtendedPreset.targetWins })
                  : t('scoreboardFormatMore')
              }}
            </span>
            <QIcon name="arrow_drop_down" size="15px" />
            <QMenu class="glass-panel glass-dropdown" auto-close>
              <QList dense>
                <QItem
                  v-for="preset in extendedPresets"
                  :key="preset.preference"
                  clickable
                  :active="bracketStore.matchFormatPreference === preset.preference"
                  active-class="text-primary text-weight-bold"
                  @click="selectFormat(preset.preference)"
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
          </button>

          <QTooltip class="glass-tooltip" anchor="top middle" self="bottom middle" :offset="[0, 8]">
            {{
              t('matchFormatBadgeTooltip', {
                bestOf: bracketStore.activeMatchFormat.bestOf,
                wins: bracketStore.activeMatchFormat.targetWins,
              })
            }}
          </QTooltip>
        </div>
      </div>

      <div class="match-console__deck">
        <QBtn
          outline
          color="white"
          no-caps
          class="full-width subtle-action-btn deck-swap-btn"
          @click="handleSwap"
        >
          <div class="deck-swap-btn__inner">
            <div class="deck-swap-btn__label">
              <QIcon
                name="swap_horiz"
                size="18px"
                class="icon-spin-180"
                :class="{ 'is-spinning': isSwapping }"
              />
              <span>{{ t('scoreboardSwap') }}</span>
            </div>
            <KeycapHint :keys="activeShortcut('swapSides')" />
          </div>
          <QTooltip class="glass-tooltip" anchor="top middle" self="bottom middle" :offset="[0, 8]">
            {{
              t('tooltipSwapPlayers', {
                shortcut: activeShortcut('swapSides') || '-',
              })
            }}
          </QTooltip>
        </QBtn>

        <div class="match-console__utility-row">
          <QBtn
            outline
            color="grey-4"
            no-caps
            class="subtle-action-btn deck-utility-btn"
            :disable="!hasScores"
            @click="handleResetScores"
          >
            <div class="deck-utility-btn__inner">
              <QIcon name="restart_alt" size="16px" />
              <span class="ellipsis">{{ t('scoreboardResetScores') }}</span>
              <KeycapHint :keys="activeShortcut('resetScores')" />
            </div>
            <QTooltip
              class="glass-tooltip"
              anchor="top middle"
              self="bottom middle"
              :offset="[0, 8]"
            >
              {{ t('tooltipResetScores') }}
            </QTooltip>
          </QBtn>

          <QBtn
            outline
            color="grey-4"
            no-caps
            class="subtle-action-btn deck-utility-btn deck-utility-btn--clear"
            :disable="!isAnythingFilled"
            @click="handleClear"
          >
            <div class="deck-utility-btn__inner">
              <QIcon name="clear_all" size="16px" />
              <span class="ellipsis">{{ t('scoreboardClear') }}</span>
              <KeycapHint :keys="activeShortcut('clearScoreboard')" />
            </div>
            <QTooltip
              class="glass-tooltip"
              anchor="top middle"
              self="bottom middle"
              :offset="[0, 8]"
            >
              {{ t('tooltipClearScoreboard') }}
            </QTooltip>
          </QBtn>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped lang="scss">
.match-console {
  display: flex;
  flex-direction: column;
  gap: 14px;
  height: 100%;
}

.match-console__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.match-console__title {
  font-size: 0.88rem;
  font-weight: 600;
  color: var(--text-base);
  letter-spacing: 0.01em;
}

.match-console__body {
  display: flex;
  flex-direction: column;
  gap: 14px;
  flex: 1;
}

.game-switcher-wrap {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.game-hero-trigger {
  position: relative;
  width: 100%;
  min-height: 62px;
  padding: 10px 12px;
  border-radius: 10px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.03);
  color: var(--text-base);
  text-align: left;
  cursor: pointer;
  overflow: hidden;
  transition:
    border-color 0.2s ease,
    background-color 0.2s ease,
    box-shadow 0.2s ease;

  &:hover,
  &.is-open {
    border-color: var(--border-medium);
    background: rgba(255, 255, 255, 0.055);
  }

  &.is-open {
    box-shadow: 0 0 0 1px rgba(230, 107, 60, 0.35);
    border-color: rgba(230, 107, 60, 0.55);
  }
}

.game-hero-trigger__backdrop {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
  opacity: 0.22;
  filter: blur(4px) saturate(1.2);
  transform: scale(1.08);
  pointer-events: none;
}

.game-hero-trigger__scrim {
  position: absolute;
  inset: 0;
  background: linear-gradient(
    90deg,
    rgba(12, 14, 20, 0.82) 0%,
    rgba(12, 14, 20, 0.58) 55%,
    rgba(12, 14, 20, 0.85) 100%
  );
  pointer-events: none;
}

.game-hero-trigger__content {
  position: relative;
  z-index: 1;
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.game-hero-trigger__main {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: 1;
  min-width: 0;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
}

.game-hero-trigger__emblem {
  width: 38px;
  height: 38px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.35);
  border: 1px solid rgba(255, 255, 255, 0.1);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 4px;
  flex-shrink: 0;
}

.game-hero-trigger__logo {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
}

.game-hero-trigger__icon {
  color: var(--text-muted);
}

.game-hero-trigger__text {
  display: flex;
  flex-direction: column;
  min-width: 0;
  flex: 1;
  gap: 1px;
}

.game-hero-trigger__eyebrow {
  font-size: 0.64rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.07em;
  color: var(--text-muted);
}

.game-hero-trigger__name {
  font-size: 0.88rem;
  font-weight: 600;
  color: var(--text-base);

  .is-empty & {
    color: var(--text-muted);
    font-weight: 500;
  }
}

.game-hero-trigger__trailing {
  display: flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
}

.game-hero-trigger__clear {
  opacity: 0.65;

  &:hover {
    opacity: 1;
  }
}

.game-hero-trigger__chevron {
  color: var(--text-muted);
  transition: transform 0.2s ease;

  &.is-rotated {
    transform: rotate(180deg);
  }
}

.game-switcher-menu {
  min-width: 240px;
}

.game-switcher-menu__search {
  padding: 8px;
  border-bottom: 1px solid var(--border-subtle);
}

.game-switcher-menu__input {
  :deep(.q-field__control) {
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.04);
    min-height: 32px;
  }

  :deep(.q-field__native) {
    font-size: 0.8rem;
    color: var(--text-base);
  }
}

.game-switcher-menu__list {
  max-height: 240px;
  overflow-y: auto;
  padding: 4px;
}

.game-option {
  border-radius: 6px;
  min-height: 38px;
}

.game-option--active {
  background: rgba(230, 107, 60, 0.18) !important;
  color: var(--q-primary) !important;
}

.game-option__avatar {
  min-width: 30px;
  padding-right: 8px;
}

.game-option__logo {
  width: 26px;
  height: 22px;
  object-fit: contain;
}

.game-option__swatch {
  width: 18px;
  height: 18px;
  border-radius: 5px;
  display: inline-block;
}

.game-option__name {
  font-size: 0.82rem;
  font-weight: 500;
}

.game-option__meta {
  font-size: 0.68rem;
  color: var(--text-muted);
  font-family: var(--font-mono);
}

.game-switcher-menu__empty {
  padding: 16px 12px;
  text-align: center;
  font-size: 0.78rem;
  color: var(--text-muted);
}

.game-switcher-menu__footer {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 8px 10px;
  font-size: 0.74rem;
  font-weight: 600;
  color: var(--text-muted);
  text-decoration: none;
  transition:
    color 0.15s ease,
    background-color 0.15s ease;

  &:hover {
    color: var(--q-primary);
    background: rgba(255, 255, 255, 0.04);
  }
}

.missing-pack-link {
  font-size: 0.73rem;
  color: var(--q-primary);
  text-decoration: none;
  opacity: 0.9;
  transition: opacity 0.2s ease;

  &:hover {
    opacity: 1;
    text-decoration: underline;
  }
}

.format-section {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.format-section__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.format-section__label {
  font-size: 0.68rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--text-muted);
}

.format-section__summary {
  font-size: 0.7rem;
  font-family: var(--font-mono);
  color: var(--text-muted);
}

.format-segmented {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 4px;
  padding: 4px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.format-segmented__btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 1px;
  height: 30px;
  padding: 0 4px;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  font-size: 0.74rem;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background-color 0.16s ease,
    color 0.16s ease,
    border-color 0.16s ease;

  &:hover:not(.is-active) {
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-base);
  }

  &.is-active {
    background: var(--bg-primary-transparent);
    color: var(--q-primary);
    border-color: rgba(230, 107, 60, 0.45);
  }
}

.match-console__deck {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-top: auto;
  padding-top: 10px;
  border-top: 1px solid var(--border-subtle);
}

.deck-swap-btn {
  border-radius: 8px;
  min-height: 38px;
  border-color: var(--border-medium);

  :deep(.q-btn__content) {
    width: 100%;
  }
}

.deck-swap-btn__inner {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  gap: 8px;
  padding: 0 4px;
}

.deck-swap-btn__label {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 0.82rem;
  font-weight: 600;
}

.match-console__utility-row {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.deck-utility-btn {
  min-width: 0;
  min-height: 36px;
  border-radius: 8px;
  font-size: 0.76rem;
  padding: 4px 8px;

  :deep(.q-btn__content) {
    width: 100%;
    min-width: 0;
  }

  &--clear:hover:not(:disabled) {
    border-color: rgba(255, 82, 82, 0.55) !important;
    color: #ff8a80 !important;
    background: rgba(255, 82, 82, 0.08) !important;
  }
}

.deck-utility-btn__inner {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  min-width: 0;
  max-width: 100%;
}
</style>
