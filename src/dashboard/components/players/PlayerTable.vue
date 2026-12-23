<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue';
import type { QTableColumn } from 'quasar';
import { getCountryLabel } from '@/shared/countries';
import type { Schemas } from '@/types';
import challongeIcoUrl from '../../assets/challonge.ico';
import startggSvgUrl from '../../assets/startgg.svg';
import twitchSvgUrl from '../../assets/twitch.svg';
import { locale, t } from '../../i18n';
import type { ActiveTournamentSummary } from '../../stores/players';
import { getTournamentKey, type TournamentParticipation } from '../../stores/tournament-players';
import { getFlagSvgUrl } from '../../util/flags';

defineOptions({ name: 'PlayerTable' });

type Player = Schemas.Players[string];

export interface PlayerRow extends Player {
  id: string;
}

export type PlayerStatusFilter = 'all' | 'saved' | 'tournament';
export type PlayerSourceFilter = 'all' | 'startgg' | 'challonge' | 'local';

export interface Props {
  rows: PlayerRow[];
  selected?: PlayerRow[];
  duplicateCount?: number;
  isTournamentOnly: (id: string) => boolean;
  playerTournaments: (id: string) => TournamentParticipation[];
  activeTournaments?: ActiveTournamentSummary[];
  playerSources: (id: string) => ('startgg' | 'challonge')[];
  formatExpiresAt: (ts: number) => string;
}

const props = withDefaults(defineProps<Props>(), {
  selected: () => [],
  duplicateCount: 0,
  activeTournaments: () => [],
});

const emit = defineEmits<{
  'update:selected': [value: PlayerRow[]];
  'new-player': [];
  'import-tournament': [];
  'open-backup': [];
  'edit-player': [row: PlayerRow];
  'delete-player': [row: PlayerRow];
  'save-to-roster': [id: string];
  'bulk-save-to-roster': [];
  'bulk-team': [];
  'bulk-country': [];
  'bulk-merge': [];
  'bulk-delete': [];
  'review-duplicates': [];
}>();

const textFilter = ref('');
const statusFilter = ref<PlayerStatusFilter>('all');
const tournamentFilter = ref<string>('__all__');
const sourceFilter = ref<PlayerSourceFilter>('all');
const teamFilter = ref<string>('__all__');
const avatarErrors = reactive<Record<string, boolean>>({});

const selectedRows = computed({
  get: () => props.selected,
  set: (val: PlayerRow[]) => emit('update:selected', val),
});

const selectedHasTournamentOnly = computed(() =>
  selectedRows.value.some((row) => props.isTournamentOnly(row.id)),
);

const savedCount = computed(() => props.rows.filter((r) => !props.isTournamentOnly(r.id)).length);

const tournamentOnlyCount = computed(
  () => props.rows.filter((r) => props.isTournamentOnly(r.id)).length,
);

const tournamentFilterOptions = computed(() => [
  { label: t('playersFilterTournamentAll'), value: '__all__' },
  ...props.activeTournaments.map((entry) => ({
    label: `${entry.name} (${entry.playerCount})`,
    value: entry.key,
  })),
]);

watch(
  () => props.activeTournaments,
  (list) => {
    if (
      tournamentFilter.value !== '__all__' &&
      !list.some((entry) => entry.key === tournamentFilter.value)
    ) {
      tournamentFilter.value = '__all__';
    }
  },
);

const sourceOptions = computed(() => [
  { label: t('playersFilterSourceAll'), value: 'all' as PlayerSourceFilter },
  { label: 'start.gg', value: 'startgg' as PlayerSourceFilter },
  { label: 'Challonge', value: 'challonge' as PlayerSourceFilter },
  { label: t('playersFilterSourceLocal'), value: 'local' as PlayerSourceFilter },
]);

const teamOptions = computed(() => {
  const uniqueTeams = new Set<string>();
  let hasNoTeam = false;
  for (const r of props.rows) {
    const team = r.team.trim();
    if (team) uniqueTeams.add(team);
    else hasNoTeam = true;
  }
  const sorted = Array.from(uniqueTeams).sort((a, b) => a.localeCompare(b));
  const opts = [{ label: t('playersFilterTeamAll'), value: '__all__' }];
  if (hasNoTeam) {
    opts.push({ label: t('playersFilterTeamNone'), value: '__none__' });
  }
  for (const team of sorted) {
    opts.push({ label: team, value: team });
  }
  return opts;
});

const hasActiveFilters = computed(
  () =>
    Boolean(textFilter.value.trim()) ||
    statusFilter.value !== 'all' ||
    tournamentFilter.value !== '__all__' ||
    sourceFilter.value !== 'all' ||
    teamFilter.value !== '__all__',
);

const clearFilters = () => {
  textFilter.value = '';
  statusFilter.value = 'all';
  tournamentFilter.value = '__all__';
  sourceFilter.value = 'all';
  teamFilter.value = '__all__';
};

const providerDisplayName = (source: 'startgg' | 'challonge'): string =>
  source === 'startgg' ? 'start.gg' : 'Challonge';

const filteredRows = computed<PlayerRow[]>(() => {
  const q = textFilter.value.toLowerCase().trim();

  return props.rows.filter((row) => {
    const tournamentOnly = props.isTournamentOnly(row.id);
    if (statusFilter.value === 'saved' && tournamentOnly) return false;
    if (statusFilter.value === 'tournament' && !tournamentOnly) return false;

    if (tournamentFilter.value !== '__all__') {
      const matchesTournament = props
        .playerTournaments(row.id)
        .some(
          (entry) =>
            getTournamentKey(entry.source, entry.tournamentSlug) === tournamentFilter.value,
        );
      if (!matchesTournament) return false;
    }

    const sources = props.playerSources(row.id);
    if (sourceFilter.value === 'startgg' && !sources.includes('startgg')) return false;
    if (sourceFilter.value === 'challonge' && !sources.includes('challonge')) return false;
    if (sourceFilter.value === 'local' && sources.length > 0) return false;

    if (teamFilter.value === '__none__' && row.team.trim() !== '') return false;
    if (
      teamFilter.value !== '__all__' &&
      teamFilter.value !== '__none__' &&
      row.team.trim() !== teamFilter.value
    ) {
      return false;
    }

    if (!q) return true;
    return (
      row.gamertag.toLowerCase().includes(q) ||
      row.name.toLowerCase().includes(q) ||
      row.team.toLowerCase().includes(q) ||
      row.twitter.toLowerCase().includes(q) ||
      (row.twitch && row.twitch.toLowerCase().includes(q)) ||
      (row.country && getCountryLabel(row.country, locale.value).toLowerCase().includes(q)) ||
      props
        .playerTournaments(row.id)
        .some((entry) => entry.tournamentName.toLowerCase().includes(q))
    );
  });
});

const onRowClick = (evt: Event, row: PlayerRow) => {
  const target = evt.target instanceof HTMLElement ? evt.target : null;
  if (target?.closest('a, button, input, .q-checkbox, .q-btn, [role="checkbox"]')) {
    return;
  }
  emit('edit-player', row);
};

const columns = computed<QTableColumn<PlayerRow>[]>(() => [
  {
    name: 'gamertag',
    label: t('playersColGamertag'),
    field: 'gamertag',
    sortable: true,
    align: 'left',
  },
  { name: 'team', label: t('playersLabelTeam'), field: 'team', sortable: true, align: 'left' },
  {
    name: 'country',
    label: t('playersLabelCountry'),
    field: (row) => getCountryLabel(row.country, locale.value),
    sortable: true,
    align: 'left',
  },
  {
    name: 'socials',
    label: t('playersColSocials'),
    field: 'twitter',
    sortable: false,
    align: 'left',
  },
  {
    name: 'actions',
    label: t('playersLabelActions'),
    field: (row) => row.id,
    sortable: false,
    align: 'right',
  },
]);
</script>

<template>
  <div class="player-table-container">
    <Transition name="slide-fade">
      <div
        v-if="duplicateCount > 0"
        class="glass-panel q-pa-sm q-px-md row items-center justify-between q-mb-md duplicate-detected-bar"
      >
        <div class="row items-center q-gutter-x-sm text-warning">
          <QIcon name="merge_type" size="sm" />
          <span class="text-weight-bold text-subtitle2">
            {{ t('playersDuplicatesDetected', { count: duplicateCount }) }}
          </span>
        </div>
        <QBtn
          flat
          dense
          no-caps
          size="sm"
          color="warning"
          icon="launch"
          :label="t('playersReviewDuplicates')"
          @click="emit('review-duplicates')"
        />
      </div>
    </Transition>

    <Transition name="slide-fade">
      <div
        v-if="selectedRows.length > 0"
        class="glass-panel q-pa-sm q-px-md row items-center justify-between wrap q-gutter-y-xs q-mb-md bulk-selection-bar"
      >
        <div class="row items-center q-gutter-x-sm">
          <QIcon name="checklist" color="primary" size="sm" />
          <span class="text-weight-bold text-primary text-subtitle2">
            {{ t('playersBulkSelected', { count: selectedRows.length }) }}
          </span>
          <QBtn flat round dense size="xs" icon="close" color="grey-5" @click="selectedRows = []">
            <QTooltip>{{ t('playersBulkClearSelection') }}</QTooltip>
          </QBtn>
        </div>

        <div class="row items-center wrap q-gutter-xs">
          <QBtn
            v-if="selectedHasTournamentOnly"
            flat
            dense
            no-caps
            icon="bookmark_add"
            color="info"
            :label="t('playersBulkSave')"
            @click="emit('bulk-save-to-roster')"
          />
          <QBtn
            flat
            dense
            no-caps
            icon="badge"
            color="secondary"
            :label="t('playersBulkSetTeam')"
            @click="emit('bulk-team')"
          />
          <QBtn
            flat
            dense
            no-caps
            icon="flag"
            color="secondary"
            :label="t('playersBulkSetCountry')"
            @click="emit('bulk-country')"
          />
          <QBtn
            v-if="selectedRows.length >= 2"
            flat
            dense
            no-caps
            icon="merge_type"
            color="warning"
            :label="t('playersBulkMerge', { count: selectedRows.length })"
            @click="emit('bulk-merge')"
          />
          <QBtn
            flat
            dense
            no-caps
            icon="delete"
            color="negative"
            :label="t('playersBulkDelete')"
            @click="emit('bulk-delete')"
          />
        </div>
      </div>
    </Transition>

    <QTable
      v-model:selected="selectedRows"
      class="glass-panel card-accent-top dashboard-stagger-2"
      row-key="id"
      selection="multiple"
      :rows="filteredRows"
      :columns="columns"
      :rows-per-page-options="[10, 20, 50]"
      :rows-per-page-label="t('playersRecordsPerPage')"
      :pagination-label="
        (firstRowIndex, endRowIndex, totalRowsNumber) =>
          t('playersPaginationLabel', {
            first: firstRowIndex,
            last: endRowIndex,
            total: totalRowsNumber,
          })
      "
      @row-click="onRowClick"
    >
      <template #top>
        <div class="column full-width q-gutter-y-sm" data-tour="players-toolbar">
          <div class="row items-center full-width wrap q-gutter-y-sm" style="gap: 10px">
            <QBtn
              unelevated
              color="primary"
              icon="add"
              no-caps
              class="primary-action-btn"
              :label="t('playersNewPlayer')"
              @click="emit('new-player')"
            />
            <QBtn
              flat
              color="secondary"
              icon="emoji_events"
              no-caps
              class="select-toggle-btn"
              :label="t('playersImportPlayers')"
              @click="emit('import-tournament')"
            />
            <QBtn
              flat
              color="secondary"
              icon="storage"
              no-caps
              class="select-toggle-btn"
              :label="t('playersBackupHeader')"
              @click="emit('open-backup')"
            />

            <QSpace />

            <QInput
              v-model="textFilter"
              dense
              outlined
              debounce="120"
              color="primary"
              :placeholder="t('playersSearchPlaceholder')"
              class="players-search desk-field desk-field--compact"
              clearable
              clear-value=""
            >
              <template #prepend>
                <QIcon name="search" size="15px" />
              </template>
            </QInput>
          </div>

          <div v-if="rows.length > 0" class="filter-row">
            <div class="status-segmented" role="tablist">
              <button
                type="button"
                role="tab"
                :aria-selected="statusFilter === 'all'"
                class="status-segmented__btn"
                :class="{ 'is-active': statusFilter === 'all' }"
                @click="statusFilter = 'all'"
              >
                <span>{{ t('playersFilterAll') }}</span>
                <span class="status-segmented__count">{{ rows.length }}</span>
              </button>
              <button
                type="button"
                role="tab"
                :aria-selected="statusFilter === 'saved'"
                class="status-segmented__btn status-segmented__btn--positive"
                :class="{ 'is-active': statusFilter === 'saved' }"
                @click="statusFilter = 'saved'"
              >
                <span>{{ t('playersFilterSaved') }}</span>
                <span class="status-segmented__count">{{ savedCount }}</span>
              </button>
              <button
                type="button"
                role="tab"
                :aria-selected="statusFilter === 'tournament'"
                class="status-segmented__btn status-segmented__btn--info"
                :class="{ 'is-active': statusFilter === 'tournament' }"
                @click="statusFilter = 'tournament'"
              >
                <span>{{ t('playersFilterTournament') }}</span>
                <span class="status-segmented__count">{{ tournamentOnlyCount }}</span>
              </button>
            </div>

            <div class="row items-center wrap q-gutter-xs">
              <QSelect
                v-if="activeTournaments.length > 0"
                v-model="tournamentFilter"
                :options="tournamentFilterOptions"
                dense
                outlined
                emit-value
                map-options
                options-dense
                color="primary"
                popup-content-class="glass-panel glass-dropdown"
                class="desk-field desk-field--compact compact-filter-select compact-filter-select--tournament"
              >
                <template #prepend>
                  <QIcon name="emoji_events" size="15px" color="info" />
                </template>
              </QSelect>
              <QSelect
                v-model="sourceFilter"
                :options="sourceOptions"
                dense
                outlined
                emit-value
                map-options
                options-dense
                color="primary"
                popup-content-class="glass-panel glass-dropdown"
                class="desk-field desk-field--compact compact-filter-select"
              />
              <QSelect
                v-if="teamOptions.length > 2"
                v-model="teamFilter"
                :options="teamOptions"
                dense
                outlined
                emit-value
                map-options
                options-dense
                color="primary"
                popup-content-class="glass-panel glass-dropdown"
                class="desk-field desk-field--compact compact-filter-select"
              />
              <QBtn
                v-if="hasActiveFilters"
                flat
                dense
                no-caps
                size="sm"
                color="grey-4"
                icon="filter_alt_off"
                :label="t('playersClearFilters')"
                @click="clearFilters"
              />
            </div>
          </div>
        </div>
      </template>

      <template #no-data>
        <div class="full-width column items-center justify-center q-py-xl text-center">
          <template v-if="rows.length === 0">
            <QIcon name="groups" size="48px" color="grey-6" class="q-mb-sm" />
            <div class="text-subtitle1 text-weight-medium text-white q-mb-xs">
              {{ t('playersEmptyTitle') }}
            </div>
            <div class="text-caption text-grey-5 q-mb-md" style="max-width: 360px">
              {{ t('playersEmptySubtitle') }}
            </div>
            <div class="row items-center justify-center q-gutter-sm">
              <QBtn
                unelevated
                no-caps
                color="primary"
                icon="add"
                :label="t('playersNewPlayer')"
                @click="emit('new-player')"
              />
              <QBtn
                outline
                no-caps
                color="secondary"
                icon="emoji_events"
                :label="t('playersImportPlayers')"
                @click="emit('import-tournament')"
              />
            </div>
          </template>

          <template v-else>
            <QIcon name="search_off" size="40px" color="grey-6" class="q-mb-sm" />
            <div class="text-body2 text-grey-4 q-mb-sm">
              {{ t('playersNoFilterResults') }}
            </div>
            <QBtn
              flat
              dense
              no-caps
              color="primary"
              icon="filter_alt_off"
              :label="t('playersClearFilters')"
              @click="clearFilters"
            />
          </template>
        </div>
      </template>

      <template #body-cell-gamertag="{ row }">
        <QTd>
          <div class="row items-center q-gutter-x-sm">
            <QAvatar size="32px" class="bg-grey-8 text-white player-table-avatar">
              <img
                v-if="row.avatarUrl && !avatarErrors[row.avatarUrl]"
                :src="row.avatarUrl"
                alt=""
                loading="lazy"
                decoding="async"
                style="object-fit: cover"
                @error="avatarErrors[row.avatarUrl] = true"
              />
              <span v-else class="text-weight-bold text-caption">
                {{ (row.gamertag[0] || 'P').toUpperCase() }}
              </span>
            </QAvatar>

            <div class="column">
              <div class="row items-center wrap q-gutter-x-xs q-gutter-y-xs">
                <span class="text-weight-medium text-subtitle2">{{ row.gamertag }}</span>

                <QChip
                  v-if="playerSources(row.id).includes('startgg')"
                  dense
                  class="q-my-none q-mr-none q-ml-xs players-source-chip"
                >
                  <img
                    :src="startggSvgUrl"
                    alt="start.gg"
                    style="width: 12px; height: 12px; border-radius: 2px; flex-shrink: 0"
                  />
                  <QTooltip>start.gg</QTooltip>
                </QChip>

                <QChip
                  v-if="playerSources(row.id).includes('challonge')"
                  dense
                  class="q-my-none q-mr-none q-ml-xs players-source-chip"
                >
                  <img
                    :src="challongeIcoUrl"
                    alt="Challonge"
                    style="
                      width: 12px;
                      height: 12px;
                      border-radius: 2px;
                      flex-shrink: 0;
                      transform: scale(1.15);
                    "
                  />
                  <QTooltip>Challonge</QTooltip>
                </QChip>

                <QChip
                  v-if="playerTournaments(row.id).length > 0"
                  dense
                  class="q-my-none q-mr-none q-ml-xs tournament-participation-chip"
                  :class="
                    isTournamentOnly(row.id)
                      ? 'tournament-participation-chip--only'
                      : 'tournament-participation-chip--saved'
                  "
                >
                  <QIcon name="emoji_events" size="12px" class="q-mr-xs text-info" />
                  <span class="tournament-participation-chip__name">
                    {{ playerTournaments(row.id)[0]!.tournamentName }}
                  </span>
                  <span
                    v-if="playerTournaments(row.id).length > 1"
                    class="q-ml-xs text-weight-bold"
                  >
                    +{{ playerTournaments(row.id).length - 1 }}
                  </span>
                  <QTooltip>
                    <div class="text-weight-bold q-mb-xs">
                      {{
                        isTournamentOnly(row.id)
                          ? t('playersStatusTournament')
                          : t('playersStatusSaved')
                      }}
                    </div>
                    <div
                      v-for="entry in playerTournaments(row.id)"
                      :key="`${entry.source}:${entry.tournamentSlug}`"
                      class="text-caption"
                    >
                      {{ entry.tournamentName }} ({{ providerDisplayName(entry.source) }}) ·
                      {{
                        isTournamentOnly(row.id)
                          ? t('playersExpires', { date: formatExpiresAt(entry.expiresAt) })
                          : t('playersParticipationUntil', {
                              date: formatExpiresAt(entry.expiresAt),
                            })
                      }}
                    </div>
                  </QTooltip>
                </QChip>
              </div>

              <div v-if="row.name" class="text-caption" style="color: var(--text-muted)">
                {{ row.name }}
              </div>
            </div>
          </div>
        </QTd>
      </template>

      <template #body-cell-team="{ row }">
        <QTd align="left">
          <span v-if="row.team" class="team-pill">
            {{ row.team }}
          </span>
          <span v-else style="color: var(--text-muted)">—</span>
        </QTd>
      </template>

      <template #body-cell-country="{ row }">
        <QTd align="left">
          <div v-if="row.country" class="row items-center q-gutter-x-xs">
            <img
              v-if="getFlagSvgUrl(row.country)"
              :src="getFlagSvgUrl(row.country)!"
              :alt="row.country"
              loading="lazy"
              decoding="async"
              style="width: 18px; height: 13px; border-radius: 2px; object-fit: cover"
            />
            <span>{{ getCountryLabel(row.country, locale) }}</span>
          </div>
          <span v-else style="color: var(--text-muted)">—</span>
        </QTd>
      </template>

      <template #body-cell-socials="{ row }">
        <QTd align="left">
          <div class="row items-center q-gutter-x-sm">
            <a
              v-if="row.twitter"
              :href="`https://x.com/${encodeURIComponent(row.twitter.replace(/^@+/, ''))}`"
              target="_blank"
              rel="noopener noreferrer"
              class="row items-center text-caption social-link"
            >
              <svg
                viewBox="0 0 24 24"
                style="width: 14px; height: 14px; fill: currentColor; margin-right: 4px"
              >
                <path
                  d="M18.244 2.25h3.308l-7.227 8.26 8.502 11.24H16.17l-5.214-6.817L4.99 21.75H1.68l7.73-8.835L1.254 2.25H8.08l4.713 6.231zm-1.161 17.52h1.833L7.084 4.126H5.117z"
                />
              </svg>
              @{{ row.twitter.replace(/^@+/, '') }}
            </a>
            <span v-if="row.twitter && row.twitch" style="color: var(--text-muted)">•</span>
            <a
              v-if="row.twitch"
              :href="`https://twitch.tv/${encodeURIComponent(row.twitch)}`"
              target="_blank"
              rel="noopener noreferrer"
              class="row items-center text-caption social-link social-link--twitch"
            >
              <img
                :src="twitchSvgUrl"
                style="width: 14px; height: 14px; margin-right: 4px"
                alt="Twitch"
              />
              {{ row.twitch }}
            </a>
            <span v-if="!row.twitter && !row.twitch" style="color: var(--text-muted)">—</span>
          </div>
        </QTd>
      </template>

      <template #body-cell-actions="{ row }">
        <QTd align="right">
          <QBtn
            v-if="isTournamentOnly(row.id)"
            size="sm"
            flat
            color="info"
            icon="bookmark_add"
            class="subtle-action-btn q-mr-xs"
            @click="emit('save-to-roster', row.id)"
          >
            <QTooltip>{{ t('playersSavePlayerTooltip') }}</QTooltip>
          </QBtn>

          <QBtn
            size="sm"
            flat
            icon="edit"
            class="subtle-action-btn"
            @click="emit('edit-player', row)"
          >
            <QTooltip>{{ t('playersEditTooltip') }}</QTooltip>
          </QBtn>
          <QBtn
            size="sm"
            flat
            color="negative"
            icon="delete"
            class="subtle-action-btn transition-all"
            @click="emit('delete-player', row)"
          >
            <QTooltip>{{ t('playersDeleteTooltip') }}</QTooltip>
          </QBtn>
        </QTd>
      </template>
    </QTable>
  </div>
</template>

<style scoped>
.bulk-selection-bar {
  border-left: 4px solid var(--q-primary);
  background: rgba(var(--q-primary-rgb, 230, 107, 60), 0.08);
}

.duplicate-detected-bar {
  border-left: 4px solid var(--q-warning);
  background: rgba(242, 192, 55, 0.08);
}

.filter-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px 12px;
  padding-top: 4px;
  border-top: 1px solid var(--border-subtle);
}

.status-segmented {
  display: inline-flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 3px;
  min-height: 34px;
  padding: 3px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.status-segmented__btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 26px;
  padding: 0 9px;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  font-size: 0.74rem;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background-color 0.14s ease,
    color 0.14s ease,
    border-color 0.14s ease;
}

.status-segmented__btn:hover:not(.is-active) {
  background: rgba(255, 255, 255, 0.05);
  color: var(--text-base);
}

.status-segmented__btn.is-active {
  background: var(--bg-primary-transparent);
  border-color: rgba(230, 107, 60, 0.45);
  color: var(--q-primary);
}

.status-segmented__btn--positive.is-active {
  background: rgba(76, 175, 80, 0.16);
  border-color: rgba(76, 175, 80, 0.45);
  color: #81c784;
}

.status-segmented__btn--info.is-active {
  background: rgba(33, 150, 243, 0.16);
  border-color: rgba(33, 150, 243, 0.45);
  color: #90caf9;
}

.status-segmented__count {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
  font-size: 0.66rem;
  opacity: 0.85;
}

.compact-filter-select {
  min-width: 145px;
}

.compact-filter-select--tournament {
  min-width: 185px;
  max-width: 260px;
}

.players-source-chip {
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid rgba(255, 255, 255, 0.1);
  padding: 0 4px;
  height: 20px;
}

.tournament-participation-chip {
  height: 20px;
  padding: 0 6px;
  font-size: 0.7rem;
  font-weight: 500;
}

.tournament-participation-chip--only {
  background: rgba(33, 150, 243, 0.16);
  border: 1px solid rgba(33, 150, 243, 0.42);
  color: #90caf9;
}

.tournament-participation-chip--saved {
  background: rgba(255, 255, 255, 0.05);
  border: 1px solid rgba(33, 150, 243, 0.3);
  color: var(--text-base);
}

.tournament-participation-chip__name {
  max-width: 150px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.team-pill {
  display: inline-block;
  padding: 2px 8px;
  border-radius: 5px;
  font-size: 0.76rem;
  font-weight: 600;
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid var(--border-subtle);
}

.social-link {
  text-decoration: none;
  color: var(--text-base);
}

.social-link:hover {
  text-decoration: underline;
}

.social-link--twitch {
  color: #a970ff;
}

.players-search {
  width: 250px;
}

.player-table-avatar {
  border: 1px solid var(--border-subtle);
}

.player-table-container :deep(tbody tr) {
  cursor: pointer;
}
</style>
