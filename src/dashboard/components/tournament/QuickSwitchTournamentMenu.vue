<script setup lang="ts">
import { computed } from 'vue';
import startggSvgUrl from '../../assets/startgg.svg';
import challongeIcoUrl from '../../assets/challonge.ico';
import { useBracketStore, type SavedTournamentEntry } from '../../stores/bracket';
import { t } from '../../i18n';

defineOptions({ name: 'QuickSwitchTournamentMenu' });

const emit = defineEmits<{
  select: [entry: SavedTournamentEntry];
}>();

const bracketStore = useBracketStore();

const sections = computed(() =>
  [
    {
      key: 'favorites',
      label: t('savedTournamentsFavorites'),
      entries: bracketStore.savedTournaments.filter((entry) => entry.isFavorite),
    },
    {
      key: 'recent',
      label: t('savedTournamentsRecent'),
      entries: bracketStore.savedTournaments.filter((entry) => !entry.isFavorite),
    },
  ].filter((section) => section.entries.length > 0),
);

const isCurrentEntry = (entry: SavedTournamentEntry) =>
  bracketStore.attached.provider === entry.provider &&
  bracketStore.attached.tournamentSlug === entry.slug;
</script>

<template>
  <QMenu class="glass-panel glass-dropdown quick-switch-menu" anchor="bottom left" self="top left">
    <QList dense class="quick-switch-list">
      <div v-if="sections.length === 0" class="text-caption text-grey-5 q-pa-md text-center">
        {{ t('noSavedTournaments') }}
      </div>

      <template v-for="(section, sectionIdx) in sections" :key="section.key">
        <QSeparator v-if="sectionIdx > 0" class="q-my-xs" />
        <QItemLabel header class="text-caption text-grey-5 q-py-xs">
          {{ section.label }}
        </QItemLabel>
        <QItem
          v-for="entry in section.entries"
          :key="entry.key"
          v-close-popup
          clickable
          :active="isCurrentEntry(entry)"
          active-class="quick-switch-active"
          @click="emit('select', entry)"
        >
          <QItemSection avatar style="min-width: 28px">
            <img
              :src="entry.provider === 'startgg' ? startggSvgUrl : challongeIcoUrl"
              :alt="entry.provider"
              class="provider-mini-icon"
            />
          </QItemSection>
          <QItemSection class="min-w-0">
            <QItemLabel class="ellipsis text-weight-medium">
              {{ entry.name }}
            </QItemLabel>
            <QItemLabel v-if="entry.startggEventName" caption class="ellipsis text-grey-5">
              {{ entry.startggEventName }}
            </QItemLabel>
          </QItemSection>
          <QItemSection side>
            <div class="row items-center no-wrap q-gutter-x-xs">
              <QBtn
                flat
                round
                dense
                size="xs"
                :icon="entry.isFavorite ? 'star' : 'star_border'"
                :color="entry.isFavorite ? 'primary' : 'grey-5'"
                @click.stop="bracketStore.toggleFavoriteTournament(entry.key)"
              >
                <QTooltip class="glass-tooltip">
                  {{ t('toggleFavoriteTooltip') }}
                </QTooltip>
              </QBtn>
              <QBtn
                flat
                round
                dense
                size="xs"
                icon="close"
                color="grey-6"
                @click.stop="bracketStore.removeSavedTournament(entry.key)"
              >
                <QTooltip class="glass-tooltip">
                  {{ t('removeSavedTournamentTooltip') }}
                </QTooltip>
              </QBtn>
            </div>
          </QItemSection>
        </QItem>
      </template>
    </QList>
  </QMenu>
</template>

<style scoped>
.quick-switch-list {
  min-width: 280px;
  max-width: 360px;
}

.provider-mini-icon {
  width: 16px;
  height: 16px;
  object-fit: contain;
}

.min-w-0 {
  min-width: 0;
}

.quick-switch-active {
  background: var(--bg-primary-transparent);
  color: var(--q-primary);
}
</style>
