<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { getCountryOptions, resolveCountryCode } from '@/shared/countries';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { useNotify } from '../../composables/useNotify';
import type { Locale } from '../../i18n';
import { locale, setLocale, t } from '../../i18n';
import { useBracketStore } from '../../stores/bracket';
import { useGraphicsSettingsStore } from '../../stores/graphics-settings';
import { usePlayerHistoryStore } from '../../stores/player-history';
import { getFlagSvgUrl } from '../../util/flags';
import { ALL_TOUR_IDS } from '../../util/onboarding-tour';
import { playQueueChime } from '../../util/sound-alert';

defineOptions({ name: 'SettingsGeneralTab' });

const graphicsSettingsStore = useGraphicsSettingsStore();
const bracketStore = useBracketStore();
const playerHistoryStore = usePlayerHistoryStore();
const ux = useDashboardUi();
const route = useRoute();
const router = useRouter();
const { notifyInfo } = useNotify();

onMounted(() => {
  void playerHistoryStore.loadSummary();
});

const languageOptions = computed(() => [
  { label: t('languageEnglish'), value: 'en' as const },
  { label: t('languageSpanish'), value: 'es' as const },
]);

const selectedLanguage = computed<Locale>({
  get: () => locale.value,
  set: (value) => {
    setLocale(value);
  },
});

const defaultCountryOptions = computed(() => [
  { label: t('settingsDefaultCountryNone'), value: '' },
  ...getCountryOptions(locale.value),
]);

const defaultCountryFlagUrl = computed(() => {
  const code = resolveCountryCode(graphicsSettingsStore.defaultCountry);
  return code ? getFlagSvgUrl(code) : null;
});

const filteredCountryOptions = ref(defaultCountryOptions.value);

watch(defaultCountryOptions, (options) => {
  filteredCountryOptions.value = options;
});

const filterCountryOptions = (val: string, update: (cb: () => void) => void) => {
  update(() => {
    const needle = val.toLowerCase().trim();
    filteredCountryOptions.value = needle
      ? defaultCountryOptions.value.filter((country) =>
          country.label.toLowerCase().includes(needle),
        )
      : defaultCountryOptions.value;
  });
};
const startContextualTour = () => {
  ux.closeSettings();
  ux.startTourForRoute(route.path, () => router.push('/'));
};

const handleResetAllTours = () => {
  ux.resetAllTours();
  notifyInfo(t('tourResetDoneToast'));
};
</script>

<template>
  <div class="row q-col-gutter-md">
    <div class="col-12 col-md-6 column q-gutter-y-md">
      <div class="desk-section-card card-accent-top settings-card dashboard-stagger-1">
        <div class="desk-section-card__body">
          <div class="row items-center q-gutter-md">
            <div class="col">
              <div class="text-subtitle1 text-weight-medium">
                {{ t('settingsLanguageLabel') }}
              </div>
              <div class="text-caption text-grey-6">
                {{ t('settingsLanguageHint') }}
              </div>
            </div>
            <div class="col-auto">
              <QSelect
                v-model="selectedLanguage"
                emit-value
                map-options
                :options="languageOptions"
                dense
                options-dense
                outlined
                color="primary"
                popup-content-class="glass-panel glass-dropdown"
                class="desk-field desk-field--compact settings-lang-select"
              />
            </div>
          </div>
        </div>
      </div>

      <div class="desk-section-card settings-card dashboard-stagger-2">
        <div class="desk-section-card__body">
          <div class="row items-center q-gutter-md">
            <div class="col">
              <div class="text-subtitle1 text-weight-medium">
                {{ t('settingsDefaultCountryLabel') }}
              </div>
              <div class="text-caption text-grey-6">
                {{ t('settingsDefaultCountryHint') }}
              </div>
            </div>
            <div class="col-auto">
              <QSelect
                v-model="graphicsSettingsStore.defaultCountry"
                emit-value
                map-options
                use-input
                hide-selected
                fill-input
                input-debounce="0"
                :options="filteredCountryOptions"
                dense
                options-dense
                outlined
                color="primary"
                popup-content-class="glass-panel glass-dropdown"
                class="desk-field desk-field--compact settings-lang-select"
                style="min-width: 190px"
                @filter="filterCountryOptions"
              >
                <template #prepend>
                  <img
                    v-if="defaultCountryFlagUrl"
                    :src="defaultCountryFlagUrl"
                    :alt="graphicsSettingsStore.defaultCountry"
                    loading="lazy"
                    decoding="async"
                    class="settings-flag-thumb"
                  />
                  <QIcon v-else name="flag" />
                </template>
                <template #option="scope">
                  <QItem v-bind="scope.itemProps">
                    <QItemSection>
                      <QItemLabel class="row items-center no-wrap q-gutter-x-sm">
                        <img
                          v-if="scope.opt.value && getFlagSvgUrl(scope.opt.value)"
                          :src="getFlagSvgUrl(scope.opt.value)!"
                          :alt="scope.opt.value"
                          loading="lazy"
                          decoding="async"
                          class="settings-flag-thumb"
                        />
                        <span>{{ scope.opt.label }}</span>
                      </QItemLabel>
                    </QItemSection>
                  </QItem>
                </template>
              </QSelect>
            </div>
          </div>
        </div>
      </div>

      <div class="desk-section-card settings-card dashboard-stagger-3">
        <div class="desk-section-card__body column q-gutter-md">
          <div class="text-subtitle1 text-weight-medium">
            {{ t('settingsDataTitle') }}
          </div>
          <div class="row items-center q-gutter-md">
            <div class="col">
              <div class="text-body2 text-weight-medium">
                {{ t('settingsDataHistoryLabel') }}
              </div>
              <div class="text-caption text-grey-6">
                {{
                  playerHistoryStore.summary.syncedTournamentsCount > 0 ||
                  playerHistoryStore.summary.totalSetsCount > 0
                    ? t('settingsDataHistoryStats', {
                        tournaments: playerHistoryStore.summary.syncedTournamentsCount,
                        sets: playerHistoryStore.summary.totalSetsCount,
                      })
                    : t('settingsDataHistoryEmpty')
                }}
              </div>
            </div>
            <div class="col-auto row items-center q-gutter-xs">
              <QBtn
                flat
                dense
                no-caps
                size="sm"
                color="primary"
                icon="refresh"
                class="subtle-action-btn"
                :loading="playerHistoryStore.syncing"
                :label="t('playerHistoryFullResync')"
                @click="playerHistoryStore.syncTournaments({ force: true })"
              />
              <QBtn
                flat
                dense
                no-caps
                size="sm"
                color="negative"
                icon="delete_sweep"
                class="subtle-action-btn"
                :disable="
                  playerHistoryStore.syncing ||
                  (playerHistoryStore.summary.syncedTournamentsCount === 0 &&
                    playerHistoryStore.summary.totalSetsCount === 0)
                "
                :label="t('playerHistoryClearCache')"
                @click="playerHistoryStore.clearCache()"
              />
            </div>
          </div>

          <QSeparator />

          <div class="row items-center q-gutter-md">
            <div class="col">
              <div class="text-body2 text-weight-medium">
                {{ t('settingsDataTourLabel') }}
              </div>
              <div class="text-caption text-grey-6">
                {{
                  t('settingsDataTourHint', {
                    done: ux.completedTours.value.length,
                    total: ALL_TOUR_IDS.length,
                  })
                }}
              </div>
            </div>
            <div class="col-auto row items-center q-gutter-xs">
              <QBtn
                flat
                dense
                no-caps
                size="sm"
                color="primary"
                icon="explore"
                class="subtle-action-btn"
                :label="t('settingsDataTourStart')"
                @click="startContextualTour"
              />
              <QBtn
                v-if="ux.completedTours.value.length > 0"
                flat
                dense
                no-caps
                size="sm"
                color="grey-4"
                icon="restart_alt"
                class="subtle-action-btn"
                :label="t('settingsDataTourReset')"
                @click="handleResetAllTours"
              />
            </div>
          </div>
        </div>
      </div>
    </div>

    <div class="col-12 col-md-6 column q-gutter-y-md">
      <div class="desk-section-card card-accent-top settings-card dashboard-stagger-3">
        <div class="desk-section-card__body column q-gutter-md">
          <div class="text-subtitle1 text-weight-medium">
            {{ t('settingsToTitle') }}
          </div>
          <div class="row items-center q-gutter-md">
            <div class="col">
              <div class="text-body2 text-weight-medium">
                {{ t('settingsToTimerWarningLabel') }}
              </div>
              <div class="text-caption text-grey-6">
                {{ t('settingsToTimerWarningHint') }}
              </div>
            </div>
            <div class="col-auto">
              <QInput
                v-model.number="bracketStore.matchTimerWarningMinutes"
                type="number"
                min="0"
                max="180"
                :suffix="t('settingsMinutesSuffix')"
                dense
                outlined
                color="primary"
                class="desk-field desk-field--compact"
                style="width: 112px"
              />
            </div>
          </div>

          <QSeparator />

          <div class="row items-center q-gutter-md">
            <div class="col">
              <div class="text-body2 text-weight-medium">
                {{ t('settingsToQueueAlertsLabel') }}
              </div>
              <div class="text-caption text-grey-6">
                {{ t('settingsToQueueAlertsHint') }}
              </div>
            </div>
            <div class="col-auto">
              <QToggle v-model="bracketStore.queueAlertsEnabled" color="primary" dense />
            </div>
          </div>

          <div class="row items-center q-gutter-md">
            <div class="col">
              <div class="text-body2 text-weight-medium">
                {{ t('settingsToQueueSoundLabel') }}
              </div>
              <div class="text-caption text-grey-6">
                {{ t('settingsToQueueSoundHint') }}
              </div>
            </div>
            <div class="col-auto row items-center q-gutter-xs">
              <QBtn
                flat
                round
                dense
                size="sm"
                icon="volume_up"
                color="primary"
                class="subtle-action-btn"
                @click="playQueueChime()"
              >
                <QTooltip class="glass-tooltip">
                  {{ t('queueAlertTestSound') }}
                </QTooltip>
              </QBtn>
              <QToggle v-model="bracketStore.queueSoundEnabled" color="primary" dense />
            </div>
          </div>

          <QSeparator />

          <div class="row items-center q-gutter-md">
            <div class="col">
              <div class="text-body2 text-weight-medium">
                {{ t('settingsToAutoInProgressLabel') }}
              </div>
              <div class="text-caption text-grey-6">
                {{ t('settingsToAutoInProgressHint') }}
              </div>
            </div>
            <div class="col-auto">
              <QToggle v-model="bracketStore.autoMarkInProgress" color="primary" dense />
            </div>
          </div>

          <div class="row items-center q-gutter-md">
            <div class="col">
              <div class="text-body2 text-weight-medium">
                {{ t('settingsToAutoSyncLabel') }}
              </div>
              <div class="text-caption text-grey-6">
                {{ t('settingsToAutoSyncHint') }}
              </div>
            </div>
            <div class="col-auto">
              <QToggle v-model="bracketStore.autoSyncEnabled" color="primary" dense />
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.desk-section-card {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  overflow: hidden;
}

.desk-section-card__body {
  padding: 14px 16px;
}

.settings-card {
  width: 100%;
}

.settings-flag-thumb {
  width: 18px;
  height: 13px;
  border-radius: 2px;
  object-fit: cover;
  border: 1px solid rgba(255, 255, 255, 0.2);
  flex-shrink: 0;
}

.settings-lang-select {
  max-width: 280px;
}
</style>
