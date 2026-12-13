<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { IntegrationHandle } from '../../composables/useIntegration';
import { t } from '../../i18n';
import { parseStartggUrl, parseChallongeUrl } from '../../util/tournament-url';

defineOptions({ name: 'TournamentSearchSelect' });

export interface Props {
  modelValue?: string;
  provider: 'startgg' | 'challonge';
  integration: IntegrationHandle;
  showAdminWarning?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  modelValue: '',
  showAdminWarning: false,
});

const emit = defineEmits<{
  'update:modelValue': [value: string];
}>();

const topTournaments = computed(() => props.integration.tournamentOptions.slice(0, 5));
const showAdvancedSearch = ref(false);
const tournamentInput = ref('');
const manualUrl = ref('');
const manualUrlError = ref(false);
const manualUrlErrorMessage = ref('');

const selectedSlug = computed({
  get: () => props.modelValue,
  set: (val: string) => {
    emit('update:modelValue', val);
  },
});

const selectSlug = (slug: string) => {
  selectedSlug.value = slug;
};

watch(
  () => props.provider,
  () => {
    manualUrl.value = '';
    manualUrlError.value = false;
    showAdvancedSearch.value = false;
    tournamentInput.value = '';
  },
);

const onManualUrlInput = (val: string | number | null) => {
  manualUrlError.value = false;
  if (!val) {
    selectSlug('');
    return;
  }

  const strVal = String(val).trim();
  if (props.provider === 'startgg') {
    const { slug, error } = parseStartggUrl(strVal);
    if (error) {
      manualUrlError.value = true;
      manualUrlErrorMessage.value = 'Invalid start.gg URL';
    } else if (slug) {
      selectSlug(slug);
    }
  } else {
    const { slug, error } = parseChallongeUrl(strVal);
    if (error) {
      manualUrlError.value = true;
      manualUrlErrorMessage.value = 'Invalid Challonge URL';
    } else if (slug) {
      selectSlug(slug);
    }
  }
};

const adminWarning = computed(() => {
  if (!props.showAdminWarning || !selectedSlug.value) return false;
  return !props.integration.tournamentOptions.some((o) => o.value === selectedSlug.value);
});
</script>

<template>
  <div class="tournament-search-select column q-gutter-md">
    <div v-if="topTournaments.length > 0">
      <div class="text-caption text-grey-5 q-mb-sm">
        {{ t('tournamentRecentTitle') }}
      </div>
      <div class="column q-gutter-sm">
        <QBtn
          v-for="tourn in topTournaments"
          :key="tourn.value"
          flat
          no-caps
          align="left"
          class="select-toggle-btn"
          :class="{ 'active-selection': selectedSlug === tourn.value }"
          @click="selectSlug(tourn.value)"
        >
          <div class="row items-center justify-between full-width">
            <span>{{ tourn.label }}</span>
            <QIcon v-if="selectedSlug === tourn.value" name="check" size="16px" />
          </div>
        </QBtn>
      </div>
    </div>

    <div v-if="!showAdvancedSearch && topTournaments.length > 0" class="q-mt-md text-center">
      <QBtn
        flat
        no-caps
        size="sm"
        color="grey-5"
        class="subtle-action-btn"
        :label="t('tournamentNotListed')"
        icon="search"
        @click="showAdvancedSearch = true"
      />
    </div>

    <template v-if="showAdvancedSearch || topTournaments.length === 0">
      <QSelect
        v-model="selectedSlug"
        v-model:input-value="tournamentInput"
        :options="integration.filteredTournamentOptions"
        option-value="value"
        option-label="label"
        emit-value
        map-options
        use-input
        hide-selected
        fill-input
        input-debounce="0"
        dense
        :label="t('tournamentSearchOther')"
        class="underlined-field q-mt-md"
        popup-content-class="glass-panel glass-dropdown"
        @filter="integration.filterTournaments"
      />

      <QInput
        v-model="manualUrl"
        dense
        :label="t('tournamentPasteUrlSlug')"
        class="underlined-field"
        :error="manualUrlError"
        :error-message="manualUrlErrorMessage"
        @update:model-value="onManualUrlInput"
      />
    </template>

    <div v-if="showAdminWarning && adminWarning" class="text-warning text-caption q-mt-sm">
      {{ t('tournamentAdminWarning') }}
    </div>
  </div>
</template>

<style scoped>
.select-toggle-btn {
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: 8px;
  color: #fff;
  transition: all 0.2s ease;
  width: 100%;
}

.select-toggle-btn:hover {
  background: rgba(255, 255, 255, 0.08);
  border-color: rgba(255, 255, 255, 0.16);
}

.select-toggle-btn.active-selection {
  background: rgba(var(--q-primary-rgb, 140, 29, 64), 0.15);
  border-color: var(--q-primary, #8c1d40);
  color: #fff;
}

.subtle-action-btn {
  border-radius: 6px;
  transition: all 0.2s ease;
}

.subtle-action-btn:hover {
  background: rgba(255, 255, 255, 0.06);
}

.underlined-field :deep(.q-field__control) {
  background: rgba(255, 255, 255, 0.03);
  border-radius: 6px;
}
</style>
