<script setup lang="ts">
import { computed, onBeforeUnmount, watch } from 'vue';
import type { PackAssetKind, PackCharacter, PackRegistryEntry } from '@/types/packs';
import { formatPackBytes } from '@/shared/packs';
import { t } from '../../i18n';

defineOptions({ name: 'PackCharacterLightbox' });

interface Props {
  modelValue: boolean;
  pack: PackRegistryEntry | null;
  characters: PackCharacter[];
  activeIndex: number;
  kind: PackAssetKind;
  assistLabel?: string;
  getCharacterImageUrl: (slug: string, isThumb?: boolean) => string;
}

const props = defineProps<Props>();

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  'update:activeIndex': [value: number];
}>();

const isOpen = computed({
  get: () => props.modelValue,
  set: (val: boolean) => emit('update:modelValue', val),
});

const activeCharacter = computed<PackCharacter | null>(() => {
  if (props.activeIndex < 0 || props.activeIndex >= props.characters.length) return null;
  return props.characters[props.activeIndex] ?? null;
});

const canNavigate = computed(() => props.characters.length > 1);

const resolvedAssistLabel = computed(() => props.assistLabel || t('packsAssistDefaultSingular'));

const prevTooltip = computed(() =>
  props.kind === 'assist'
    ? t('packsLightboxPrevItem', { role: resolvedAssistLabel.value.toLowerCase() })
    : t('packsLightboxPrev'),
);

const nextTooltip = computed(() =>
  props.kind === 'assist'
    ? t('packsLightboxNextItem', { role: resolvedAssistLabel.value.toLowerCase() })
    : t('packsLightboxNext'),
);

const imageUrl = computed(() => {
  if (!activeCharacter.value) return '';
  return props.getCharacterImageUrl(activeCharacter.value.slug, false);
});

const goPrev = () => {
  if (!canNavigate.value) return;
  const next = (props.activeIndex - 1 + props.characters.length) % props.characters.length;
  emit('update:activeIndex', next);
};

const goNext = () => {
  if (!canNavigate.value) return;
  const next = (props.activeIndex + 1) % props.characters.length;
  emit('update:activeIndex', next);
};

const handleKeydown = (e: KeyboardEvent) => {
  if (!props.modelValue) return;
  if (e.key === 'ArrowLeft') {
    e.preventDefault();
    goPrev();
  } else if (e.key === 'ArrowRight') {
    e.preventDefault();
    goNext();
  }
};

watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      window.addEventListener('keydown', handleKeydown);
    } else {
      window.removeEventListener('keydown', handleKeydown);
    }
  },
  { immediate: true },
);

onBeforeUnmount(() => {
  window.removeEventListener('keydown', handleKeydown);
});
</script>

<template>
  <QDialog v-model="isOpen" backdrop-filter="blur(4px) brightness(60%)">
    <QCard v-if="activeCharacter" class="image-preview-card glass-panel card-accent-top text-white">
      <div class="lightbox__header">
        <div class="row items-center q-gutter-sm">
          <div class="text-subtitle1 text-weight-bold">
            {{ activeCharacter.name }}
          </div>
          <span v-if="kind === 'assist'" class="app-chip app-chip--info">
            {{ resolvedAssistLabel }}
          </span>
          <span v-if="activeCharacter.dlc" class="app-chip app-chip--warning">DLC</span>
          <span v-else class="app-chip app-chip--neutral">
            {{ t('packsRosterFilterBase') }}
          </span>
          <span v-if="characters.length > 0" class="text-caption text-grey-5 counter-text">
            {{ activeIndex + 1 }} / {{ characters.length }}
          </span>
        </div>

        <QBtn
          v-close-popup
          flat
          round
          dense
          size="sm"
          icon="close"
          color="grey-5"
          class="subtle-action-btn"
        />
      </div>

      <QCardSection class="lightbox-body">
        <QBtn
          v-if="canNavigate"
          flat
          round
          icon="chevron_left"
          color="white"
          class="nav-arrow-btn nav-arrow-btn--left"
          @click="goPrev"
        >
          <QTooltip class="glass-tooltip">{{ prevTooltip }}</QTooltip>
        </QBtn>

        <img
          :key="`${kind}-${activeCharacter.slug}`"
          :src="imageUrl"
          class="preview-img img-fade-in"
          :alt="activeCharacter.name"
          decoding="async"
          @error="isOpen = false"
        />

        <QBtn
          v-if="canNavigate"
          flat
          round
          icon="chevron_right"
          color="white"
          class="nav-arrow-btn nav-arrow-btn--right"
          @click="goNext"
        >
          <QTooltip class="glass-tooltip">{{ nextTooltip }}</QTooltip>
        </QBtn>
      </QCardSection>

      <div class="lightbox__footer">
        <div class="row items-center q-gutter-sm text-caption text-grey-4">
          <span class="slug-pill">{{ activeCharacter.slug }}</span>
          <span v-if="activeCharacter.sizeBytes > 0" class="font-mono">
            {{ formatPackBytes(activeCharacter.sizeBytes) }}
          </span>
        </div>
      </div>
    </QCard>
  </QDialog>
</template>

<style scoped>
.image-preview-card {
  min-width: 340px;
  max-width: 90vw;
  width: 640px;
  border-radius: 12px !important;
  border: 1px solid var(--border-subtle);
  overflow: hidden;
}

.lightbox__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.lightbox__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 18px 12px;
  border-top: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.16);
}

.lightbox-body {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 280px;
  padding: 20px 52px;
  background: rgba(0, 0, 0, 0.24);
}

.preview-img {
  max-width: 100%;
  max-height: 62vh;
  object-fit: contain;
  border-radius: 8px;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.5);
}

.nav-arrow-btn {
  position: absolute;
  top: 50%;
  transform: translateY(-50%);
  background: rgba(0, 0, 0, 0.45);
  border: 1px solid rgba(255, 255, 255, 0.12);
  z-index: 2;
}

.nav-arrow-btn:hover {
  background: rgba(0, 0, 0, 0.72);
}

.nav-arrow-btn--left {
  left: 10px;
}

.nav-arrow-btn--right {
  right: 10px;
}

.counter-text {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
}

.slug-pill {
  font-family: var(--font-mono);
  font-size: 0.72rem;
  padding: 2px 6px;
  border-radius: 4px;
  background: rgba(255, 255, 255, 0.06);
  color: var(--text-muted);
}
</style>
