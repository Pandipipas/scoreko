<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import type { BulkParticipantInput, ImportedPlayer, PhaseSeedEntry } from '@/types';
import { useConfirmDialog } from '../../composables/useConfirmDialog';
import { useBracketStore } from '../../stores/bracket';
import { usePlayersStore } from '../../stores/players';
import { t } from '../../i18n';

defineOptions({ name: 'TournamentParticipantsTab' });

const emit = defineEmits<{
  'sync-profiles': [];
}>();

const { confirmAction } = useConfirmDialog();
const bracketStore = useBracketStore();
const playersStore = usePlayersStore();

const isStartgg = computed(() => bracketStore.provider === 'startgg');
const isChallonge = computed(() => bracketStore.provider === 'challonge');
const currentSlug = computed(
  () => bracketStore.challongeTournamentSlug || bracketStore.attached.tournamentSlug || '',
);
const challongeState = computed(() => bracketStore.challongeDetails?.state || 'pending');
const isChallongePending = computed(
  () =>
    challongeState.value === 'pending' ||
    challongeState.value === 'checking_in' ||
    challongeState.value === 'checked_in',
);
const hasCheckIn = computed(
  () =>
    Boolean(bracketStore.challongeDetails?.checkInDuration) ||
    challongeState.value === 'checking_in' ||
    challongeState.value === 'checked_in',
);

const searchQuery = ref('');

const newPlayerName = ref('');
const newPlayerSeed = ref<number | null>(null);
const isAddingSingle = ref(false);
const isBulkDialogOpen = ref(false);
const bulkInputText = ref('');
const isBulkAdding = ref(false);
const isRandomizing = ref(false);
const isClearing = ref(false);
const busyParticipantId = ref<string | null>(null);

const editingParticipantId = ref<string | null>(null);
const editName = ref('');
const editSeed = ref<number | null>(null);

const syncChallongePlayersToLocal = (list: ImportedPlayer[]) => {
  for (const p of list) {
    const existingId = playersStore.findExistingPlayer(p);
    if (existingId) {
      playersStore.mergeIncomingPlayer(existingId, p);
    } else {
      playersStore.upsertPlayer(p.id, {
        gamertag: p.gamertag,
        name: p.name || p.gamertag,
        team: p.team || '',
        country: p.country || '',
        twitter: p.twitter || '',
        twitch: p.twitch || '',
        avatarUrl: p.avatarUrl || '',
        startggId: p.startggId || '',
        challongeId: p.challongeId || p.id,
      });
    }
  }
};

const loadChallongeParticipants = async () => {
  if (!currentSlug.value) return;
  const list = await bracketStore.fetchChallongeParticipants(currentSlug.value);
  if (list) {
    syncChallongePlayersToLocal(list);
  }
};

const sortedChallongeParticipants = computed(() => {
  const q = (searchQuery.value ?? '').trim().toLowerCase();
  return [...bracketStore.challongeParticipants]
    .filter((p) => {
      if (!q) return true;
      return p.gamertag.toLowerCase().includes(q) || (p.team && p.team.toLowerCase().includes(q));
    })
    .sort((a, b) => {
      if (a.seed !== undefined && b.seed !== undefined) return a.seed - b.seed;
      if (a.seed !== undefined) return -1;
      if (b.seed !== undefined) return 1;
      return a.gamertag.localeCompare(b.gamertag);
    });
});

const checkedInCount = computed(
  () => bracketStore.challongeParticipants.filter((p) => p.checkedIn).length,
);

const startEditingParticipant = (p: ImportedPlayer) => {
  editingParticipantId.value = p.id;
  editName.value = p.team ? `${p.team} | ${p.gamertag}` : p.gamertag;
  editSeed.value = p.seed ?? null;
};

const cancelEditingParticipant = () => {
  editingParticipantId.value = null;
  editName.value = '';
  editSeed.value = null;
};

const saveEditedParticipant = async (p: ImportedPlayer) => {
  if (!currentSlug.value || !editName.value.trim()) return;
  busyParticipantId.value = p.id;
  try {
    const updated = await bracketStore.updateChallongeParticipant(currentSlug.value, p.id, {
      name: editName.value.trim(),
      seed:
        editSeed.value !== null && Number.isFinite(editSeed.value) && editSeed.value > 0
          ? editSeed.value
          : undefined,
    });
    if (updated) cancelEditingParticipant();
  } finally {
    busyParticipantId.value = null;
  }
};

const handleAddSingle = async () => {
  const name = newPlayerName.value.trim();
  if (!currentSlug.value || !name) return;
  isAddingSingle.value = true;
  try {
    const updated = await bracketStore.createChallongeParticipant(currentSlug.value, {
      name,
      seed:
        newPlayerSeed.value !== null &&
        Number.isFinite(newPlayerSeed.value) &&
        newPlayerSeed.value > 0
          ? newPlayerSeed.value
          : undefined,
    });
    if (updated) {
      syncChallongePlayersToLocal(updated);
      newPlayerName.value = '';
      newPlayerSeed.value = null;
    }
  } finally {
    isAddingSingle.value = false;
  }
};

const handleBulkAdd = async () => {
  if (!currentSlug.value || !bulkInputText.value.trim()) return;
  const lines = bulkInputText.value
    .split('\n')
    .map((l) => l.trim())
    .filter(Boolean);
  if (!lines.length) return;

  const parsed: BulkParticipantInput[] = [];
  for (const line of lines) {
    const pipeIndex = line.indexOf('|');
    if (pipeIndex !== -1) {
      const leftPart = line.substring(0, pipeIndex).trim();
      const rightPart = line.substring(pipeIndex + 1).trim();
      const parsedSeed = Number(leftPart);
      if (Number.isFinite(parsedSeed) && parsedSeed > 0 && rightPart) {
        parsed.push({ name: rightPart, seed: parsedSeed });
      } else {
        parsed.push({ name: line });
      }
    } else {
      parsed.push({ name: line });
    }
  }
  if (!parsed.length) return;

  isBulkAdding.value = true;
  try {
    const updated = await bracketStore.bulkCreateChallongeParticipants(currentSlug.value, parsed);
    if (updated) {
      syncChallongePlayersToLocal(updated);
      bulkInputText.value = '';
      isBulkDialogOpen.value = false;
    }
  } finally {
    isBulkAdding.value = false;
  }
};

const handleToggleCheckIn = async (p: ImportedPlayer) => {
  if (!currentSlug.value) return;
  busyParticipantId.value = p.id;
  try {
    await bracketStore.checkInChallongeParticipant(currentSlug.value, p.id, Boolean(p.checkedIn));
  } finally {
    busyParticipantId.value = null;
  }
};

const confirmRandomizeSeeds = async () => {
  if (!currentSlug.value) return;
  const confirmed = await confirmAction({
    title: t('challongeRandomizeTitle'),
    message: t('challongeRandomizeMsg'),
    cancelLabel: t('cancel'),
    confirmLabel: t('dialogConfirm'),
  });
  if (!confirmed) return;

  isRandomizing.value = true;
  try {
    await bracketStore.randomizeChallongeSeeds(currentSlug.value);
  } finally {
    isRandomizing.value = false;
  }
};

const confirmClearParticipants = async () => {
  if (!currentSlug.value) return;
  const confirmed = await confirmAction({
    title: t('challongeClearParticipantsTitle'),
    message: t('challongeClearParticipantsMsg', {
      count: bracketStore.challongeParticipants.length,
    }),
    cancelLabel: t('cancel'),
    confirmLabel: t('challongeClearParticipantsBtn'),
    destructive: true,
  });
  if (!confirmed) return;

  isClearing.value = true;
  try {
    await bracketStore.clearChallongeParticipants(currentSlug.value);
  } finally {
    isClearing.value = false;
  }
};

const confirmDeleteParticipant = async (p: ImportedPlayer) => {
  if (!currentSlug.value) return;
  const confirmed = await confirmAction({
    title: t('challongeDeleteParticipantTitle'),
    message: t('challongeDeleteParticipantMsg', { name: p.gamertag }),
    cancelLabel: t('cancel'),
    confirmLabel: t('dialogConfirm'),
    destructive: true,
  });
  if (!confirmed) return;

  busyParticipantId.value = p.id;
  try {
    await bracketStore.deleteChallongeParticipant(currentSlug.value, p.id);
  } finally {
    busyParticipantId.value = null;
  }
};

const selectedPhaseId = ref<string>(
  bracketStore.startggPhaseId || bracketStore.attached.startggPhaseId || '',
);
const draftSeeds = ref<PhaseSeedEntry[]>([]);
const hasUnsavedSeedChanges = ref(false);
const isSavingSeeds = ref(false);

const loadStartggSeeds = async () => {
  const pid =
    selectedPhaseId.value || bracketStore.startggPhaseId || bracketStore.phases[0]?.id || '';
  if (!pid) return;
  selectedPhaseId.value = pid;
  const loaded = await bracketStore.fetchStartggPhaseSeeds(pid);
  draftSeeds.value = loaded.map((s) => ({ ...s }));
  hasUnsavedSeedChanges.value = false;
};

const filteredDraftSeeds = computed(() => {
  const q = (searchQuery.value ?? '').trim().toLowerCase();
  if (!q) return draftSeeds.value;
  return draftSeeds.value.filter(
    (s) =>
      s.gamertag.toLowerCase().includes(q) ||
      s.entrantName.toLowerCase().includes(q) ||
      (s.team && s.team.toLowerCase().includes(q)),
  );
});

const renumberDraftSeeds = () => {
  draftSeeds.value = draftSeeds.value.map((item, idx) => ({
    ...item,
    seedNum: idx + 1,
  }));
  hasUnsavedSeedChanges.value = true;
};

const moveSeed = (seedId: string, direction: -1 | 1) => {
  const idx = draftSeeds.value.findIndex((s) => s.seedId === seedId);
  const target = idx + direction;
  if (idx < 0 || target < 0 || target >= draftSeeds.value.length) return;
  const copy = [...draftSeeds.value];
  const [moved] = copy.splice(idx, 1);
  if (!moved) return;
  copy.splice(target, 0, moved);
  draftSeeds.value = copy;
  renumberDraftSeeds();
};

const shuffleDraftSeeds = () => {
  const copy = [...draftSeeds.value];
  for (let i = copy.length - 1; i > 0; i -= 1) {
    const j = Math.floor(Math.random() * (i + 1));
    [copy[i], copy[j]] = [copy[j]!, copy[i]!];
  }
  draftSeeds.value = copy;
  renumberDraftSeeds();
};

const resetDraftSeeds = () => {
  draftSeeds.value = bracketStore.phaseSeeds.map((s) => ({ ...s }));
  hasUnsavedSeedChanges.value = false;
};

const saveStartggSeeding = async () => {
  if (!selectedPhaseId.value || draftSeeds.value.length === 0) return;
  isSavingSeeds.value = true;
  try {
    const mapping = draftSeeds.value.map((s, idx) => ({
      seedId: s.seedId,
      seedNum: idx + 1,
    }));
    const ok = await bracketStore.updateStartggPhaseSeeding(selectedPhaseId.value, mapping);
    if (ok) {
      draftSeeds.value = bracketStore.phaseSeeds.map((s) => ({ ...s }));
      hasUnsavedSeedChanges.value = false;
    }
  } finally {
    isSavingSeeds.value = false;
  }
};

onMounted(() => {
  if (isChallonge.value) {
    void loadChallongeParticipants();
  } else if (isStartgg.value) {
    void loadStartggSeeds();
  }
});

watch(
  () => bracketStore.startggPhaseId,
  (pid) => {
    if (isStartgg.value && pid && pid !== selectedPhaseId.value) {
      selectedPhaseId.value = pid;
      void loadStartggSeeds();
    }
  },
);
</script>

<template>
  <div class="participants-tab">
    <template v-if="isChallonge">
      <div class="row items-center justify-between q-mb-md wrap q-gutter-sm">
        <div class="row items-center q-gutter-sm">
          <QIcon name="groups" color="primary" size="22px" />
          <div>
            <div class="text-subtitle1 text-weight-bold">
              {{
                t('challongeParticipantsCount', {
                  count: bracketStore.challongeParticipants.length,
                })
              }}
            </div>
            <div v-if="hasCheckIn" class="text-caption text-grey-5">
              {{
                t('challongeCheckInSummary', {
                  checked: checkedInCount,
                  total: bracketStore.challongeParticipants.length,
                })
              }}
            </div>
          </div>
        </div>

        <div class="row items-center q-gutter-xs wrap">
          <QBtn
            outline
            dense
            no-caps
            color="primary"
            icon="playlist_add"
            :label="t('challongeTabBulkAdd')"
            class="subtle-action-btn"
            @click="isBulkDialogOpen = true"
          />
          <QBtn
            outline
            dense
            no-caps
            color="primary"
            icon="shuffle"
            :label="t('challongeBtnRandomize')"
            class="subtle-action-btn"
            :loading="isRandomizing"
            :disable="bracketStore.challongeParticipants.length < 2 || !isChallongePending"
            @click="confirmRandomizeSeeds"
          />
          <QBtn
            outline
            dense
            no-caps
            color="grey-4"
            icon="person_add"
            :label="t('profilesSyncBtn')"
            class="subtle-action-btn"
            @click="emit('sync-profiles')"
          />
          <QBtn
            v-if="isChallongePending && bracketStore.challongeParticipants.length > 0"
            outline
            dense
            no-caps
            color="negative"
            icon="delete_sweep"
            :label="t('challongeClearParticipantsBtn')"
            class="subtle-action-btn"
            :loading="isClearing"
            @click="confirmClearParticipants"
          />
          <QBtn
            flat
            round
            dense
            icon="refresh"
            class="subtle-action-btn"
            :loading="bracketStore.loadingParticipants"
            @click="loadChallongeParticipants"
          />
        </div>
      </div>

      <div class="participants-add-bar q-pa-sm q-mb-md row items-center q-gutter-sm wrap">
        <QInput
          v-model="newPlayerName"
          dense
          outlined
          color="primary"
          :placeholder="t('challongeAddPlayerPlaceholder')"
          class="desk-field desk-field--compact col-grow"
          style="min-width: 200px"
          @keydown.enter="handleAddSingle"
        />
        <QInput
          v-model.number="newPlayerSeed"
          type="number"
          min="1"
          dense
          outlined
          color="primary"
          :placeholder="t('challongeSeedPlaceholder')"
          class="desk-field desk-field--compact"
          style="width: 110px"
          @keydown.enter="handleAddSingle"
        />
        <QBtn
          unelevated
          no-caps
          color="primary"
          icon="add"
          :label="t('challongeAddSingleBtn')"
          class="primary-action-btn participants-add-btn"
          :loading="isAddingSingle"
          :disable="!newPlayerName.trim()"
          @click="handleAddSingle"
        />
        <QInput
          v-if="bracketStore.challongeParticipants.length > 4"
          v-model="searchQuery"
          dense
          outlined
          clearable
          clear-value=""
          debounce="120"
          color="primary"
          :placeholder="t('participantsSearchPlaceholder')"
          class="desk-field desk-field--compact"
          style="width: 200px"
        >
          <template #prepend>
            <QIcon name="search" size="15px" />
          </template>
        </QInput>
      </div>

      <div
        v-if="bracketStore.loadingParticipants && bracketStore.challongeParticipants.length === 0"
        class="row justify-center q-pa-xl"
      >
        <QSpinner color="primary" size="3em" />
      </div>

      <div
        v-else-if="bracketStore.challongeParticipants.length === 0"
        class="column items-center justify-center q-py-xl empty-surface-panel text-center"
      >
        <QIcon name="person_off" size="48px" color="grey-7" class="q-mb-sm" />
        <div class="text-body2 text-grey-5">
          {{ t('challongeNoParticipants') }}
        </div>
      </div>

      <div v-else class="column q-gutter-y-xs">
        <div
          v-for="p in sortedChallongeParticipants"
          :key="p.id"
          class="participant-row row items-center justify-between no-wrap q-px-md q-py-sm"
        >
          <template v-if="editingParticipantId === p.id">
            <div class="row items-center q-gutter-sm col no-wrap">
              <QInput
                v-model.number="editSeed"
                type="number"
                min="1"
                dense
                outlined
                color="primary"
                class="desk-field desk-field--compact"
                style="width: 84px"
                @keydown.enter="saveEditedParticipant(p)"
              />
              <QInput
                v-model="editName"
                dense
                outlined
                color="primary"
                class="desk-field desk-field--compact col"
                @keydown.enter="saveEditedParticipant(p)"
              />
              <QBtn
                unelevated
                dense
                no-caps
                color="primary"
                icon="check"
                :label="t('settingsManualSave')"
                :loading="busyParticipantId === p.id"
                @click="saveEditedParticipant(p)"
              />
              <QBtn
                flat
                dense
                round
                icon="close"
                color="grey-5"
                @click="cancelEditingParticipant"
              />
            </div>
          </template>

          <template v-else>
            <div class="row items-center q-gutter-x-sm no-wrap col min-w-0">
              <span
                class="seed-badge font-mono text-weight-bold col-auto"
                :class="p.seed ? 'seed-active' : 'seed-none'"
              >
                #{{ p.seed || '-' }}
              </span>
              <span v-if="p.team" class="text-caption text-grey-5 col-auto">
                {{ p.team }}
              </span>
              <span class="text-body2 text-weight-medium ellipsis">
                {{ p.gamertag }}
              </span>
              <span v-if="p.finalRank" class="app-chip app-chip--primary app-chip--mono">
                #{{ p.finalRank }}
              </span>
              <span
                v-if="hasCheckIn"
                class="app-chip"
                :class="p.checkedIn ? 'app-chip--positive' : 'app-chip--neutral'"
              >
                {{ p.checkedIn ? t('challongeCheckedInBadge') : t('challongeNotCheckedInBadge') }}
              </span>
            </div>

            <div class="row items-center q-gutter-x-xs no-wrap col-auto">
              <QBtn
                v-if="hasCheckIn"
                flat
                dense
                no-caps
                size="sm"
                :icon="p.checkedIn ? 'unpublished' : 'how_to_reg'"
                :color="p.checkedIn ? 'warning' : 'positive'"
                :label="p.checkedIn ? t('challongeUndoCheckInBtn') : t('challongeCheckInBtn')"
                :loading="busyParticipantId === p.id"
                @click="handleToggleCheckIn(p)"
              />
              <QBtn
                flat
                round
                dense
                size="sm"
                icon="edit"
                color="grey-5"
                @click="startEditingParticipant(p)"
              >
                <QTooltip class="glass-tooltip">
                  {{ t('challongeEditParticipantTooltip') }}
                </QTooltip>
              </QBtn>
              <QBtn
                flat
                round
                dense
                size="sm"
                icon="delete_outline"
                color="grey-5"
                class="delete-btn"
                :loading="busyParticipantId === p.id"
                @click="confirmDeleteParticipant(p)"
              >
                <QTooltip class="glass-tooltip">
                  {{ t('challongeDeleteParticipantTitle') }}
                </QTooltip>
              </QBtn>
            </div>
          </template>
        </div>
      </div>

      <QDialog v-model="isBulkDialogOpen" backdrop-filter="blur(4px) brightness(60%)">
        <QCard flat bordered class="glass-panel card-accent-top bulk-dialog">
          <div class="bulk-dialog__header">
            <div class="text-subtitle1 text-weight-bold">
              {{ t('challongeTabBulkAdd') }}
            </div>
            <QBtn v-close-popup flat round dense size="sm" icon="close" color="grey-5" />
          </div>
          <div class="bulk-dialog__body column q-gutter-sm">
            <div class="text-caption text-grey-5">
              {{ t('challongeBulkInstructions') }}
            </div>
            <QInput
              v-model="bulkInputText"
              type="textarea"
              outlined
              dense
              rows="8"
              :placeholder="`1 | Daigo\n2 | Tokido\n3 | Justin Wong\n4 | SonicFox`"
              class="desk-field font-mono"
            />
            <div class="text-caption text-grey-6 font-mono">
              {{ t('challongeBulkFormatHint') }}
            </div>
          </div>
          <div class="bulk-dialog__footer">
            <QBtn v-close-popup flat no-caps color="grey-5" :label="t('cancel')" />
            <QBtn
              unelevated
              no-caps
              color="primary"
              icon="playlist_add"
              :label="t('challongeBtnAddBulk')"
              class="primary-action-btn"
              :loading="isBulkAdding"
              :disable="!bulkInputText.trim()"
              @click="handleBulkAdd"
            />
          </div>
        </QCard>
      </QDialog>
    </template>

    <template v-else-if="isStartgg">
      <div class="row items-center justify-between q-mb-md wrap q-gutter-sm">
        <div class="row items-center q-gutter-sm">
          <QIcon name="format_list_numbered" color="primary" size="22px" />
          <div>
            <div class="text-subtitle1 text-weight-bold">
              {{ t('seedingStartggTitle') }}
            </div>
            <div class="text-caption text-grey-5">
              {{ t('seedingStartggSubtitle') }}
            </div>
          </div>
        </div>

        <div class="row items-center q-gutter-xs wrap">
          <QSelect
            v-if="bracketStore.phases.length > 0"
            v-model="selectedPhaseId"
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
            class="desk-field desk-field--compact"
            style="min-width: 190px"
            @update:model-value="loadStartggSeeds"
          />
          <QInput
            v-if="draftSeeds.length > 4"
            v-model="searchQuery"
            dense
            outlined
            clearable
            clear-value=""
            debounce="120"
            color="primary"
            :placeholder="t('participantsSearchPlaceholder')"
            class="desk-field desk-field--compact"
            style="width: 190px"
          >
            <template #prepend>
              <QIcon name="search" size="15px" />
            </template>
          </QInput>
          <QBtn
            outline
            dense
            no-caps
            color="primary"
            icon="shuffle"
            :label="t('challongeBtnRandomize')"
            class="subtle-action-btn"
            :disable="draftSeeds.length < 2"
            @click="shuffleDraftSeeds"
          />
          <QBtn
            outline
            dense
            no-caps
            color="grey-4"
            icon="person_add"
            :label="t('profilesSyncBtn')"
            class="subtle-action-btn"
            @click="emit('sync-profiles')"
          />
          <QBtn
            flat
            round
            dense
            icon="refresh"
            class="subtle-action-btn"
            :loading="bracketStore.loadingPhaseSeeds"
            @click="loadStartggSeeds"
          />
        </div>
      </div>

      <QBanner v-if="hasUnsavedSeedChanges" class="unsaved-seeding-banner q-mb-md" rounded dense>
        <div class="row items-center justify-between wrap q-gutter-sm">
          <div class="row items-center q-gutter-x-sm">
            <QIcon name="pending_actions" color="primary" size="18px" />
            <span class="text-body2">{{ t('seedingUnsavedHint') }}</span>
          </div>
          <div class="row items-center q-gutter-xs">
            <QBtn
              flat
              dense
              no-caps
              color="grey-4"
              :label="t('seedingDiscardBtn')"
              @click="resetDraftSeeds"
            />
            <QBtn
              unelevated
              dense
              no-caps
              color="primary"
              icon="cloud_upload"
              :label="t('seedingSaveBtn')"
              class="primary-action-btn"
              :loading="isSavingSeeds"
              @click="saveStartggSeeding"
            />
          </div>
        </div>
      </QBanner>

      <div
        v-if="bracketStore.loadingPhaseSeeds && draftSeeds.length === 0"
        class="row justify-center q-pa-xl"
      >
        <QSpinner color="primary" size="3em" />
      </div>

      <div
        v-else-if="draftSeeds.length === 0"
        class="column items-center justify-center q-py-xl empty-surface-panel text-center"
      >
        <QIcon name="groups" size="48px" color="grey-7" class="q-mb-sm" />
        <div class="text-body2 text-grey-5">
          {{ t('seedingEmpty') }}
        </div>
      </div>

      <div v-else class="column q-gutter-y-xs">
        <div
          v-for="(seed, idx) in filteredDraftSeeds"
          :key="seed.seedId"
          class="participant-row row items-center justify-between no-wrap q-px-md q-py-xs"
        >
          <div class="row items-center q-gutter-x-sm no-wrap col min-w-0">
            <span class="seed-badge seed-active font-mono text-weight-bold col-auto">
              #{{ seed.seedNum }}
            </span>
            <span v-if="seed.team" class="text-caption text-grey-5 col-auto">
              {{ seed.team }}
            </span>
            <span class="text-body2 text-weight-medium ellipsis">
              {{ seed.gamertag }}
            </span>
          </div>

          <div
            v-if="!(searchQuery ?? '').trim()"
            class="row items-center q-gutter-x-xs no-wrap col-auto"
          >
            <QBtn
              flat
              round
              dense
              size="sm"
              icon="arrow_upward"
              color="grey-4"
              :disable="idx === 0"
              @click="moveSeed(seed.seedId, -1)"
            />
            <QBtn
              flat
              round
              dense
              size="sm"
              icon="arrow_downward"
              color="grey-4"
              :disable="idx === draftSeeds.length - 1"
              @click="moveSeed(seed.seedId, 1)"
            />
          </div>
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped lang="scss">
.empty-surface-panel {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}
.participants-tab {
  width: 100%;
}

.participants-add-bar {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}

.participants-add-btn {
  height: 34px;
}

.participant-row {
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  min-height: 40px;
  content-visibility: auto;
  contain-intrinsic-size: auto 44px;
  transition:
    border-color 0.15s ease,
    background-color 0.15s ease;

  &:hover {
    border-color: var(--border-medium);
    background: rgba(255, 255, 255, 0.045);

    .delete-btn {
      color: #ff5252 !important;
    }
  }
}

.bulk-dialog {
  width: min(520px, 94vw);
  border-radius: 12px !important;
}

.bulk-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.bulk-dialog__body {
  padding: 16px 18px;
}

.bulk-dialog__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 12px 18px 16px;
  border-top: 1px solid var(--border-subtle);
}

.seed-badge {
  min-width: 36px;
  text-align: center;
  font-size: 0.76rem;
  padding: 2px 6px;
  border-radius: 4px;

  &.seed-active {
    background: var(--bg-primary-transparent);
    color: var(--q-primary);
    border: 1px solid rgba(230, 107, 60, 0.35);
  }

  &.seed-none {
    background: var(--bg-subtle);
    color: var(--text-muted);
    border: 1px solid var(--border-subtle);
  }
}

.unsaved-seeding-banner {
  background: rgba(230, 107, 60, 0.14);
  border: 1px solid rgba(230, 107, 60, 0.4);
  color: var(--text-base);
}

.min-w-0 {
  min-width: 0;
}
</style>
