<script setup lang="ts">
import { ref } from 'vue';
import type { NormalizedContributor } from '@/shared/about-utils';
import challongeIcoUrl from '../../assets/challonge.ico';
import startggSvgUrl from '../../assets/startgg.svg';
import { t } from '../../i18n';

defineOptions({ name: 'AboutCreditsTab' });

interface Props {
  contributors: NormalizedContributor[];
  loading: boolean;
  error: string | null;
}

defineProps<Props>();

const emit = defineEmits<{
  retry: [];
}>();

const brokenAvatars = ref<Record<string, boolean>>({});

type AckRoleKey =
  'aboutAckOpeikRole' | 'aboutAckStartggRole' | 'aboutAckChallongeRole' | 'aboutAckFlagIconsRole';

interface AcknowledgmentItem {
  name: string;
  roleKey: AckRoleKey;
  url: string;
  avatar?: string;
  avatarContain?: boolean;
  icon?: string;
}

interface TechStackItem {
  label: string;
  icon: string;
  url: string;
}

const acknowledgments: AcknowledgmentItem[] = [
  {
    name: 'opeik',
    roleKey: 'aboutAckOpeikRole',
    url: 'https://github.com/opeik/runback',
    avatar: 'https://github.com/opeik.png',
  },
  {
    name: 'start.gg',
    roleKey: 'aboutAckStartggRole',
    url: 'https://www.start.gg/',
    avatar: startggSvgUrl,
    avatarContain: true,
  },
  {
    name: 'Challonge',
    roleKey: 'aboutAckChallongeRole',
    url: 'https://challonge.com/',
    avatar: challongeIcoUrl,
    avatarContain: true,
  },
  {
    name: 'flag-icons',
    roleKey: 'aboutAckFlagIconsRole',
    url: 'https://github.com/lipis/flag-icons',
    icon: 'flag',
  },
];

const techStack: TechStackItem[] = [
  { label: 'Tauri v2', icon: 'desktop_windows', url: 'https://v2.tauri.app/' },
  { label: 'Rust', icon: 'memory', url: 'https://www.rust-lang.org/' },
  { label: 'Axum', icon: 'dns', url: 'https://github.com/tokio-rs/axum' },
  { label: 'Tokio', icon: 'speed', url: 'https://tokio.rs/' },
  { label: 'Vue 3', icon: 'hub', url: 'https://vuejs.org/' },
  { label: 'Pinia', icon: 'inventory_2', url: 'https://pinia.vuejs.org/' },
  { label: 'Quasar', icon: 'style', url: 'https://quasar.dev/' },
  { label: 'TypeScript', icon: 'data_object', url: 'https://www.typescriptlang.org/' },
  { label: 'Vite', icon: 'bolt', url: 'https://vite.dev/' },
];

const markAvatarBroken = (key: string) => {
  brokenAvatars.value = {
    ...brokenAvatars.value,
    [key]: true,
  };
};
</script>

<template>
  <div class="credits-section-card card-accent-top q-pa-md dashboard-stagger-1">
    <div class="q-mb-md">
      <div class="row items-center justify-between q-mb-sm">
        <div class="text-caption text-weight-medium" style="color: var(--text-muted)">
          {{ t('aboutContributorsTitle') }}
        </div>
        <QBtn
          v-if="!loading && !error"
          flat
          dense
          round
          size="xs"
          color="grey-5"
          icon="refresh"
          @click="emit('retry')"
        >
          <QTooltip class="glass-tooltip">
            {{ t('aboutChangelogRefresh') }}
          </QTooltip>
        </QBtn>
      </div>

      <div v-if="loading" class="row q-gutter-sm q-px-sm">
        <QSpinner color="primary" size="2em" />
      </div>
      <div
        v-else-if="error"
        class="row items-center q-gutter-sm q-px-sm text-negative text-caption"
      >
        <span>{{ error }}</span>
        <QBtn
          flat
          dense
          no-caps
          size="sm"
          color="primary"
          icon="refresh"
          :label="t('aboutRetry')"
          @click="emit('retry')"
        />
      </div>
      <div
        v-else-if="contributors.length === 0"
        class="q-px-sm text-caption"
        style="color: var(--text-muted)"
      >
        {{ t('aboutContributorsEmpty') }}
      </div>
      <div v-else class="row q-gutter-sm q-px-sm">
        <a
          v-for="contributor in contributors"
          :key="contributor.login"
          :href="contributor.htmlUrl"
          target="_blank"
          rel="noopener noreferrer"
          class="contributor-avatar-link"
        >
          <QAvatar size="40px" color="primary" text-color="white" class="cursor-pointer shadow-1">
            <img
              v-if="contributor.avatarUrl && !brokenAvatars[contributor.avatarUrl]"
              :src="contributor.avatarUrl"
              :alt="contributor.login"
              loading="lazy"
              decoding="async"
              @error="markAvatarBroken(contributor.avatarUrl)"
            />
            <span v-else class="text-weight-bold text-uppercase">
              {{ contributor.login.slice(0, 1) }}
            </span>
            <QTooltip class="glass-tooltip">
              <div>{{ contributor.login }}</div>
              <div v-if="contributor.contributions > 0" class="text-caption" style="opacity: 0.78">
                {{ contributor.contributions }} {{ t('aboutContributorCommitsLabel') }}
              </div>
            </QTooltip>
          </QAvatar>
        </a>
      </div>
    </div>

    <QSeparator class="q-my-md" style="background: var(--border-subtle)" />

    <div class="q-mb-md">
      <div class="text-caption text-weight-medium q-mb-sm" style="color: var(--text-muted)">
        {{ t('aboutAcknowledgmentsTitle') }}
      </div>
      <QList dense class="rounded-borders">
        <QItem
          v-for="item in acknowledgments"
          :key="item.name"
          tag="a"
          :href="item.url"
          target="_blank"
          rel="noopener noreferrer"
          clickable
          class="q-px-sm rounded-borders ack-item"
          style="color: var(--text-base)"
        >
          <QItemSection avatar style="min-width: 32px">
            <QAvatar size="32px" color="grey-9" text-color="white" class="ack-avatar">
              <img
                v-if="item.avatar && !brokenAvatars[item.avatar]"
                :src="item.avatar"
                :alt="item.name"
                loading="lazy"
                decoding="async"
                :class="{ 'ack-logo-img': item.avatarContain }"
                @error="markAvatarBroken(item.avatar)"
              />
              <QIcon v-else-if="item.icon" :name="item.icon" size="18px" />
              <span v-else class="text-caption text-weight-bold text-uppercase">
                {{ item.name.slice(0, 1) }}
              </span>
            </QAvatar>
          </QItemSection>
          <QItemSection>
            <QItemLabel class="text-body2 text-weight-medium">
              {{ item.name }}
            </QItemLabel>
            <QItemLabel caption style="color: var(--text-muted)">
              {{ t(item.roleKey) }}
            </QItemLabel>
          </QItemSection>
          <QItemSection side>
            <QIcon name="open_in_new" size="14px" class="ack-external-icon" />
          </QItemSection>
        </QItem>
      </QList>
    </div>

    <QSeparator class="q-my-md" style="background: var(--border-subtle)" />

    <div>
      <div class="text-caption text-weight-medium q-mb-sm" style="color: var(--text-muted)">
        {{ t('aboutTechStackTitle') }}
      </div>
      <div class="row q-gutter-sm">
        <a
          v-for="tech in techStack"
          :key="tech.label"
          :href="tech.url"
          target="_blank"
          rel="noopener noreferrer"
          class="tech-chip-link"
        >
          <QChip :icon="tech.icon" :label="tech.label" size="sm" class="tech-chip q-ma-none" />
        </a>
      </div>
    </div>

    <QSeparator class="q-my-md" style="background: var(--border-subtle)" />

    <div>
      <div class="text-caption text-weight-medium q-mb-sm" style="color: var(--text-muted)">
        {{ t('aboutLegalDisclaimerTitle') }}
      </div>
      <div class="text-caption text-weight-regular legal-box">
        {{ t('aboutLegalDisclaimerText') }}
      </div>
    </div>
  </div>
</template>

<style scoped>
.credits-section-card {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  overflow: hidden;
}

.contributor-avatar-link {
  transition:
    transform 0.2s ease,
    filter 0.2s ease;
  display: block;
}

.contributor-avatar-link:hover {
  transform: translateY(-2px);
  filter: brightness(1.15);
}

.ack-avatar {
  border: 1px solid var(--border-subtle);
}

.ack-logo-img {
  width: 100%;
  height: 100%;
  padding: 5px;
  object-fit: contain;
}

.ack-external-icon {
  color: var(--text-muted);
  opacity: 0.45;
  transition:
    opacity 0.18s ease,
    color 0.18s ease;
}

.ack-item:hover .ack-external-icon,
.ack-item:focus-visible .ack-external-icon {
  opacity: 1;
  color: var(--q-primary);
}

.tech-chip-link {
  display: inline-flex;
  text-decoration: none;
  border-radius: 12px;
  outline: none;
  transition: transform 0.18s ease;
}

.tech-chip {
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
  color: var(--text-base);
  font-weight: 500;
  cursor: pointer;
  transition:
    border-color 0.15s ease,
    background-color 0.15s ease;
}

.tech-chip-link:hover,
.tech-chip-link:focus-visible {
  transform: translateY(-1px);
}

.tech-chip-link:hover .tech-chip,
.tech-chip-link:focus-visible .tech-chip {
  border-color: var(--q-primary);
  background: rgba(230, 107, 60, 0.14);
}

.legal-box {
  padding: 10px 12px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  color: var(--text-muted);
  line-height: 1.45;
}
</style>
