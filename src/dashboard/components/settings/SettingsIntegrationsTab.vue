<script setup lang="ts">
import { computed, ref } from 'vue';
import { useRouter } from 'vue-router';
import { getCapabilitySections } from '@/shared/settings-utils';
import { useConfirmDialog } from '../../composables/useConfirmDialog';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { useProviderIntegrations } from '../../composables/useIntegration';
import { useNotify } from '../../composables/useNotify';
import { t } from '../../i18n';
import { usePlayersStore } from '../../stores/players';
import ManualTokenDialog from './ManualTokenDialog.vue';

defineOptions({ name: 'SettingsIntegrationsTab' });

const router = useRouter();
const ux = useDashboardUi();
const playersStore = usePlayersStore();
const { notifySuccess, notifyInfo, notifyError } = useNotify();
const { confirmAction } = useConfirmDialog();

const { startgg, challonge } = useProviderIntegrations(playersStore);

const manualDialogOpen = ref(false);
const manualDialogProvider = ref<'startgg' | 'challonge'>('startgg');
const isSavingToken = ref(false);
const testingProvider = ref<'startgg' | 'challonge' | null>(null);

const openManualDialog = (provider: 'startgg' | 'challonge') => {
  manualDialogProvider.value = provider;
  manualDialogOpen.value = true;
};

const activeDialogHasToken = computed(() =>
  manualDialogProvider.value === 'startgg'
    ? startgg.hasTokenConfigured
    : challonge.hasTokenConfigured,
);

const saveManualToken = async (tokenValue: string) => {
  if (isSavingToken.value) return;
  const provider = manualDialogProvider.value;
  const handle = provider === 'startgg' ? startgg : challonge;

  isSavingToken.value = true;
  try {
    const ok = await handle.setManualToken(tokenValue, { silent: true });
    if (!ok) {
      notifyError(t('settingsTokenSaveFailed'));
      return;
    }

    manualDialogOpen.value = false;
    if (provider === 'startgg') {
      notifySuccess(tokenValue ? t('settingsStartggTokenSaved') : t('settingsStartggTokenRemoved'));
    } else {
      notifySuccess(
        tokenValue ? t('settingsChallongeTokenSaved') : t('settingsChallongeTokenRemoved'),
      );
    }
  } finally {
    isSavingToken.value = false;
  }
};

const deleteTokenFromDialog = async () => {
  await saveManualToken('');
};

const disconnectProvider = async (provider: 'startgg' | 'challonge') => {
  const providerName = provider === 'startgg' ? 'start.gg' : 'Challonge';
  const confirmed = await confirmAction({
    title: t('settingsDisconnectConfirmTitle', { provider: providerName }),
    message: t('settingsDisconnectConfirmMsg', { provider: providerName }),
    confirmLabel: t('settingsDisconnect'),
    destructive: true,
  });
  if (!confirmed) return;

  const handle = provider === 'startgg' ? startgg : challonge;
  const ok = await handle.setManualToken('', { silent: true });
  if (!ok) {
    notifyError(t('settingsTokenSaveFailed'));
    return;
  }

  notifyInfo(
    provider === 'startgg' ? t('settingsStartggDisconnected') : t('settingsChallongeDisconnected'),
  );
};

const verifyConnection = async (provider: 'startgg' | 'challonge') => {
  if (testingProvider.value) return;
  const handle = provider === 'startgg' ? startgg : challonge;
  const providerName = provider === 'startgg' ? 'start.gg' : 'Challonge';

  testingProvider.value = provider;
  try {
    const ok = await handle.loadRecentTournaments({ silentError: true });
    if (ok) {
      notifySuccess(t('settingsConnectionVerified', { provider: providerName }));
    } else {
      notifyError(
        handle.connectionError || t('settingsConnectionFailed', { provider: providerName }),
      );
    }
  } finally {
    testingProvider.value = null;
  }
};

const openTournamentHub = () => {
  ux.closeSettings();
  void router.push('/tournament');
};

const showCapabilityMatrix = ref(false);

const toggleCapabilityMatrix = () => {
  showCapabilityMatrix.value = !showCapabilityMatrix.value;
};

const capabilitySections = getCapabilitySections();
</script>

<template>
  <div class="integrations-layout">
    <div class="integrations-cards-grid">
      <div class="dashboard-stagger-1">
        <div class="desk-section-card card-accent-top settings-card integration-card column">
          <div class="integration-card__body col-grow">
            <div class="integration-card__header">
              <div class="integration-card__brand">
                <div class="integration-logo-box">
                  <img src="../../assets/startgg.svg" alt="start.gg" class="integration-logo-img" />
                </div>
                <div>
                  <div class="text-subtitle1 text-weight-bold leading-tight">start.gg</div>
                  <div class="text-caption text-grey-5">
                    {{ t('settingsStartggTagline') }}
                  </div>
                </div>
              </div>

              <span
                class="integration-status-pill"
                :class="
                  startgg.hasTokenConfigured
                    ? startgg.hasValidatedToken
                      ? 'is-connected'
                      : 'is-pending'
                    : 'is-disconnected'
                "
              >
                <QIcon
                  :name="
                    startgg.hasTokenConfigured
                      ? startgg.hasValidatedToken
                        ? 'check_circle'
                        : 'schedule'
                      : 'link_off'
                  "
                  size="13px"
                />
                <span>
                  {{
                    startgg.hasTokenConfigured
                      ? startgg.hasValidatedToken
                        ? t('playersConnected')
                        : t('settingsTokenSet')
                      : t('settingsNotConnected')
                  }}
                </span>
              </span>
            </div>

            <div class="text-body2 text-grey-5 q-mt-sm">
              {{ t('playersStartggHelp') }}
            </div>

            <div
              v-if="startgg.hasTokenConfigured && startgg.connectionError"
              class="integration-error-box row items-start no-wrap q-mt-sm"
            >
              <QIcon name="error_outline" color="negative" size="16px" class="q-mr-xs q-mt-xs" />
              <span class="text-caption">{{ startgg.connectionError }}</span>
            </div>
          </div>

          <div class="integration-card__footer">
            <div class="integration-card__actions">
              <QBtn
                v-if="!startgg.hasTokenConfigured"
                class="primary-action-btn"
                color="primary"
                icon="login"
                dense
                no-caps
                :label="t('playersConnectStartgg')"
                :loading="startgg.oauthLoading"
                @click="startgg.connectWithOAuth"
              />
              <template v-else>
                <QBtn
                  class="subtle-action-btn"
                  outline
                  dense
                  color="negative"
                  icon="link_off"
                  no-caps
                  :label="t('settingsDisconnect')"
                  @click="disconnectProvider('startgg')"
                >
                  <QTooltip class="glass-tooltip">
                    {{ t('tooltipDisconnectAccount') }}
                  </QTooltip>
                </QBtn>
                <QBtn
                  class="subtle-action-btn"
                  flat
                  dense
                  color="grey-4"
                  icon="verified_user"
                  no-caps
                  :loading="testingProvider === 'startgg' || startgg.loadingTournaments"
                  :label="t('settingsTestConnection')"
                  @click="verifyConnection('startgg')"
                />
              </template>
              <QBtn
                v-if="!startgg.hasTokenConfigured"
                class="subtle-action-btn"
                flat
                dense
                color="grey-4"
                icon="vpn_key"
                no-caps
                :label="t('playersUsePersonalApi')"
                @click="openManualDialog('startgg')"
              >
                <QTooltip class="glass-tooltip">
                  {{ t('tooltipManualApiToken') }}
                </QTooltip>
              </QBtn>
            </div>

            <QBtn
              v-if="startgg.hasTokenConfigured"
              flat
              dense
              no-caps
              color="primary"
              icon-right="arrow_forward"
              :label="t('settingsOpenHubBtn')"
              class="subtle-action-btn"
              @click="openTournamentHub"
            />
          </div>
        </div>
      </div>

      <div class="dashboard-stagger-2">
        <div class="desk-section-card card-accent-top settings-card integration-card column">
          <div class="integration-card__body col-grow">
            <div class="integration-card__header">
              <div class="integration-card__brand">
                <div class="integration-logo-box">
                  <img
                    src="../../assets/challonge.ico"
                    alt="Challonge"
                    class="integration-logo-img"
                  />
                </div>
                <div>
                  <div class="text-subtitle1 text-weight-bold leading-tight">Challonge</div>
                  <div class="text-caption text-grey-5">
                    {{ t('settingsChallongeTagline') }}
                  </div>
                </div>
              </div>

              <span
                class="integration-status-pill"
                :class="
                  challonge.hasTokenConfigured
                    ? challonge.hasValidatedToken
                      ? 'is-connected'
                      : 'is-pending'
                    : 'is-disconnected'
                "
              >
                <QIcon
                  :name="
                    challonge.hasTokenConfigured
                      ? challonge.hasValidatedToken
                        ? 'check_circle'
                        : 'schedule'
                      : 'link_off'
                  "
                  size="13px"
                />
                <span>
                  {{
                    challonge.hasTokenConfigured
                      ? challonge.hasValidatedToken
                        ? t('playersConnected')
                        : t('settingsTokenSet')
                      : t('settingsNotConnected')
                  }}
                </span>
              </span>
            </div>

            <div class="text-body2 text-grey-5 q-mt-sm">
              {{ t('playersChallongeHelp') }}
            </div>

            <div
              v-if="challonge.hasTokenConfigured && challonge.connectionError"
              class="integration-error-box row items-start no-wrap q-mt-sm"
            >
              <QIcon name="error_outline" color="negative" size="16px" class="q-mr-xs q-mt-xs" />
              <span class="text-caption">{{ challonge.connectionError }}</span>
            </div>
          </div>

          <div class="integration-card__footer">
            <div class="integration-card__actions">
              <template v-if="!challonge.hasTokenConfigured">
                <QBtn
                  class="primary-action-btn"
                  color="primary"
                  icon="vpn_key"
                  dense
                  no-caps
                  :label="t('settingsChallongeUsePersonalApiV1')"
                  @click="openManualDialog('challonge')"
                >
                  <QTooltip class="glass-tooltip">
                    {{ t('tooltipChallongeManualApiV1') }}
                  </QTooltip>
                </QBtn>
                <span class="oauth-soon-wrapper">
                  <QBtn
                    class="subtle-action-btn"
                    flat
                    dense
                    disable
                    color="grey-5"
                    icon="login"
                    no-caps
                  >
                    <span>{{ t('playersConnectChallonge') }}</span>
                    <span class="app-chip app-chip--neutral q-ml-xs">
                      {{ t('settingsComingSoon') }}
                    </span>
                  </QBtn>
                  <QTooltip class="glass-tooltip">
                    {{ t('tooltipChallongeOauthComingSoon') }}
                  </QTooltip>
                </span>
              </template>
              <template v-else>
                <QBtn
                  class="subtle-action-btn"
                  outline
                  dense
                  color="negative"
                  icon="link_off"
                  no-caps
                  :label="t('settingsDisconnect')"
                  @click="disconnectProvider('challonge')"
                >
                  <QTooltip class="glass-tooltip">
                    {{ t('tooltipDisconnectAccount') }}
                  </QTooltip>
                </QBtn>
                <QBtn
                  class="subtle-action-btn"
                  flat
                  dense
                  color="grey-4"
                  icon="verified_user"
                  no-caps
                  :loading="testingProvider === 'challonge' || challonge.loadingTournaments"
                  :label="t('settingsTestConnection')"
                  @click="verifyConnection('challonge')"
                />
                <QBtn
                  class="subtle-action-btn"
                  flat
                  dense
                  color="grey-4"
                  icon="vpn_key"
                  no-caps
                  :label="t('settingsUpdateToken')"
                  @click="openManualDialog('challonge')"
                />
              </template>
            </div>

            <QBtn
              v-if="challonge.hasTokenConfigured"
              flat
              dense
              no-caps
              color="primary"
              icon-right="arrow_forward"
              :label="t('settingsOpenHubBtn')"
              class="subtle-action-btn"
              @click="openTournamentHub"
            />
          </div>
        </div>
      </div>
    </div>

    <div class="desk-section-card settings-card dashboard-stagger-3">
      <div class="cap-matrix-card__header">
        <div class="cursor-pointer cap-matrix-card__title" @click="toggleCapabilityMatrix">
          <div class="text-subtitle1 text-weight-bold">
            {{ t('settingsCapMatrixTitle') }}
          </div>
          <div class="text-caption text-grey-5">
            {{ t('settingsCapMatrixSubtitle') }}
          </div>
        </div>

        <div class="cap-matrix-card__controls">
          <QBtn
            flat
            dense
            no-caps
            size="sm"
            color="grey-4"
            :icon-right="showCapabilityMatrix ? 'expand_less' : 'expand_more'"
            :label="
              showCapabilityMatrix
                ? t('settingsCapMatrixToggleHide')
                : t('settingsCapMatrixToggleShow')
            "
            @click="toggleCapabilityMatrix"
          />
        </div>
      </div>

      <QSlideTransition>
        <div v-if="showCapabilityMatrix">
          <QSeparator />

          <div class="cap-matrix">
            <div class="cap-matrix__header">
              <div
                class="cap-matrix__feature text-caption text-uppercase text-grey-5 text-weight-bold"
              >
                {{ t('settingsCapabilityTitle') }}
              </div>
              <div class="cap-matrix__platform">
                <img src="../../assets/startgg.svg" alt="start.gg" class="cap-matrix__logo" />
                <span class="text-caption text-weight-bold">start.gg</span>
              </div>
              <div class="cap-matrix__platform">
                <img src="../../assets/challonge.ico" alt="Challonge" class="cap-matrix__logo" />
                <span class="text-caption text-weight-bold">Challonge</span>
              </div>
            </div>

            <template v-for="section in capabilitySections" :key="section.key">
              <div class="cap-matrix__group row items-center q-gutter-x-xs">
                <QIcon :name="section.icon" size="15px" color="primary" />
                <span class="text-caption text-weight-bold text-uppercase text-grey-4">
                  {{ t(section.titleKey) }}
                </span>
              </div>

              <div
                v-for="cap in section.items"
                :key="cap.key"
                class="cap-matrix__row"
                :class="{ 'cap-matrix__row--diff': cap.startgg !== cap.challonge }"
              >
                <div class="cap-matrix__feature text-body2">
                  {{ t(cap.labelKey) }}
                </div>

                <div class="cap-matrix__platform">
                  <QIcon
                    :name="cap.startgg ? 'check_circle' : 'remove_circle_outline'"
                    :color="cap.startgg ? 'positive' : 'grey-7'"
                    size="19px"
                  />
                  <QIcon
                    v-if="cap.startggNoteKey"
                    name="info_outline"
                    size="14px"
                    color="grey-5"
                    class="q-ml-xs cursor-pointer"
                  >
                    <QTooltip class="glass-tooltip">
                      {{ t(cap.startggNoteKey) }}
                    </QTooltip>
                  </QIcon>
                </div>

                <div class="cap-matrix__platform">
                  <QIcon
                    :name="cap.challonge ? 'check_circle' : 'remove_circle_outline'"
                    :color="cap.challonge ? 'positive' : 'grey-7'"
                    size="19px"
                  />
                  <QIcon
                    v-if="cap.challongeNoteKey"
                    name="info_outline"
                    size="14px"
                    color="grey-5"
                    class="q-ml-xs cursor-pointer"
                  >
                    <QTooltip class="glass-tooltip">
                      {{ t(cap.challongeNoteKey) }}
                    </QTooltip>
                  </QIcon>
                </div>
              </div>
            </template>
          </div>
        </div>
      </QSlideTransition>
    </div>

    <ManualTokenDialog
      v-model="manualDialogOpen"
      :provider="manualDialogProvider"
      :has-token-configured="activeDialogHasToken"
      :saving="isSavingToken"
      @save="saveManualToken"
      @delete="deleteTokenFromDialog"
    />
  </div>
</template>

<style scoped>
.integrations-layout {
  display: flex;
  flex-direction: column;
  gap: 24px;
  padding: 2px 0 8px 0;
}

.integrations-cards-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 24px;
  align-items: stretch;
}

.integrations-cards-grid > div {
  display: flex;
}

.desk-section-card {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  overflow: hidden;
}

.settings-card {
  width: 100%;
}

.integration-card {
  flex: 1;
}

.integration-card__body {
  padding: 14px 16px;
}

.integration-card__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  margin-bottom: 8px;
}

.integration-card__brand {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.integration-card__footer {
  padding: 10px 16px;
  border-top: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.18);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  flex-wrap: wrap;
}

.integration-card__actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.oauth-soon-wrapper {
  display: inline-flex;
  cursor: not-allowed;
}

.cap-matrix-card__header {
  padding: 12px 16px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.cap-matrix-card__title {
  flex: 1;
  min-width: 200px;
}

.cap-matrix-card__controls {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}

@media (max-width: 1023px) {
  .integrations-cards-grid {
    grid-template-columns: 1fr;
  }
}

.integration-logo-box {
  width: 36px;
  height: 36px;
  border-radius: 8px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-subtle);
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}

.integration-logo-img {
  width: 22px;
  height: 22px;
  object-fit: contain;
}

.integration-status-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 9px;
  border-radius: 999px;
  font-size: 0.72rem;
  font-weight: 600;
  white-space: nowrap;
}

.integration-status-pill.is-connected {
  background: rgba(16, 185, 129, 0.14);
  color: #34d399;
  border: 1px solid rgba(16, 185, 129, 0.35);
}

.integration-status-pill.is-pending {
  background: rgba(245, 158, 11, 0.14);
  color: #fbbf24;
  border: 1px solid rgba(245, 158, 11, 0.35);
}

.integration-status-pill.is-disconnected {
  background: rgba(255, 255, 255, 0.04);
  color: var(--text-muted);
  border: 1px solid var(--border-subtle);
}

.integration-error-box {
  padding: 8px 10px;
  border-radius: 8px;
  background: rgba(244, 67, 54, 0.1);
  border: 1px solid rgba(244, 67, 54, 0.32);
  color: #fca5a5;
  line-height: 1.35;
}

.cap-matrix {
  display: flex;
  flex-direction: column;
}

.cap-matrix__header,
.cap-matrix__row {
  display: grid;
  grid-template-columns: minmax(200px, 1fr) 128px 128px;
  align-items: center;
  padding: 10px 16px;
  gap: 8px;
}

.cap-matrix__header {
  background: rgba(255, 255, 255, 0.02);
  border-bottom: 1px solid var(--border-subtle);
}

.cap-matrix__group {
  padding: 8px 16px;
  background: var(--bg-subtle);
  border-bottom: 1px solid var(--border-subtle);
  letter-spacing: 0.04em;
}

.cap-matrix__row {
  border-bottom: 1px solid rgba(255, 255, 255, 0.05);
  transition: background-color 0.15s ease;
}

.cap-matrix__row:last-child {
  border-bottom: none;
}

.cap-matrix__row:hover {
  background: rgba(255, 255, 255, 0.03);
}

.cap-matrix__row--diff {
  background: rgba(230, 107, 60, 0.04);
}

.cap-matrix__platform {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
}

.cap-matrix__logo {
  width: 16px;
  height: 16px;
  object-fit: contain;
}

@media (max-width: 600px) {
  .cap-matrix__header,
  .cap-matrix__row {
    grid-template-columns: 1fr 84px 84px;
    padding: 8px 12px;
  }
}
</style>
