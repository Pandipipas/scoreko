<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { appBridge } from '@/bridge/client';
import { getCountryLabel, resolveCountryCode } from '@/shared/countries';
import {
  generatePlayerId,
  normalizePlayerRecord,
  normalizeSocialHandle,
  parseChallongeInput,
  parseStartggInput,
} from '@/shared/players';
import type { Schemas } from '@/types';
import challongeIcoUrl from '../../assets/challonge.ico';
import startggSvgUrl from '../../assets/startgg.svg';
import twitchSvgUrl from '../../assets/twitch.svg';
import { useConfirmDialog } from '../../composables/useConfirmDialog';
import { useCountryOptions } from '../../composables/useCountryFilter';
import { useNotify } from '../../composables/useNotify';
import { locale, t } from '../../i18n';
import type { TournamentParticipation } from '../../stores/tournament-players';
import { getFlagSvgUrl } from '../../util/flags';
import { getErrorMessage } from '../../util/api-errors';
import KeycapHint from '../common/KeycapHint.vue';
import PlayerHistoryPanel from './PlayerHistoryPanel.vue';

defineOptions({ name: 'PlayerEditDialog' });

interface ValidatableForm {
  validate: () => Promise<boolean>;
  resetValidation: () => void;
}

interface StartGGProfileResult {
  startggId: string;
  slug?: string;
  gamertag: string;
  name: string;
  team: string;
  country: string;
  twitter: string;
  twitch: string;
  avatarUrl: string;
  tournamentName?: string;
}

interface ChallongeProfileResult {
  challongeId: string;
  gamertag: string;
  team: string;
  country: string;
  twitter: string;
  avatarUrl: string;
  tournamentName?: string;
}

type Player = Schemas.Players[string];

export interface Props {
  modelValue: boolean;
  editingId?: string | null;
  initialPlayer?: Partial<Player> | null;
  isTournamentOnly?: boolean;
  tournaments?: TournamentParticipation[];
  formatExpiresAt?: (ts: number) => string;
  startggConnected?: boolean;
  challongeConnected?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  editingId: null,
  initialPlayer: null,
  isTournamentOnly: false,
  tournaments: () => [],
  formatExpiresAt: (ts: number) => new Date(ts * 1000).toLocaleDateString(),
  startggConnected: false,
  challongeConnected: false,
});

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  save: [payload: { id: string; player: Player; keepOpen?: boolean }];
  'save-to-roster': [id: string];
  'select-player': [id: string];
}>();

const primaryTournamentLabel = computed(() => {
  if (props.tournaments.length === 0) return '';
  const first = props.tournaments[0]!.tournamentName;
  return props.tournaments.length > 1 ? `${first} +${props.tournaments.length - 1}` : first;
});

const providerDisplayName = (source: 'startgg' | 'challonge'): string =>
  source === 'startgg' ? 'start.gg' : 'Challonge';

const { notifySuccess, notifyError, notifyWarning } = useNotify();
const { confirmAction } = useConfirmDialog();

const createEmptyPlayer = (): Player => ({
  gamertag: '',
  name: '',
  country: '',
  team: '',
  twitter: '',
  twitch: '',
  avatarUrl: '',
  startggId: '',
  challongeId: '',
});

const form = ref<Player>(createEmptyPlayer());
const initialSnapshot = ref('');
const editFormRef = ref<ValidatableForm | null>(null);
const avatarLoadError = ref(false);

const startggInput = ref('');
const challongeInput = ref('');
const lookingUpStartgg = ref(false);
const showStartggSearch = ref(false);
const startggSearchQuery = ref('');
const searchingStartgg = ref(false);
const startggSearchResults = ref<StartGGProfileResult[]>([]);
const startggSearchDone = ref(false);

const showChallongeSearch = ref(false);
const challongeSearchQuery = ref('');
const searchingChallonge = ref(false);
const challongeSearchResults = ref<ChallongeProfileResult[]>([]);
const challongeSearchDone = ref(false);

const pendingProfileOverwrite = ref<{
  source: 'startgg' | 'challonge';
  profile: Partial<Player>;
} | null>(null);

const avatarUrlModel = computed({
  get: () => form.value.avatarUrl,
  set: (val: string | number | null) => {
    form.value.avatarUrl = typeof val === 'string' ? val : '';
  },
});

const { filteredCountryOptions, filterCountries } = useCountryOptions();
const countryInput = ref('');
const selectedFlagUrl = computed(() => {
  const code = resolveCountryCode(form.value.country);
  return code ? getFlagSvgUrl(code) : null;
});

const twitterUrl = computed(() => {
  const handle = normalizeSocialHandle(form.value.twitter, 'twitter');
  return handle ? `https://x.com/${handle}` : null;
});

const twitchUrl = computed(() => {
  const handle = normalizeSocialHandle(form.value.twitch, 'twitch');
  return handle ? `https://twitch.tv/${handle}` : null;
});

const startggProfileUrl = computed(() => {
  const id = form.value.startggId.trim();
  if (!id) return null;
  if (id.startsWith('user/')) return `https://www.start.gg/${id}`;
  return null;
});

const serializeForm = (p: Player): string => JSON.stringify(normalizePlayerRecord(p));

const isDirty = computed(() => serializeForm(form.value) !== initialSnapshot.value);

watch(
  () => form.value.country,
  (value) => {
    countryInput.value = getCountryLabel(value, locale.value);
  },
  { immediate: true },
);

watch(
  () => form.value.avatarUrl,
  () => {
    avatarLoadError.value = false;
  },
);

const clearLinkInputs = () => {
  startggInput.value = '';
  challongeInput.value = '';
  lookingUpStartgg.value = false;
  showStartggSearch.value = false;
  startggSearchQuery.value = '';
  searchingStartgg.value = false;
  startggSearchResults.value = [];
  startggSearchDone.value = false;
  showChallongeSearch.value = false;
  challongeSearchQuery.value = '';
  searchingChallonge.value = false;
  challongeSearchResults.value = [];
  challongeSearchDone.value = false;
  pendingProfileOverwrite.value = null;
};

const resetForm = () => {
  avatarLoadError.value = false;
  clearLinkInputs();
  if (props.initialPlayer && props.editingId) {
    form.value = { ...createEmptyPlayer(), ...props.initialPlayer };
  } else {
    form.value = createEmptyPlayer();
  }
  initialSnapshot.value = serializeForm(form.value);
  editFormRef.value?.resetValidation();
};

watch(
  () => [props.modelValue, props.editingId] as const,
  ([open]) => {
    if (open) {
      resetForm();
    }
  },
  { immediate: true },
);

const handleKeydown = (e: KeyboardEvent) => {
  if (!props.modelValue) return;
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
    e.preventDefault();
    void submitPlayer(false);
  }
};

watch(
  () => props.modelValue,
  (open) => {
    if (typeof window === 'undefined') return;
    if (open) {
      window.addEventListener('keydown', handleKeydown);
    } else {
      window.removeEventListener('keydown', handleKeydown);
    }
  },
  { immediate: true },
);

onBeforeUnmount(() => {
  if (typeof window !== 'undefined') {
    window.removeEventListener('keydown', handleKeydown);
  }
});

const openExternalUrl = (url: string | null) => {
  if (!url) return;
  window.open(url, '_blank', 'noopener,noreferrer');
};

const applyFetchedProfile = (source: 'startgg' | 'challonge', incoming: Partial<Player>) => {
  const f = form.value;
  const normalizedIncoming = normalizePlayerRecord(incoming);
  let hasDifferingExisting = false;

  const checkAndFill = <K extends keyof Player>(key: K, incomingVal: string) => {
    if (!incomingVal) return;
    if (!f[key]) {
      f[key] = incomingVal;
    } else if (f[key] !== incomingVal) {
      hasDifferingExisting = true;
    }
  };

  if (source === 'startgg' && incoming.startggId) {
    f.startggId = incoming.startggId.trim();
  }
  if (source === 'challonge' && incoming.challongeId) {
    f.challongeId = incoming.challongeId.trim();
  }

  checkAndFill('gamertag', normalizedIncoming.gamertag);
  checkAndFill('name', normalizedIncoming.name);
  checkAndFill('team', normalizedIncoming.team);
  checkAndFill('country', normalizedIncoming.country);
  checkAndFill('twitter', normalizedIncoming.twitter);
  checkAndFill('twitch', normalizedIncoming.twitch);
  checkAndFill('avatarUrl', normalizedIncoming.avatarUrl);

  pendingProfileOverwrite.value = hasDifferingExisting
    ? { source, profile: normalizedIncoming }
    : null;
};

const overwriteWithPendingProfile = () => {
  if (!pendingProfileOverwrite.value) return;
  const incoming = pendingProfileOverwrite.value.profile;
  const f = form.value;
  if (incoming.gamertag) f.gamertag = incoming.gamertag;
  if (incoming.avatarUrl) f.avatarUrl = incoming.avatarUrl;
  if (incoming.team) f.team = incoming.team;
  if (incoming.country) f.country = incoming.country;
  if (incoming.twitter) f.twitter = incoming.twitter;
  if (incoming.twitch) f.twitch = incoming.twitch;
  if (incoming.name) f.name = incoming.name;
  pendingProfileOverwrite.value = null;
  notifySuccess(t('playersProfileSyncedToast'));
};

let lookupSeq = 0;
let startggSearchSeq = 0;
let challongeSearchSeq = 0;

watch(
  () => [props.modelValue, props.editingId] as const,
  () => {
    lookupSeq += 1;
    startggSearchSeq += 1;
    challongeSearchSeq += 1;
    lookingUpStartgg.value = false;
    searchingStartgg.value = false;
    searchingChallonge.value = false;
  },
);

const linkStartggProfile = async (rawQuery?: string) => {
  const query = (rawQuery ?? startggInput.value).trim();
  if (!query) return;

  if (!props.startggConnected) {
    const parsed = parseStartggInput(query);
    if (!parsed) return;
    form.value.startggId = parsed;
    startggInput.value = '';
    notifySuccess(t('playersManualLinkSaved', { platform: 'start.gg' }));
    return;
  }

  const seq = ++lookupSeq;
  lookingUpStartgg.value = true;
  try {
    const profile = await appBridge.sendMessage<StartGGProfileResult>('startgg:lookupProfile', {
      query,
    });
    if (seq !== lookupSeq || !props.modelValue) return;
    applyFetchedProfile('startgg', {
      startggId: profile.slug || profile.startggId,
      gamertag: profile.gamertag,
      name: profile.name,
      team: profile.team,
      country: profile.country,
      twitter: profile.twitter,
      twitch: profile.twitch,
      avatarUrl: profile.avatarUrl,
    });
    startggInput.value = '';
    notifySuccess(t('playersProfileLinkedToast', { platform: 'start.gg' }));
  } catch (err) {
    if (seq !== lookupSeq || !props.modelValue) return;
    const parsed = parseStartggInput(query);
    const msg = getErrorMessage(err, String(err));
    if (parsed && !rawQuery) {
      form.value.startggId = parsed;
      startggInput.value = '';
      notifyWarning(t('playersLookupFallbackToast', { platform: 'start.gg', error: msg }));
    } else {
      notifyError(msg);
    }
  } finally {
    if (seq === lookupSeq) {
      lookingUpStartgg.value = false;
    }
  }
};

const openStartggSearch = () => {
  showStartggSearch.value = !showStartggSearch.value;
  if (showStartggSearch.value) {
    startggSearchQuery.value = form.value.gamertag.trim();
    if (startggSearchQuery.value) {
      void runStartggSearch();
    }
  }
};

const runStartggSearch = async () => {
  const q = startggSearchQuery.value.trim();
  if (!q) return;
  const seq = ++startggSearchSeq;
  searchingStartgg.value = true;
  startggSearchDone.value = false;
  try {
    const results = await appBridge.sendMessage<StartGGProfileResult[]>(
      'startgg:searchParticipants',
      { query: q },
    );
    if (seq !== startggSearchSeq || !props.modelValue) return;
    startggSearchResults.value = results;
    startggSearchDone.value = true;
  } catch (err) {
    if (seq !== startggSearchSeq || !props.modelValue) return;
    notifyError(getErrorMessage(err, String(err)));
  } finally {
    if (seq === startggSearchSeq) {
      searchingStartgg.value = false;
    }
  }
};

const pickStartggCandidate = (candidate: StartGGProfileResult) => {
  applyFetchedProfile('startgg', {
    startggId: candidate.slug || candidate.startggId,
    gamertag: candidate.gamertag,
    name: candidate.name,
    team: candidate.team,
    country: candidate.country,
    twitter: candidate.twitter,
    twitch: candidate.twitch,
    avatarUrl: candidate.avatarUrl,
  });
  showStartggSearch.value = false;
  notifySuccess(t('playersProfileLinkedToast', { platform: 'start.gg' }));
};

const linkChallongeManual = () => {
  const parsed = parseChallongeInput(challongeInput.value);
  if (!parsed) return;
  form.value.challongeId = parsed;
  challongeInput.value = '';
  notifySuccess(t('playersManualLinkSaved', { platform: 'Challonge' }));
};

const openChallongeSearch = () => {
  showChallongeSearch.value = !showChallongeSearch.value;
  if (showChallongeSearch.value) {
    challongeSearchQuery.value = form.value.gamertag.trim();
    if (challongeSearchQuery.value) {
      void runChallongeSearch();
    }
  }
};

const runChallongeSearch = async () => {
  const q = challongeSearchQuery.value.trim();
  if (!q) return;
  const seq = ++challongeSearchSeq;
  searchingChallonge.value = true;
  challongeSearchDone.value = false;
  try {
    const results = await appBridge.sendMessage<ChallongeProfileResult[]>(
      'challonge:searchParticipants',
      { query: q },
    );
    if (seq !== challongeSearchSeq || !props.modelValue) return;
    challongeSearchResults.value = results;
    challongeSearchDone.value = true;
  } catch (err) {
    if (seq !== challongeSearchSeq || !props.modelValue) return;
    notifyError(getErrorMessage(err, String(err)));
  } finally {
    if (seq === challongeSearchSeq) {
      searchingChallonge.value = false;
    }
  }
};

const pickChallongeCandidate = (candidate: ChallongeProfileResult) => {
  applyFetchedProfile('challonge', {
    challongeId: candidate.challongeId,
    gamertag: candidate.gamertag,
    team: candidate.team,
    country: candidate.country,
    twitter: candidate.twitter,
    avatarUrl: candidate.avatarUrl,
  });
  showChallongeSearch.value = false;
  notifySuccess(t('playersProfileLinkedToast', { platform: 'Challonge' }));
};

const handleSelectRival = async (targetPlayerId: string) => {
  if (!targetPlayerId || targetPlayerId === props.editingId) return;
  if (isDirty.value) {
    const ok = await confirmAction({
      title: t('playerDialogUnsavedSwitchTitle'),
      message: t('playerDialogUnsavedSwitchMsg'),
    });
    if (!ok) return;
  }
  emit('select-player', targetPlayerId);
};

const submitPlayer = async (keepOpen = false) => {
  const valid = await editFormRef.value?.validate();
  if (valid === false || !form.value.gamertag.trim()) {
    return;
  }

  const id = props.editingId || generatePlayerId();
  const normalized = normalizePlayerRecord(form.value);
  emit('save', { id, player: normalized, keepOpen });

  if (keepOpen && !props.editingId) {
    form.value = createEmptyPlayer();
    initialSnapshot.value = serializeForm(form.value);
    avatarLoadError.value = false;
    clearLinkInputs();
    editFormRef.value?.resetValidation();
  } else {
    emit('update:modelValue', false);
  }
};

const isConfirmingClose = ref(false);

const requestClose = async () => {
  if (!isDirty.value) {
    emit('update:modelValue', false);
    return;
  }
  if (isConfirmingClose.value) return;
  isConfirmingClose.value = true;
  try {
    const ok = await confirmAction({
      title: t('playerDialogUnsavedCloseTitle'),
      message: t('playerDialogUnsavedCloseMsg'),
      confirmLabel: t('playerDialogDiscardBtn'),
      destructive: true,
    });
    if (ok) {
      emit('update:modelValue', false);
    }
  } finally {
    isConfirmingClose.value = false;
  }
};

const handleDialogModelUpdate = (value: boolean) => {
  if (value) {
    emit('update:modelValue', true);
    return;
  }
  void requestClose();
};
</script>

<template>
  <QDialog
    :model-value="modelValue"
    :persistent="isDirty"
    backdrop-filter="blur(5px) brightness(55%)"
    @update:model-value="handleDialogModelUpdate"
    @shake="requestClose"
  >
    <QCard
      class="players-dialog glass-panel card-accent-top"
      :class="{ 'players-dialog--wide': Boolean(editingId) }"
    >
      <QCardSection class="dialog-header row items-center justify-between no-wrap">
        <div class="dialog-header__identity row items-center no-wrap min-w-0 col">
          <div class="avatar-wrap">
            <QAvatar size="56px" class="bg-grey-9 text-white avatar-preview">
              <img
                v-if="form.avatarUrl.trim() && !avatarLoadError"
                :src="form.avatarUrl.trim()"
                alt=""
                style="object-fit: cover"
                @error="avatarLoadError = true"
              />
              <span v-else class="text-weight-bold text-h6">
                {{ (form.gamertag.trim()[0] || 'P').toUpperCase() }}
              </span>
            </QAvatar>
            <img
              v-if="selectedFlagUrl"
              :src="selectedFlagUrl"
              :alt="form.country"
              class="avatar-flag-badge"
            />
          </div>

          <div class="dialog-header__meta min-w-0 col">
            <div class="dialog-header__title-row row items-center no-wrap">
              <span v-if="editingId && form.team.trim()" class="team-pill">
                {{ form.team.trim() }}
              </span>
              <span class="dialog-title text-white ellipsis">
                {{
                  editingId ? form.gamertag.trim() || t('playersEditPlayer') : t('playersNewPlayer')
                }}
              </span>
            </div>

            <div class="dialog-header__sub-row row items-center wrap">
              <span v-if="editingId && form.name.trim()" class="text-caption text-grey-4 q-mr-xs">
                {{ form.name.trim() }}
              </span>

              <template v-if="editingId && isTournamentOnly">
                <QBadge color="info" text-color="white" class="row items-center q-gutter-x-xs">
                  <QIcon name="emoji_events" size="12px" />
                  <span>
                    {{
                      primaryTournamentLabel
                        ? `${t('playersStatusTournament')} · ${primaryTournamentLabel}`
                        : t('playersStatusTournament')
                    }}
                  </span>
                  <QTooltip v-if="tournaments.length > 0">
                    <div
                      v-for="entry in tournaments"
                      :key="`${entry.source}:${entry.tournamentSlug}`"
                      class="text-caption"
                    >
                      {{ entry.tournamentName }} ({{ providerDisplayName(entry.source) }}) ·
                      {{ t('playersExpires', { date: formatExpiresAt(entry.expiresAt) }) }}
                    </div>
                  </QTooltip>
                </QBadge>
                <QBtn
                  flat
                  dense
                  no-caps
                  size="xs"
                  color="info"
                  icon="bookmark_add"
                  :label="t('playersSavePlayerBtn')"
                  @click="emit('save-to-roster', editingId)"
                />
              </template>
              <div
                v-else-if="editingId && tournaments.length > 0"
                class="row items-center q-gutter-x-xs text-caption text-grey-4"
              >
                <QIcon name="emoji_events" size="13px" color="info" />
                <span>
                  {{ t('playersParticipatingIn', { tournament: primaryTournamentLabel }) }}
                </span>
                <QTooltip>
                  <div
                    v-for="entry in tournaments"
                    :key="`${entry.source}:${entry.tournamentSlug}`"
                    class="text-caption"
                  >
                    {{ entry.tournamentName }} ({{ providerDisplayName(entry.source) }}) ·
                    {{ t('playersParticipationUntil', { date: formatExpiresAt(entry.expiresAt) }) }}
                  </div>
                </QTooltip>
              </div>
            </div>
          </div>
        </div>

        <div class="dialog-header__actions row items-center no-wrap">
          <div
            v-if="editingId && (twitterUrl || twitchUrl || startggProfileUrl)"
            class="dialog-header__socials row items-center"
          >
            <QBtn
              v-if="twitterUrl"
              flat
              round
              dense
              size="sm"
              class="header-social-btn"
              @click="openExternalUrl(twitterUrl)"
            >
              <span class="x-glyph">𝕏</span>
              <QTooltip>@{{ form.twitter }}</QTooltip>
            </QBtn>
            <QBtn
              v-if="twitchUrl"
              flat
              round
              dense
              size="sm"
              class="header-social-btn"
              @click="openExternalUrl(twitchUrl)"
            >
              <img :src="twitchSvgUrl" alt="Twitch" class="social-icon" />
              <QTooltip>twitch.tv/{{ form.twitch }}</QTooltip>
            </QBtn>
            <QBtn
              v-if="startggProfileUrl"
              flat
              round
              dense
              size="sm"
              class="header-social-btn"
              @click="openExternalUrl(startggProfileUrl)"
            >
              <img :src="startggSvgUrl" alt="start.gg" class="social-icon" />
              <QTooltip>{{ form.startggId }}</QTooltip>
            </QBtn>
          </div>
          <QBtn flat round dense icon="close" color="grey-4" @click="requestClose" />
        </div>
      </QCardSection>

      <QSeparator />

      <QCardSection
        class="dialog-body-wrapper"
        :class="editingId ? 'dialog-split-body' : 'dialog-scroll-body'"
      >
        <div :class="{ 'dialog-split-col dialog-split-col--left': Boolean(editingId) }">
          <QForm ref="editFormRef" @submit.prevent="submitPlayer(false)">
            <div class="form-section">
              <div class="form-section__title row items-center q-gutter-x-xs q-mb-md">
                <QIcon name="badge" size="14px" />
                <span>{{ t('playerDialogSectionIdentity') }}</span>
              </div>
              <div class="row q-col-gutter-md">
                <div class="col-12 col-sm-6">
                  <QInput
                    v-model="form.gamertag"
                    :label="t('playersLabelGamertag')"
                    outlined
                    dense
                    color="primary"
                    hide-bottom-space
                    class="desk-field"
                    :autofocus="!editingId"
                    :rules="[
                      (val) => !!(val && String(val).trim()) || t('playersGamertagRequired'),
                    ]"
                    lazy-rules
                  />
                </div>
                <div class="col-12 col-sm-6">
                  <QInput
                    v-model="form.team"
                    :label="t('playersLabelTeam')"
                    outlined
                    dense
                    color="primary"
                    class="desk-field"
                  />
                </div>
                <div class="col-12 col-sm-6">
                  <QInput
                    v-model="form.name"
                    :label="t('playersLabelName')"
                    outlined
                    dense
                    color="primary"
                    class="desk-field"
                  />
                </div>
                <div class="col-12 col-sm-6">
                  <QSelect
                    v-model="form.country"
                    v-model:input-value="countryInput"
                    :options="filteredCountryOptions"
                    option-value="value"
                    option-label="label"
                    emit-value
                    map-options
                    use-input
                    input-debounce="0"
                    hide-selected
                    fill-input
                    clearable
                    :label="t('playersLabelCountry')"
                    outlined
                    dense
                    options-dense
                    color="primary"
                    popup-content-class="glass-panel glass-dropdown"
                    class="desk-field"
                    @filter="filterCountries"
                  >
                    <template #prepend>
                      <img
                        v-if="selectedFlagUrl"
                        :src="selectedFlagUrl"
                        :alt="form.country"
                        loading="lazy"
                        decoding="async"
                        style="width: 18px; height: 13px; border-radius: 2px; object-fit: cover"
                      />
                      <QIcon v-else name="flag" size="16px" />
                    </template>
                    <template #option="scope">
                      <QItem v-bind="scope.itemProps">
                        <QItemSection avatar style="min-width: 24px; padding-right: 8px">
                          <img
                            v-if="getFlagSvgUrl(scope.opt.value)"
                            :src="getFlagSvgUrl(scope.opt.value)!"
                            :alt="scope.opt.value"
                            loading="lazy"
                            decoding="async"
                            style="width: 18px; height: 13px; border-radius: 2px; object-fit: cover"
                          />
                        </QItemSection>
                        <QItemSection>
                          <QItemLabel>{{ scope.opt.label }}</QItemLabel>
                        </QItemSection>
                      </QItem>
                    </template>
                  </QSelect>
                </div>
              </div>
            </div>

            <div class="form-section q-mt-lg">
              <div class="form-section__title row items-center q-gutter-x-xs q-mb-md">
                <QIcon name="public" size="14px" />
                <span>{{ t('playerDialogSectionSocials') }}</span>
              </div>
              <div class="row q-col-gutter-md">
                <div class="col-12 col-sm-6">
                  <QInput
                    v-model="form.twitter"
                    :label="t('playersLabelTwitter')"
                    prefix="@"
                    :placeholder="t('playersPlaceholderTwitter')"
                    outlined
                    dense
                    color="primary"
                    class="desk-field"
                  />
                </div>
                <div class="col-12 col-sm-6">
                  <QInput
                    v-model="form.twitch"
                    :label="t('playersLabelTwitch')"
                    :placeholder="t('playersPlaceholderTwitch')"
                    outlined
                    dense
                    color="primary"
                    class="desk-field"
                  />
                </div>
                <div class="col-12">
                  <QInput
                    v-model="avatarUrlModel"
                    :label="t('playersLabelAvatarUrl')"
                    placeholder="https://..."
                    outlined
                    dense
                    color="primary"
                    clearable
                    clear-value=""
                    class="desk-field"
                  />
                </div>
              </div>
            </div>

            <div class="form-section q-mt-lg">
              <div class="form-section__title row items-center q-gutter-x-xs q-mb-md">
                <QIcon name="link" size="14px" />
                <span>{{ t('playersPlatformLinks') }}</span>
              </div>

              <div
                v-if="pendingProfileOverwrite"
                class="overwrite-banner q-mb-sm row items-center justify-between q-gutter-xs"
              >
                <span class="text-caption text-grey-2">
                  {{ t('playersOverwritePrompt') }}
                </span>
                <div class="row items-center q-gutter-xs">
                  <QBtn
                    flat
                    dense
                    no-caps
                    size="xs"
                    color="primary"
                    :label="t('playersOverwriteApplyBtn')"
                    @click="overwriteWithPendingProfile"
                  />
                  <QBtn
                    flat
                    round
                    dense
                    size="xs"
                    icon="close"
                    color="grey-5"
                    @click="pendingProfileOverwrite = null"
                  />
                </div>
              </div>

              <div class="column q-gutter-sm">
                <div class="platform-link-card">
                  <div class="row items-center justify-between wrap q-gutter-xs">
                    <div class="row items-center q-gutter-xs">
                      <img :src="startggSvgUrl" alt="start.gg" style="width: 15px; height: 15px" />
                      <span class="text-caption text-weight-bold text-white">start.gg</span>
                      <QChip
                        v-if="form.startggId"
                        dense
                        removable
                        color="dark"
                        text-color="white"
                        class="q-my-none q-ml-xs"
                        @remove="form.startggId = ''"
                      >
                        <span class="id-mono">{{ form.startggId }}</span>
                      </QChip>
                      <span v-else class="text-caption text-grey-6 q-ml-xs">
                        {{ t('playersPlatformUnlinked') }}
                      </span>
                    </div>

                    <div class="row items-center q-gutter-xs">
                      <QBtn
                        v-if="startggProfileUrl"
                        flat
                        round
                        dense
                        size="xs"
                        icon="open_in_new"
                        color="grey-5"
                        @click="openExternalUrl(startggProfileUrl)"
                      >
                        <QTooltip>{{ t('playerDialogOpenProfile') }}</QTooltip>
                      </QBtn>
                      <QBtn
                        v-if="form.startggId && startggConnected"
                        flat
                        dense
                        no-caps
                        size="xs"
                        color="primary"
                        icon="sync"
                        :loading="lookingUpStartgg"
                        :label="t('playersSyncProfileBtn')"
                        @click="linkStartggProfile(form.startggId)"
                      />
                      <QBtn
                        v-if="!form.startggId && startggConnected"
                        flat
                        dense
                        no-caps
                        size="xs"
                        color="secondary"
                        icon="search"
                        :label="t('playersSearchInTournamentsBtn')"
                        @click="openStartggSearch"
                      />
                    </div>
                  </div>

                  <div v-if="!form.startggId" class="row items-center q-gutter-xs q-mt-sm">
                    <QInput
                      v-model="startggInput"
                      dense
                      outlined
                      color="primary"
                      class="col desk-field desk-field--compact"
                      :placeholder="t('playersStartggLinkPlaceholder')"
                      @keyup.enter.prevent="linkStartggProfile()"
                    />
                    <QBtn
                      unelevated
                      dense
                      no-caps
                      color="primary"
                      :loading="lookingUpStartgg"
                      :disable="!startggInput.trim()"
                      :label="
                        startggConnected ? t('playersLookupAndLinkBtn') : t('playersLinkManualBtn')
                      "
                      class="q-px-sm"
                      @click="linkStartggProfile()"
                    />
                  </div>

                  <div
                    v-if="!form.startggId && showStartggSearch && startggConnected"
                    class="tournament-search-box q-mt-sm"
                  >
                    <div class="row items-center q-gutter-xs q-mb-xs">
                      <QInput
                        v-model="startggSearchQuery"
                        dense
                        outlined
                        color="primary"
                        class="col desk-field desk-field--compact"
                        :placeholder="t('playersSearchRecentPlaceholder')"
                        @keyup.enter.prevent="runStartggSearch"
                      />
                      <QBtn
                        flat
                        dense
                        no-caps
                        color="primary"
                        icon="search"
                        :loading="searchingStartgg"
                        :label="t('playersSearchBtn')"
                        @click="runStartggSearch"
                      />
                    </div>

                    <div
                      v-if="searchingStartgg"
                      class="row items-center q-gutter-xs text-caption text-grey-4 q-py-xs"
                    >
                      <QSpinner size="14px" />
                      <span>{{ t('playersSearchingTournaments') }}</span>
                    </div>

                    <div v-else-if="startggSearchResults.length > 0" class="search-results-list">
                      <div
                        v-for="(cand, idx) in startggSearchResults"
                        :key="`${cand.startggId}-${idx}`"
                        class="search-result-row"
                        @click="pickStartggCandidate(cand)"
                      >
                        <QAvatar size="28px" class="bg-grey-8 text-white q-mr-sm">
                          <img
                            v-if="cand.avatarUrl"
                            :src="cand.avatarUrl"
                            alt=""
                            style="object-fit: cover"
                          />
                          <span v-else class="text-caption text-weight-bold">
                            {{ (cand.gamertag[0] || 'P').toUpperCase() }}
                          </span>
                        </QAvatar>
                        <div class="col min-w-0">
                          <div class="text-caption text-weight-bold text-white ellipsis">
                            {{ cand.gamertag }}
                            <span v-if="cand.team" class="text-grey-4 text-weight-regular">
                              ({{ cand.team }})
                            </span>
                          </div>
                          <div class="text-caption text-grey-5 ellipsis">
                            {{ cand.slug || cand.startggId }}
                            <span v-if="cand.tournamentName"> · {{ cand.tournamentName }}</span>
                          </div>
                        </div>
                        <QIcon name="add_link" size="16px" color="primary" />
                      </div>
                    </div>

                    <div v-else-if="startggSearchDone" class="text-caption text-grey-5 q-py-xs">
                      {{ t('playersSearchNoResults') }}
                    </div>
                  </div>
                </div>

                <div class="platform-link-card">
                  <div class="row items-center justify-between wrap q-gutter-xs">
                    <div class="row items-center q-gutter-xs">
                      <img
                        :src="challongeIcoUrl"
                        alt="Challonge"
                        style="width: 15px; height: 15px; transform: scale(1.1)"
                      />
                      <span class="text-caption text-weight-bold text-white">Challonge</span>
                      <QChip
                        v-if="form.challongeId"
                        dense
                        removable
                        color="dark"
                        text-color="white"
                        class="q-my-none q-ml-xs"
                        @remove="form.challongeId = ''"
                      >
                        <span class="id-mono">{{ form.challongeId }}</span>
                      </QChip>
                      <span v-else class="text-caption text-grey-6 q-ml-xs">
                        {{ t('playersPlatformUnlinked') }}
                      </span>
                    </div>

                    <QBtn
                      v-if="!form.challongeId && challongeConnected"
                      flat
                      dense
                      no-caps
                      size="xs"
                      color="secondary"
                      icon="search"
                      :label="t('playersSearchInTournamentsBtn')"
                      @click="openChallongeSearch"
                    />
                  </div>

                  <div v-if="!form.challongeId" class="row items-center q-gutter-xs q-mt-sm">
                    <QInput
                      v-model="challongeInput"
                      dense
                      outlined
                      color="primary"
                      class="col desk-field desk-field--compact"
                      :placeholder="t('playersChallongeLinkPlaceholder')"
                      @keyup.enter.prevent="linkChallongeManual"
                    />
                    <QBtn
                      unelevated
                      dense
                      no-caps
                      color="primary"
                      :disable="!challongeInput.trim()"
                      :label="t('playersLinkManualBtn')"
                      class="q-px-sm"
                      @click="linkChallongeManual"
                    />
                  </div>

                  <div
                    v-if="!form.challongeId && showChallongeSearch && challongeConnected"
                    class="tournament-search-box q-mt-sm"
                  >
                    <div class="row items-center q-gutter-xs q-mb-xs">
                      <QInput
                        v-model="challongeSearchQuery"
                        dense
                        outlined
                        color="primary"
                        class="col desk-field desk-field--compact"
                        :placeholder="t('playersSearchRecentPlaceholder')"
                        @keyup.enter.prevent="runChallongeSearch"
                      />
                      <QBtn
                        flat
                        dense
                        no-caps
                        color="primary"
                        icon="search"
                        :loading="searchingChallonge"
                        :label="t('playersSearchBtn')"
                        @click="runChallongeSearch"
                      />
                    </div>

                    <div
                      v-if="searchingChallonge"
                      class="row items-center q-gutter-xs text-caption text-grey-4 q-py-xs"
                    >
                      <QSpinner size="14px" />
                      <span>{{ t('playersSearchingTournaments') }}</span>
                    </div>

                    <div v-else-if="challongeSearchResults.length > 0" class="search-results-list">
                      <div
                        v-for="(cand, idx) in challongeSearchResults"
                        :key="`${cand.challongeId}-${idx}`"
                        class="search-result-row"
                        @click="pickChallongeCandidate(cand)"
                      >
                        <QAvatar size="28px" class="bg-grey-8 text-white q-mr-sm">
                          <img
                            v-if="cand.avatarUrl"
                            :src="cand.avatarUrl"
                            alt=""
                            style="object-fit: cover"
                          />
                          <span v-else class="text-caption text-weight-bold">
                            {{ (cand.gamertag[0] || 'P').toUpperCase() }}
                          </span>
                        </QAvatar>
                        <div class="col min-w-0">
                          <div class="text-caption text-weight-bold text-white ellipsis">
                            {{ cand.gamertag }}
                            <span v-if="cand.team" class="text-grey-4 text-weight-regular">
                              ({{ cand.team }})
                            </span>
                          </div>
                          <div class="text-caption text-grey-5 ellipsis">
                            #{{ cand.challongeId }}
                            <span v-if="cand.tournamentName"> · {{ cand.tournamentName }}</span>
                          </div>
                        </div>
                        <QIcon name="add_link" size="16px" color="primary" />
                      </div>
                    </div>

                    <div v-else-if="challongeSearchDone" class="text-caption text-grey-5 q-py-xs">
                      {{ t('playersSearchNoResults') }}
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </QForm>
        </div>

        <div v-if="editingId" class="dialog-split-col dialog-split-col--right">
          <PlayerHistoryPanel
            :player-id="editingId"
            :gamertag="form.gamertag"
            :startgg-id="form.startggId"
            :challonge-id="form.challongeId"
            :startgg-connected="startggConnected"
            :challonge-connected="challongeConnected"
            @select-player="handleSelectRival"
          />
        </div>
      </QCardSection>

      <QSeparator />

      <QCardActions class="dialog-footer row items-center justify-between">
        <div class="row items-center q-gutter-sm">
          <QBtn flat no-caps :label="t('playersBtnCancel')" color="grey-5" @click="requestClose" />
          <span v-if="isDirty" class="app-chip app-chip--warning">
            <QIcon name="edit" size="12px" />
            <span>{{ t('playerDialogUnsavedChanges') }}</span>
          </span>
          <KeycapHint v-else keys="Ctrl+S" />
        </div>

        <div class="row items-center q-gutter-xs">
          <QBtn
            v-if="!editingId"
            outline
            no-caps
            color="primary"
            :label="t('playersSaveAndAddAnother')"
            @click="submitPlayer(true)"
          />
          <QBtn
            unelevated
            no-caps
            color="primary"
            icon="check"
            :label="t('playersBtnSave')"
            :disable="!form.gamertag.trim()"
            class="primary-action-btn"
            @click="submitPlayer(false)"
          />
        </div>
      </QCardActions>
    </QCard>
  </QDialog>
</template>

<style scoped>
.players-dialog {
  min-width: 340px;
  max-width: 640px;
  width: min(640px, 94vw);
  display: flex;
  flex-direction: column;
  transition:
    max-width 0.2s ease,
    width 0.2s ease;
}

.players-dialog--wide {
  max-width: 1180px;
  width: min(1180px, 95vw);
  height: min(760px, 88vh);
}

.dialog-header {
  padding: 18px 24px;
  gap: 16px;
  background: rgba(255, 255, 255, 0.015);
  flex-shrink: 0;
}

.dialog-header__identity {
  gap: 16px;
}

.dialog-header__meta {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.dialog-header__title-row {
  gap: 8px;
}

.dialog-header__sub-row {
  gap: 6px 10px;
}

.dialog-header__actions {
  gap: 8px;
  flex-shrink: 0;
}

.dialog-header__socials {
  gap: 6px;
  margin-right: 4px;
}

.avatar-wrap {
  position: relative;
  flex-shrink: 0;
}

.avatar-preview {
  border: 2px solid rgba(230, 107, 60, 0.45);
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.35);
}

.avatar-flag-badge {
  position: absolute;
  right: -2px;
  bottom: -2px;
  width: 20px;
  height: 14px;
  border-radius: 3px;
  object-fit: cover;
  border: 1.5px solid rgba(15, 17, 24, 0.95);
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.45);
}

.team-pill {
  padding: 2px 7px;
  border-radius: 5px;
  background: var(--bg-primary-transparent);
  border: 1px solid rgba(230, 107, 60, 0.4);
  color: var(--q-primary);
  font-size: 0.72rem;
  font-weight: 700;
  letter-spacing: 0.03em;
  flex-shrink: 0;
}

.dialog-title {
  font-size: 1.15rem;
  font-weight: 700;
  line-height: 1.2;
}

.header-social-btn {
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid var(--border-subtle);
  color: var(--text-base);
}

.header-social-btn:hover {
  background: rgba(255, 255, 255, 0.1);
  border-color: var(--border-medium);
}

.social-icon {
  width: 14px;
  height: 14px;
}

.x-glyph {
  font-size: 0.8rem;
  font-weight: 700;
  line-height: 1;
}

.dialog-scroll-body {
  max-height: 74vh;
  overflow-y: auto;
  padding: 18px 20px;
}

.dialog-split-body {
  flex: 1 1 auto;
  min-height: 0;
  display: grid;
  grid-template-columns: minmax(0, 0.94fr) minmax(0, 1.06fr);
  gap: 0;
  padding: 0;
  overflow: hidden;
}

.dialog-split-col {
  min-width: 0;
  min-height: 0;
  overflow-y: auto;
  padding: 18px 20px;
}

.dialog-split-col--right {
  border-left: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.16);
}

@media (max-width: 920px) {
  .players-dialog--wide {
    height: auto;
    max-height: 90vh;
  }

  .dialog-split-body {
    grid-template-columns: minmax(0, 1fr);
    overflow-y: auto;
  }

  .dialog-split-col {
    overflow-y: visible;
  }

  .dialog-split-col--right {
    border-left: none;
    border-top: 1px solid var(--border-subtle);
  }
}

.form-section__title {
  font-size: 0.7rem;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: var(--text-muted);
}

.platform-link-card {
  padding: 10px 12px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}

.overwrite-banner {
  padding: 6px 10px;
  border-radius: 8px;
  background: rgba(var(--q-primary-rgb, 230, 107, 60), 0.12);
  border: 1px solid rgba(var(--q-primary-rgb, 230, 107, 60), 0.35);
}

.id-mono {
  font-family: var(--font-mono);
  font-size: 0.72rem;
}

.tournament-search-box {
  padding: 8px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px dashed rgba(255, 255, 255, 0.12);
}

.search-results-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-height: 170px;
  overflow-y: auto;
}

.search-result-row {
  display: flex;
  align-items: center;
  padding: 6px 8px;
  border-radius: 6px;
  cursor: pointer;
  background: rgba(255, 255, 255, 0.02);
  border: 1px solid transparent;
  transition:
    background-color 0.15s ease,
    border-color 0.15s ease;
}

.search-result-row:hover {
  background: rgba(255, 255, 255, 0.07);
  border-color: var(--q-primary);
}

.dialog-footer {
  padding: 12px 18px 14px;
  background: rgba(0, 0, 0, 0.16);
  flex-shrink: 0;
}

.min-w-0 {
  min-width: 0;
}
</style>
