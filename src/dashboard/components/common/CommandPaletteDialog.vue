<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { installedPacksRevision } from '@/bridge/characters';
import { getGameFormatByGame } from '@/shared/characters';
import { useConfirmDialog } from '../../composables/useConfirmDialog';
import { useNotify } from '../../composables/useNotify';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { t } from '../../i18n';
import { useBracketStore } from '../../stores/bracket';
import { useScoreboardStore } from '../../stores/scoreboard';
import { useShortcutSettingsStore } from '../../stores/shortcut-settings';
import { type CommandPaletteItem, filterCommandPaletteItems } from '../../util/command-palette';
import KeycapHint from './KeycapHint.vue';

defineOptions({ name: 'CommandPaletteDialog' });

const route = useRoute();
const router = useRouter();
const bracketStore = useBracketStore();
const scoreboardStore = useScoreboardStore();
const shortcutSettingsStore = useShortcutSettingsStore();
const ux = useDashboardUi();
const { confirmAction } = useConfirmDialog();
const { notifyInfo } = useNotify();

const query = ref('');
const selectedIndex = ref(0);
const searchInputRef = ref<{ focus: () => void } | null>(null);
const listRef = ref<{ $el?: HTMLElement } | null>(null);

const scrollSelectedIntoView = () => {
  void nextTick(() => {
    const listEl = listRef.value?.$el;
    if (!listEl) return;
    const activeEl = listEl.querySelectorAll<HTMLElement>('.palette-item')[selectedIndex.value];
    activeEl?.scrollIntoView({ block: 'nearest' });
  });
};

const allItems = computed<CommandPaletteItem[]>(() => {
  void installedPacksRevision.value;
  const activeShortcut = (
    action: 'swapSides' | 'resetScores' | 'clearScoreboard' | 'openReport',
  ) => (shortcutSettingsStore.shortcutsEnabled ? shortcutSettingsStore.shortcuts[action] : '');
  const items: CommandPaletteItem[] = [
    {
      id: 'nav-dashboard',
      label: t('menuDashboard'),
      subtitle: '/',
      keywords: ['home', 'scoreboard', 'live', 'inicio', 'marcador', 'directo'],
      category: 'navigation',
      icon: 'dashboard',
      action: () => void router.push('/'),
    },
    {
      id: 'nav-tournament',
      label: t('menuTournament'),
      subtitle: '/tournament',
      keywords: ['bracket', 'stream queue', 'matches', 'torneo', 'partidas', 'cola'],
      category: 'navigation',
      icon: 'account_tree',
      action: () => void router.push('/tournament'),
    },
    {
      id: 'nav-graphics',
      label: t('menuGraphics'),
      subtitle: '/graphics',
      keywords: ['obs', 'overlay', 'browser source', 'graficos', 'escenas'],
      category: 'navigation',
      icon: 'collections',
      action: () => void router.push('/graphics'),
    },
    {
      id: 'nav-packs',
      label: t('menuPacks'),
      subtitle: '/packs',
      keywords: [
        'characters',
        'renders',
        'games',
        'assists',
        'kameos',
        'tag',
        'duo',
        'personajes',
        'juegos',
        'asistencias',
      ],
      category: 'navigation',
      icon: 'sports_esports',
      action: () => void router.push('/packs'),
    },
    {
      id: 'nav-players',
      label: t('menuPlayers'),
      subtitle: '/players',
      keywords: ['roster', 'gamertag', 'profiles', 'jugadores', 'perfiles'],
      category: 'navigation',
      icon: 'groups',
      action: () => void router.push('/players'),
    },
    {
      id: 'nav-settings-general',
      label: t('menuSettings'),
      subtitle: t('settingsCategoryGeneral'),
      keywords: [
        'settings',
        'preferences',
        'language',
        'country',
        'ajustes',
        'configuracion',
        'idioma',
        'pais',
      ],
      category: 'navigation',
      icon: 'settings',
      shortcut: 'Ctrl+,',
      action: () => ux.openSettings('general'),
    },
    {
      id: 'nav-settings-shortcuts',
      label: `${t('menuSettings')} — ${t('settingsTabShortcuts')}`,
      subtitle: t('settingsTabShortcuts'),
      keywords: ['hotkeys', 'shortcuts', 'bindings', 'atajos', 'teclado', 'teclas'],
      category: 'navigation',
      icon: 'keyboard',
      action: () => ux.openSettings('shortcuts'),
    },
    {
      id: 'nav-settings-integrations',
      label: `${t('menuSettings')} — ${t('settingsCategoryIntegrations')}`,
      subtitle: t('settingsCategoryIntegrations'),
      keywords: ['start.gg', 'challonge', 'oauth', 'api', 'integraciones', 'cuentas'],
      category: 'navigation',
      icon: 'hub',
      action: () => ux.openSettings('integrations'),
    },
    {
      id: 'scoreboard-swap',
      label: t('commandPaletteSwapPlayers'),
      keywords: ['swap', 'sides', 'flip', 'intercambiar', 'lados', 'cambiar'],
      category: 'scoreboard',
      icon: 'swap_horiz',
      shortcut: activeShortcut('swapSides'),
      action: () => {
        scoreboardStore.swapPlayers();
        notifyInfo(t('scoreboardPlayersSwapped'));
      },
    },
    {
      id: 'scoreboard-reset',
      label: t('commandPaletteResetScores'),
      keywords: ['zero', 'reset', 'scores', 'reiniciar', 'marcador', 'cero'],
      category: 'scoreboard',
      icon: 'restart_alt',
      shortcut: activeShortcut('resetScores'),
      action: () => {
        scoreboardStore.resetScores();
        notifyInfo(t('scoreboardScoresReset'));
      },
    },
    {
      id: 'scoreboard-clear',
      label: t('commandPaletteClearScoreboard'),
      keywords: ['clear', 'clean', 'empty', 'limpiar', 'vaciar', 'marcador'],
      category: 'scoreboard',
      icon: 'cleaning_services',
      shortcut: activeShortcut('clearScoreboard'),
      action: () => {
        void (async () => {
          const confirmed = await confirmAction({
            title: t('scoreboardClear'),
            message: t('scoreboardClearConfirm'),
            destructive: true,
          });
          if (!confirmed) return;
          scoreboardStore.clearAll();
          bracketStore.setActiveMatch(null);
          notifyInfo(t('scoreboardCleared'));
        })();
      },
    },
    {
      id: 'help-guide',
      label: t('commandPaletteOpenGuide'),
      keywords: ['help', 'shortcuts', 'tutorial', 'ayuda', 'guia'],
      category: 'help',
      icon: 'help_outline',
      shortcut: '?',
      action: () => ux.openQuickGuide(),
    },
    {
      id: 'help-tour',
      label: t('commandPaletteStartTour'),
      keywords: ['tour', 'onboarding', 'walkthrough', 'guide', 'recorrido', 'guia', 'tutorial'],
      category: 'help',
      icon: 'explore',
      action: () => {
        ux.startTourForRoute(route.path, () => router.push('/'));
      },
    },
    {
      id: 'help-tour-reset',
      label: t('commandPaletteResetTours'),
      keywords: ['tour', 'reset', 'onboarding', 'reiniciar', 'recorrido'],
      category: 'help',
      icon: 'restart_alt',
      action: () => {
        ux.resetAllTours();
        notifyInfo(t('tourResetDoneToast'));
      },
    },
    {
      id: 'help-about',
      label: t('menuAbout'),
      keywords: ['about', 'version', 'changelog', 'credits', 'updates', 'acerca', 'cambios'],
      category: 'help',
      icon: 'info',
      action: () => ux.openAbout('general'),
    },
  ];

  const activeGameFormat = getGameFormatByGame(scoreboardStore.scoreboard.game);
  if (activeGameFormat.charactersPerSide >= 2) {
    items.push(
      {
        id: 'scoreboard-swap-left-slots',
        label: t('commandPaletteSwapLeftSlots'),
        keywords: ['swap', 'rotate', 'tag', 'order', 'left', 'intercambiar', 'orden', 'izquierda'],
        category: 'scoreboard',
        icon: 'swap_vert',
        action: () => {
          scoreboardStore.swapSideSlots('left');
        },
      },
      {
        id: 'scoreboard-swap-right-slots',
        label: t('commandPaletteSwapRightSlots'),
        keywords: ['swap', 'rotate', 'tag', 'order', 'right', 'intercambiar', 'orden', 'derecha'],
        category: 'scoreboard',
        icon: 'swap_vert',
        action: () => {
          scoreboardStore.swapSideSlots('right');
        },
      },
    );
  }
  if (activeGameFormat.maxPlayersPerSide >= 2) {
    items.push(
      {
        id: 'scoreboard-toggle-left-duo',
        label: t('commandPaletteToggleLeftDuo'),
        keywords: ['duo', '2p', '1p', 'solo', 'partner', 'left', 'izquierda'],
        category: 'scoreboard',
        icon: 'groups',
        action: () => {
          scoreboardStore.setSideDuoEnabled('left', !scoreboardStore.scoreboard.leftDuoEnabled);
        },
      },
      {
        id: 'scoreboard-toggle-right-duo',
        label: t('commandPaletteToggleRightDuo'),
        keywords: ['duo', '2p', '1p', 'solo', 'partner', 'right', 'derecha'],
        category: 'scoreboard',
        icon: 'groups',
        action: () => {
          scoreboardStore.setSideDuoEnabled('right', !scoreboardStore.scoreboard.rightDuoEnabled);
        },
      },
    );
  }

  if (bracketStore.activeMatch) {
    items.push({
      id: 'scoreboard-report',
      label: t('commandPaletteOpenReport'),
      subtitle: bracketStore.activeMatch.fullRoundText,
      keywords: ['report', 'submit', 'winner'],
      category: 'scoreboard',
      icon: 'emoji_events',
      shortcut: activeShortcut('openReport'),
      action: () => {
        void router.push('/').then(() => bracketStore.requestOpenActiveMatchReport());
      },
    });
  }

  for (const saved of bracketStore.savedTournaments.slice(0, 6)) {
    items.push({
      id: `tournament-${saved.key}`,
      label: t('commandPaletteSwitchTournament', { name: saved.name }),
      subtitle: `${saved.provider} · ${saved.slug}`,
      keywords: ['switch', saved.provider, saved.slug],
      category: 'tournament',
      icon: saved.isFavorite ? 'star' : 'history',
      action: () => {
        void bracketStore.quickSwitchTournament(saved);
        void router.push('/tournament');
      },
    });
  }

  return items;
});

const filteredItems = computed(() => filterCommandPaletteItems(allItems.value, query.value));

watch(filteredItems, () => {
  selectedIndex.value = 0;
});

watch(
  () => ux.commandPaletteOpen.value,
  async (open) => {
    if (open) {
      query.value = '';
      selectedIndex.value = 0;
      await nextTick();
      searchInputRef.value?.focus();
    }
  },
  { immediate: true },
);

const runItem = (item: CommandPaletteItem) => {
  ux.commandPaletteOpen.value = false;
  item.action();
};

const onKeydown = (event: KeyboardEvent) => {
  const count = filteredItems.value.length;
  if (count === 0) return;

  if (event.key === 'ArrowDown') {
    event.preventDefault();
    selectedIndex.value = (selectedIndex.value + 1) % count;
    scrollSelectedIntoView();
  } else if (event.key === 'ArrowUp') {
    event.preventDefault();
    selectedIndex.value = (selectedIndex.value - 1 + count) % count;
    scrollSelectedIntoView();
  } else if (event.key === 'Enter') {
    const selected = filteredItems.value[selectedIndex.value];
    if (selected) {
      event.preventDefault();
      runItem(selected);
    }
  }
};
</script>

<template>
  <QDialog
    v-model="ux.commandPaletteOpen.value"
    position="top"
    backdrop-filter="blur(4px) brightness(60%)"
  >
    <QCard class="glass-panel card-accent-top palette-card q-mt-xl" @keydown="onKeydown">
      <div class="palette-header">
        <QInput
          ref="searchInputRef"
          v-model="query"
          dense
          outlined
          autofocus
          clearable
          clear-value=""
          color="primary"
          :placeholder="t('commandPalettePlaceholder')"
          class="desk-field"
        >
          <template #prepend>
            <QIcon name="search" color="primary" size="18px" />
          </template>
          <template #append>
            <KeycapHint keys="Esc" force />
          </template>
        </QInput>
      </div>

      <QList v-if="filteredItems.length > 0" ref="listRef" dense class="palette-list">
        <QItem
          v-for="(item, idx) in filteredItems"
          :key="item.id"
          clickable
          :active="idx === selectedIndex"
          active-class="palette-item-active"
          class="palette-item"
          @mouseenter="selectedIndex = idx"
          @click="runItem(item)"
        >
          <QItemSection avatar class="palette-item__avatar">
            <QIcon
              :name="item.icon"
              size="18px"
              :color="idx === selectedIndex ? 'primary' : 'grey-5'"
            />
          </QItemSection>
          <QItemSection class="min-w-0">
            <QItemLabel class="text-body2 ellipsis">
              {{ item.label }}
            </QItemLabel>
            <QItemLabel v-if="item.subtitle" caption class="ellipsis palette-item__subtitle">
              {{ item.subtitle }}
            </QItemLabel>
          </QItemSection>
          <QItemSection v-if="item.shortcut" side>
            <KeycapHint :keys="item.shortcut" force />
          </QItemSection>
        </QItem>
      </QList>

      <div v-else class="palette-empty text-center text-caption text-grey-5">
        <QIcon name="search_off" size="22px" class="q-mb-xs" style="opacity: 0.5" />
        <div>{{ t('commandPaletteEmpty') }}</div>
      </div>

      <div class="palette-footer">
        <div class="palette-footer__hints">
          <KeycapHint keys="↑↓" force />
          <KeycapHint keys="↵" force />
          <KeycapHint keys="Esc" force />
        </div>
        <span class="palette-footer__count">
          {{ filteredItems.length }} / {{ allItems.length }}
        </span>
      </div>
    </QCard>
  </QDialog>
</template>

<style scoped lang="scss">
.palette-card {
  width: min(560px, 92vw);
  max-width: 92vw;
  border-radius: 12px !important;
}

.palette-header {
  padding: 12px 14px;
  border-bottom: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.18);
}

.palette-list {
  max-height: 360px;
  overflow-y: auto;
  padding: 8px;
}

.palette-item {
  border-radius: 8px;
  border: 1px solid transparent;
  margin-bottom: 2px;
  content-visibility: auto;
  contain-intrinsic-size: auto 42px;
  transition:
    background-color 0.12s ease,
    border-color 0.12s ease;
}

.palette-item__avatar {
  min-width: 30px;
  padding-right: 8px;
}

.palette-item__subtitle {
  color: var(--text-muted);
}

.palette-item-active {
  background: var(--bg-primary-transparent) !important;
  border-color: rgba(230, 107, 60, 0.42);
  color: var(--text-base);
}

.palette-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 28px 16px;
}

.palette-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 14px;
  border-top: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.18);
}

.palette-footer__hints {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.palette-footer__count {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
  font-size: 0.7rem;
  color: var(--text-muted);
}

.min-w-0 {
  min-width: 0;
}
</style>
