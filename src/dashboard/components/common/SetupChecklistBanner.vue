<script setup lang="ts">
import { computed } from 'vue';
import { RouterLink } from 'vue-router';
import { apiStatusReplicant } from '@/bridge/replicants';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { t } from '../../i18n';
import { useBracketStore } from '../../stores/bracket';
import { usePacksStore } from '../../stores/packs';
import { computeSetupChecklistState, type SetupStepId } from '../../util/setup-checklist';

defineOptions({ name: 'SetupChecklistBanner' });

const packsStore = usePacksStore();
const bracketStore = useBracketStore();
const ux = useDashboardUi();

const hasApiConnection = computed(() => {
  const status = apiStatusReplicant?.data;
  if (!status) return false;
  return status.startgg === 'connected' || status.challonge === 'connected';
});

const checklist = computed(() =>
  computeSetupChecklistState({
    installedPacksCount: packsStore.installedPackIds.length,
    obsConfigured: ux.obsConfigured.value,
    hasApiConnection: hasApiConnection.value,
    hasPinnedTournament: bracketStore.attached.provider !== null,
  }),
);

const shouldShow = computed(() => !ux.onboardingDismissed.value && !checklist.value.isAllReady);

const stepMeta: Record<
  SetupStepId,
  { titleKey: Parameters<typeof t>[0]; descKey: Parameters<typeof t>[0] }
> = {
  packs: { titleKey: 'setupChecklistStepPacksTitle', descKey: 'setupChecklistStepPacksDesc' },
  obs: { titleKey: 'setupChecklistStepObsTitle', descKey: 'setupChecklistStepObsDesc' },
  integrations: {
    titleKey: 'setupChecklistStepApiTitle',
    descKey: 'setupChecklistStepApiDesc',
  },
  tournament: {
    titleKey: 'setupChecklistStepTournamentTitle',
    descKey: 'setupChecklistStepTournamentDesc',
  },
};
const onStepClick = (stepId: SetupStepId, event: MouseEvent) => {
  if (stepId === 'integrations') {
    event.preventDefault();
    ux.openSettings('integrations');
  }
};
</script>

<template>
  <QCard v-if="shouldShow" class="glass-panel card-accent-top setup-checklist-card q-mb-md">
    <QCardSection class="q-py-sm q-px-md">
      <div class="setup-checklist-header q-mb-sm">
        <div class="setup-checklist-title-group">
          <QIcon name="rocket_launch" color="primary" size="20px" />
          <div>
            <div class="text-subtitle2 text-weight-bold">
              {{ t('setupChecklistTitle') }}
            </div>
            <div class="text-caption text-grey-5">
              {{ t('setupChecklistSubtitle') }}
            </div>
          </div>
        </div>

        <div class="row items-center q-gutter-x-sm">
          <span class="app-chip app-chip--primary app-chip--mono">
            {{
              t('setupChecklistProgress', {
                done: checklist.completedCount,
                total: checklist.totalCount,
              })
            }}
          </span>
          <QBtn
            flat
            dense
            no-caps
            size="sm"
            color="grey-5"
            icon="close"
            :label="t('setupChecklistDismiss')"
            class="subtle-action-btn"
            @click="ux.dismissOnboarding()"
          />
        </div>
      </div>

      <div class="setup-steps-grid">
        <div
          v-for="step in checklist.steps"
          :key="step.id"
          class="setup-step-tile"
          :class="{
            'is-done': step.completed,
            'is-next': checklist.nextRecommendedStepId === step.id,
          }"
        >
          <RouterLink :to="step.to" class="setup-step-link" @click="onStepClick(step.id, $event)">
            <div class="row items-center justify-between no-wrap q-mb-xs">
              <div class="row items-center q-gutter-x-xs no-wrap">
                <QIcon
                  :name="step.completed ? 'check_circle' : step.icon"
                  :color="
                    step.completed
                      ? 'positive'
                      : checklist.nextRecommendedStepId === step.id
                        ? 'primary'
                        : 'grey-5'
                  "
                  size="16px"
                />
                <span class="text-caption text-weight-bold ellipsis">
                  {{ t(stepMeta[step.id].titleKey) }}
                </span>
              </div>
              <QIcon name="arrow_forward" size="13px" class="step-arrow" />
            </div>
            <div class="text-caption text-grey-5 setup-step-desc">
              {{ t(stepMeta[step.id].descKey) }}
            </div>
          </RouterLink>

          <QBtn
            v-if="step.id === 'obs' && !step.completed"
            flat
            dense
            no-caps
            size="xs"
            color="grey-4"
            :label="t('setupChecklistMarkObsDone')"
            class="mark-obs-btn"
            @click.stop="ux.markObsConfigured()"
          />
        </div>
      </div>
    </QCardSection>
  </QCard>
</template>

<style scoped lang="scss">
.setup-checklist-card {
  border-color: var(--border-subtle) !important;
}

.setup-checklist-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 10px;
}

.setup-checklist-title-group {
  display: flex;
  align-items: center;
  gap: 10px;
}

.setup-steps-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 10px;
}

.setup-step-tile {
  position: relative;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  border-radius: 8px;
  padding: 8px 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  transition:
    border-color 0.16s ease,
    background-color 0.16s ease;

  &:hover {
    border-color: var(--border-medium);
    background: rgba(255, 255, 255, 0.04);
  }

  &.is-next {
    border-color: rgba(230, 107, 60, 0.45);
    background: rgba(230, 107, 60, 0.09);
  }

  &.is-done {
    opacity: 0.78;
    border-color: rgba(33, 186, 69, 0.3);
    background: rgba(33, 186, 69, 0.05);
  }
}

.setup-step-link {
  text-decoration: none;
  color: var(--text-base);
  display: block;
}

.setup-step-desc {
  font-size: 0.72rem;
  line-height: 1.25;
}

.step-arrow {
  color: var(--text-muted);
  opacity: 0.7;
}

.mark-obs-btn {
  align-self: flex-end;
  margin-top: 4px;
  font-size: 0.68rem;
}

@media (max-width: 1024px) {
  .setup-steps-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (max-width: 600px) {
  .setup-steps-grid {
    grid-template-columns: 1fr;
  }
}
</style>
