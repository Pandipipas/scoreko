<script setup lang="ts">
import { computed, inject, nextTick, onBeforeUnmount, ref, watch } from 'vue';
import { CHARACTER_GAME_KEY } from '../../composables/useCharacterGame';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { useTourDemoAssets } from '../../composables/useTourDemoAssets';
import { t } from '../../i18n';
import { useBracketStore } from '../../stores/bracket';
import { usePacksStore } from '../../stores/packs';
import { usePlayersStore } from '../../stores/players';
import { useScoreboardStore } from '../../stores/scoreboard';
import { getFlagSvgUrl } from '../../util/flags';
import {
  findPackByGameName,
  getSideMatchProgress,
  getSidePlayerNumbers,
  getBannerCountryCode,
  getBannerPalette,
  resolveSidePartnerIdentity,
  type SideMatchProgress,
} from '../../util/scoreboard-banner';
import { TOUR_DEMO_SCOREBOARD } from '../../util/tour-demo-data';

defineOptions({ name: 'ScoreboardBanner' });

type Side = 'left' | 'right';
type ScoreAnim = '' | 'is-score-up' | 'is-score-down';

interface BannerPortraitSlot {
  slotIndex: number;
  src: string;
  offset: string;
  zIndex: number;
  isAssist: boolean;
}

interface BannerIdentityCard {
  slotIndex: number;
  displayName: string;
  fallbackLabel: string;
  teamName: string;
  flagUrl: string | null;
  countryCode: string;
  showBracketBadge: boolean;
  hasData: boolean;
}

interface BannerSideView {
  side: Side;
  duoActive: boolean;
  identityCards: BannerIdentityCard[];
  portraitSlots: BannerPortraitSlot[];
  bracketStatus: 'W' | 'L' | '';
  score: number;
  progress: SideMatchProgress;
}

const scoreboardStore = useScoreboardStore();
const playersStore = usePlayersStore();
const packRegistry = usePacksStore();
const bracketStore = useBracketStore();
const ux = useDashboardUi();
const demoAssets = useTourDemoAssets();

const isTourDemo = computed(() => {
  if (ux.activeTourId.value !== 'dashboard') return false;
  const sb = scoreboardStore.scoreboard;
  return (
    !sb.leftPlayerId &&
    !sb.rightPlayerId &&
    !sb.leftNameOverride &&
    !sb.rightNameOverride &&
    sb.leftScore === 0 &&
    sb.rightScore === 0
  );
});

const {
  charactersPerSide,
  supportsDuo,
  hasAssists,
  characterOptionsMap,
  leftCharacterImage,
  rightCharacterImage,
  leftCharacterInput,
  rightCharacterInput,
  leftAssistImage,
  rightAssistImage,
  getSlotImage,
} = inject(CHARACTER_GAME_KEY)!;

const heroLoadError = ref(false);
const logoLoadError = ref(false);
const portraitLoadErrors = ref<Record<string, boolean>>({});
const scoreAnim = ref<Record<Side, ScoreAnim>>({ left: '', right: '' });
const scoreAnimTimers: Record<Side, ReturnType<typeof setTimeout> | undefined> = {
  left: undefined,
  right: undefined,
};

const getPortraitErrorKey = (side: Side, slotIndex: number, src: string) =>
  `${side}:${slotIndex}:${src}`;

const markPortraitError = (side: Side, slotIndex: number, src: string) => {
  portraitLoadErrors.value[getPortraitErrorKey(side, slotIndex, src)] = true;
};

const activePack = computed(() =>
  findPackByGameName(scoreboardStore.scoreboard.game, packRegistry.registry?.packs),
);

const isActivePackInstalled = computed(() =>
  Boolean(activePack.value && packRegistry.installedPackIds.includes(activePack.value.id)),
);

watch(
  () => activePack.value?.id,
  () => {
    heroLoadError.value = false;
    logoLoadError.value = false;
    portraitLoadErrors.value = {};
  },
);

watch(isTourDemo, () => {
  heroLoadError.value = false;
  logoLoadError.value = false;
  portraitLoadErrors.value = {};
});

const heroUrl = computed(() => {
  if (isTourDemo.value && !heroLoadError.value) return demoAssets.heroUrl.value;
  return isActivePackInstalled.value && activePack.value && !heroLoadError.value
    ? packRegistry.getLocalHeroUrl(activePack.value.id)
    : '';
});

const logoUrl = computed(() => {
  if (isTourDemo.value && !logoLoadError.value) return demoAssets.logoUrl.value;
  return isActivePackInstalled.value && activePack.value && !logoLoadError.value
    ? packRegistry.getLocalLogoUrl(activePack.value.id)
    : '';
});

const palette = computed(() =>
  getBannerPalette(scoreboardStore.scoreboard.game, packRegistry.registry?.packs),
);

const bannerStyle = computed(() => ({
  '--banner-accent-left': palette.value.start,
  '--banner-accent-right': palette.value.end,
}));

const showFormatPips = computed(
  () =>
    isTourDemo.value ||
    bracketStore.attached.provider !== null ||
    bracketStore.activeMatch !== null ||
    bracketStore.matchFormatPreference !== 'auto',
);

const roundLabel = computed(() =>
  isTourDemo.value ? TOUR_DEMO_SCOREBOARD.round : scoreboardStore.scoreboard.round.trim(),
);

const formatLabel = computed(() => {
  if (!showFormatPips.value) return '';
  if (isTourDemo.value) return `Bo${TOUR_DEMO_SCOREBOARD.bestOf}`;
  const fmt = bracketStore.activeMatchFormat;
  return fmt.targetWins >= 5
    ? t('matchFormatFtLabel', { wins: fmt.targetWins })
    : `Bo${fmt.bestOf}`;
});

const showMatchMeta = computed(() =>
  Boolean(roundLabel.value || formatLabel.value || logoUrl.value),
);

const triggerScoreAnim = (side: Side, direction: 'up' | 'down') => {
  const nextClass: ScoreAnim = direction === 'up' ? 'is-score-up' : 'is-score-down';
  scoreAnim.value[side] = '';
  if (scoreAnimTimers[side]) {
    clearTimeout(scoreAnimTimers[side]);
  }
  void nextTick(() => {
    scoreAnim.value[side] = nextClass;
    scoreAnimTimers[side] = setTimeout(() => {
      scoreAnim.value[side] = '';
    }, 420);
  });
};

watch(
  () => scoreboardStore.scoreboard.leftScore,
  (next, prev) => {
    if (prev !== undefined && next !== prev) {
      triggerScoreAnim('left', next > prev ? 'up' : 'down');
    }
  },
);

watch(
  () => scoreboardStore.scoreboard.rightScore,
  (next, prev) => {
    if (prev !== undefined && next !== prev) {
      triggerScoreAnim('right', next > prev ? 'up' : 'down');
    }
  },
);

onBeforeUnmount(() => {
  if (scoreAnimTimers.left) clearTimeout(scoreAnimTimers.left);
  if (scoreAnimTimers.right) clearTimeout(scoreAnimTimers.right);
});

const getPortraitOffsets = (count: number): string[] => {
  if (count <= 1) return ['0%'];
  if (count === 2) return ['0%', '42%'];
  if (count === 3) return ['0%', '26%', '52%'];
  if (count === 4) return ['0%', '18%', '36%', '54%'];
  return Array.from({ length: count }, (_, idx) => `${Math.round((idx / (count - 1)) * 54)}%`);
};

const buildSideData = (side: Side): BannerSideView => {
  const isLeft = side === 'left';
  if (isTourDemo.value) {
    const displayName = isLeft ? TOUR_DEMO_SCOREBOARD.leftPlayer : TOUR_DEMO_SCOREBOARD.rightPlayer;
    const teamName = isLeft ? TOUR_DEMO_SCOREBOARD.leftTeam : TOUR_DEMO_SCOREBOARD.rightTeam;
    const countryCode = isLeft
      ? TOUR_DEMO_SCOREBOARD.leftCountry
      : TOUR_DEMO_SCOREBOARD.rightCountry;
    const score = isLeft ? TOUR_DEMO_SCOREBOARD.leftScore : TOUR_DEMO_SCOREBOARD.rightScore;
    const opponentScore = isLeft ? TOUR_DEMO_SCOREBOARD.rightScore : TOUR_DEMO_SCOREBOARD.leftScore;
    const bracketStatus = isLeft
      ? TOUR_DEMO_SCOREBOARD.leftBracketStatus
      : TOUR_DEMO_SCOREBOARD.rightBracketStatus;
    const rawDemoCharImage = isLeft
      ? demoAssets.leftCharacterImage.value
      : demoAssets.rightCharacterImage.value;
    const demoCharImage =
      rawDemoCharImage && !portraitLoadErrors.value[getPortraitErrorKey(side, 0, rawDemoCharImage)]
        ? rawDemoCharImage
        : '';
    const fallbackLabel = t(isLeft ? 'scoreboardLeft' : 'scoreboardRight');
    const flagUrl = getFlagSvgUrl(countryCode);
    return {
      side,
      duoActive: false,
      identityCards: [
        {
          slotIndex: 0,
          displayName,
          fallbackLabel,
          teamName,
          flagUrl,
          countryCode,
          showBracketBadge: true,
          hasData: true,
        },
      ] satisfies BannerIdentityCard[],
      portraitSlots: demoCharImage
        ? [{ slotIndex: 0, src: demoCharImage, offset: '0%', zIndex: 10, isAssist: false }]
        : [],
      bracketStatus,
      score,
      progress: getSideMatchProgress(score, opponentScore, TOUR_DEMO_SCOREBOARD.targetWins),
    };
  }

  const sb = scoreboardStore.scoreboard;
  const playerId = isLeft ? sb.leftPlayerId : sb.rightPlayerId;
  const player = playersStore.players[playerId];
  const nameOverride = isLeft ? sb.leftNameOverride : sb.rightNameOverride;
  const teamOverride = isLeft ? sb.leftTeamOverride : sb.rightTeamOverride;
  const countryOverride = isLeft ? sb.leftCountryOverride : sb.rightCountryOverride;
  const leftDuoActive = supportsDuo.value && sb.leftDuoEnabled;
  const duoActive = supportsDuo.value && (isLeft ? sb.leftDuoEnabled : sb.rightDuoEnabled);
  const partnerIdentity = duoActive
    ? resolveSidePartnerIdentity(isLeft ? sb.leftPartner : sb.rightPartner, playersStore.players)
    : { name: '', team: '', country: '' };
  const partnerDisplayName = partnerIdentity.name;
  const partnerTeamName = partnerIdentity.team;
  const partnerCountryCode = partnerIdentity.country;
  const partnerFlagUrl = partnerCountryCode ? getFlagSvgUrl(partnerCountryCode) : null;

  const characterSlug = isLeft ? sb.leftCharacter : sb.rightCharacter;
  const characterInput = isLeft ? leftCharacterInput.value : rightCharacterInput.value;

  const rawPortraits: Array<{ slotIndex: number; src: string; isAssist: boolean }> = [];
  const totalSlots = Math.max(1, charactersPerSide.value);
  for (let slotIndex = 0; slotIndex < totalSlots; slotIndex++) {
    const rawSrc =
      slotIndex === 0
        ? isLeft
          ? leftCharacterImage.value
          : rightCharacterImage.value
        : getSlotImage(side, slotIndex);
    if (rawSrc && !portraitLoadErrors.value[getPortraitErrorKey(side, slotIndex, rawSrc)]) {
      rawPortraits.push({ slotIndex, src: rawSrc, isAssist: false });
    }
  }

  if (hasAssists.value) {
    const assistSrc = isLeft ? leftAssistImage.value : rightAssistImage.value;
    if (assistSrc && !portraitLoadErrors.value[getPortraitErrorKey(side, totalSlots, assistSrc)]) {
      rawPortraits.push({ slotIndex: totalSlots, src: assistSrc, isAssist: true });
    }
  }

  const offsets = getPortraitOffsets(rawPortraits.length);
  const portraitSlots: BannerPortraitSlot[] = rawPortraits.map((entry, idx) => ({
    slotIndex: entry.slotIndex,
    src: entry.src,
    offset: offsets[idx] ?? '0%',
    zIndex: 10 - idx,
    isAssist: entry.isAssist,
  }));

  const rawBracketStatus = isLeft ? sb.leftBracketStatus : sb.rightBracketStatus;
  const bracketStatus =
    rawBracketStatus === 'W' || rawBracketStatus === 'L' ? rawBracketStatus : '';
  const score = isLeft ? sb.leftScore : sb.rightScore;
  const opponentScore = isLeft ? sb.rightScore : sb.leftScore;

  const displayName = nameOverride || player?.gamertag || '';
  const teamName = teamOverride || player?.team || '';
  const countryCode = getBannerCountryCode(countryOverride, player?.country);
  const flagUrl = countryCode ? getFlagSvgUrl(countryCode) : null;
  const characterOption = characterSlug ? characterOptionsMap.value.get(characterSlug) : undefined;
  const characterLabel = characterOption?.label || characterInput || '';

  const fallbackLabel = t(isLeft ? 'scoreboardLeft' : 'scoreboardRight');
  const headline = displayName || characterLabel || fallbackLabel;
  const { primary: primaryNumber, secondary: secondaryNumber } = getSidePlayerNumbers(
    side,
    leftDuoActive,
  );

  const targetWins = showFormatPips.value ? bracketStore.activeMatchFormat.targetWins : 0;
  const progress = getSideMatchProgress(score, opponentScore, targetWins);
  const hasData = Boolean(
    displayName ||
    partnerDisplayName ||
    teamName ||
    partnerTeamName ||
    characterLabel ||
    portraitSlots.length > 0 ||
    flagUrl ||
    partnerFlagUrl ||
    bracketStatus,
  );

  const identityCards: BannerIdentityCard[] = duoActive
    ? [
        {
          slotIndex: 0,
          displayName,
          fallbackLabel: t('scoreboardPlayerSlotLabel', { slot: String(primaryNumber) }),
          teamName,
          flagUrl,
          countryCode,
          showBracketBadge: true,
          hasData: Boolean(displayName || teamName || flagUrl || bracketStatus),
        },
        {
          slotIndex: 1,
          displayName: partnerDisplayName,
          fallbackLabel: t('scoreboardPlayerSlotLabel', { slot: String(secondaryNumber) }),
          teamName: partnerTeamName,
          flagUrl: partnerFlagUrl,
          countryCode: partnerCountryCode,
          showBracketBadge: false,
          hasData: Boolean(partnerDisplayName || partnerTeamName || partnerFlagUrl),
        },
      ]
    : [
        {
          slotIndex: 0,
          displayName: hasData ? headline : '',
          fallbackLabel,
          teamName,
          flagUrl,
          countryCode,
          showBracketBadge: true,
          hasData,
        },
      ];

  return {
    side,
    duoActive,
    identityCards,
    portraitSlots,
    bracketStatus,
    score,
    progress,
  };
};

const leftSide = computed(() => buildSideData('left'));
const rightSide = computed(() => buildSideData('right'));
const sides = computed(() => [leftSide.value, rightSide.value]);

const adjustSideScore = (side: Side, delta: -1 | 1) => {
  if (side === 'left') {
    if (delta > 0) scoreboardStore.incrementLeftScore();
    else scoreboardStore.decrementLeftScore();
    return;
  }
  if (delta > 0) scoreboardStore.incrementRightScore();
  else scoreboardStore.decrementRightScore();
};

const getStatusTooltip = (status: 'W' | 'L') =>
  status === 'W' ? t('bannerWinnersBadgeTooltip') : t('bannerLosersBadgeTooltip');
</script>

<template>
  <div class="scoreboard-banner" :style="bannerStyle">
    <div class="scoreboard-banner__surface glass-panel" aria-hidden="true">
      <img
        v-if="heroUrl"
        :src="heroUrl"
        alt=""
        decoding="async"
        class="scoreboard-banner__hero"
        @error="heroLoadError = true"
      />
      <div class="scoreboard-banner__scrim" />
      <div
        class="scoreboard-banner__aura scoreboard-banner__aura--left"
        :class="{
          'is-leading': leftSide.progress.isLeading,
          'is-match-point': leftSide.progress.isMatchPoint,
          'is-winner': leftSide.progress.isSetWon,
          'is-defeated': rightSide.progress.isSetWon,
        }"
      />
      <div
        class="scoreboard-banner__aura scoreboard-banner__aura--right"
        :class="{
          'is-leading': rightSide.progress.isLeading,
          'is-match-point': rightSide.progress.isMatchPoint,
          'is-winner': rightSide.progress.isSetWon,
          'is-defeated': leftSide.progress.isSetWon,
        }"
      />
      <div
        class="scoreboard-banner__spotlight scoreboard-banner__spotlight--left"
        :class="{
          'is-leading': leftSide.progress.isLeading,
          'is-match-point': leftSide.progress.isMatchPoint,
          'is-winner': leftSide.progress.isSetWon,
          'is-defeated': rightSide.progress.isSetWon,
        }"
      />
      <div
        class="scoreboard-banner__spotlight scoreboard-banner__spotlight--right"
        :class="{
          'is-leading': rightSide.progress.isLeading,
          'is-match-point': rightSide.progress.isMatchPoint,
          'is-winner': rightSide.progress.isSetWon,
          'is-defeated': leftSide.progress.isSetWon,
        }"
      />
      <div class="scoreboard-banner__floor-scrim" />
      <div
        class="scoreboard-banner__top-accent"
        :class="{
          'is-left-winner': leftSide.progress.isSetWon,
          'is-right-winner': rightSide.progress.isSetWon,
        }"
      />
      <div class="scoreboard-banner__vs-slash" />
    </div>

    <div
      v-for="item in sides"
      :key="item.side"
      class="scoreboard-banner__side"
      :class="[
        `scoreboard-banner__side--${item.side}`,
        {
          'scoreboard-banner__side--leading': item.progress.isLeading,
          'scoreboard-banner__side--match-point': item.progress.isMatchPoint,
          'scoreboard-banner__side--winner': item.progress.isSetWon,
        },
      ]"
    >
      <div class="scoreboard-banner__portrait-clip" aria-hidden="true">
        <div v-if="item.portraitSlots.length > 0" class="scoreboard-banner__portraits">
          <div
            v-for="slot in item.portraitSlots"
            :key="`slot-${item.side}-${slot.slotIndex}`"
            class="scoreboard-banner__portrait-anchor"
            :class="[
              `scoreboard-banner__portrait-anchor--${item.side}`,
              {
                'scoreboard-banner__portrait-anchor--secondary': slot.slotIndex > 0,
              },
            ]"
            :style="{
              '--slot-offset': slot.offset,
              zIndex: slot.zIndex,
            }"
          >
            <Transition :name="`portrait-${item.side}`" mode="out-in">
              <img
                :key="slot.src"
                :src="slot.src"
                class="scoreboard-banner__image"
                alt=""
                decoding="async"
                @error="markPortraitError(item.side, slot.slotIndex, slot.src)"
              />
            </Transition>
          </div>
        </div>
        <div v-else class="scoreboard-banner__image-wrap">
          <div
            class="scoreboard-banner__empty-art"
            :class="`scoreboard-banner__empty-art--${item.side}`"
          >
            <QIcon name="sports_martial_arts" class="scoreboard-banner__empty-icon" />
          </div>
        </div>
      </div>

      <div
        class="scoreboard-banner__side-floor"
        :class="{
          'scoreboard-banner__side-floor--strong': item.portraitSlots.length > 0 || item.duoActive,
        }"
        aria-hidden="true"
      />

      <div
        :class="
          item.duoActive
            ? ['scoreboard-banner__duo-info', `scoreboard-banner__duo-info--${item.side}`]
            : ['scoreboard-banner__info', `scoreboard-banner__info--${item.side}`]
        "
      >
        <div
          v-for="card in item.identityCards"
          :key="`card-${item.side}-${card.slotIndex}`"
          class="scoreboard-banner__identity-card"
          :class="[
            `scoreboard-banner__identity-card--${item.side}`,
            item.duoActive
              ? card.slotIndex === 0
                ? 'scoreboard-banner__duo-card--outer'
                : 'scoreboard-banner__duo-card--inner'
              : '',
          ]"
        >
          <div
            v-if="
              card.flagUrl ||
              card.teamName ||
              (card.showBracketBadge && item.bracketStatus) ||
              !card.hasData
            "
            class="scoreboard-banner__identity-meta"
          >
            <img
              v-if="card.flagUrl"
              :src="card.flagUrl"
              :alt="card.countryCode"
              class="scoreboard-banner__flag"
            />
            <span v-if="card.teamName" class="scoreboard-banner__team-pill">
              {{ card.teamName }}
            </span>
            <span v-if="!card.teamName && !card.hasData" class="scoreboard-banner__title">
              {{ card.fallbackLabel }}
            </span>
            <button
              v-if="card.showBracketBadge && item.bracketStatus"
              type="button"
              class="scoreboard-banner__bracket-badge"
              :class="item.bracketStatus === 'W' ? 'is-winners' : 'is-losers'"
              @click="scoreboardStore.setGrandFinalsAdvantage(item.side)"
            >
              {{ item.bracketStatus }}
              <QTooltip
                class="glass-tooltip"
                anchor="top middle"
                self="bottom middle"
                :offset="[0, 6]"
              >
                {{ getStatusTooltip(item.bracketStatus) }}
              </QTooltip>
            </button>
          </div>

          <div v-if="card.displayName" class="scoreboard-banner__name" :title="card.displayName">
            {{ card.displayName }}
          </div>
        </div>
      </div>
    </div>

    <div class="scoreboard-banner__center">
      <div v-if="showMatchMeta" class="scoreboard-banner__match-meta">
        <img
          v-if="logoUrl"
          :src="logoUrl"
          alt=""
          decoding="async"
          class="scoreboard-banner__game-logo"
          @error="logoLoadError = true"
        />
        <span v-if="roundLabel" class="scoreboard-banner__round-pill" :title="roundLabel">
          {{ roundLabel }}
        </span>
        <span v-if="formatLabel" class="scoreboard-banner__format-pill">
          {{ formatLabel }}
        </span>
      </div>

      <div class="scoreboard-banner__score-stage">
        <div class="scoreboard-banner__quick-col">
          <QBtn
            flat
            round
            dense
            size="xs"
            icon="add"
            class="banner-quick-btn banner-quick-btn--add banner-quick-btn--left"
            :disable="leftSide.score >= 99"
            :aria-label="t('tooltipIncreaseScore')"
            @click="adjustSideScore('left', 1)"
          >
            <QTooltip
              class="glass-tooltip"
              anchor="top middle"
              self="bottom middle"
              :offset="[0, 6]"
            >
              {{ t('tooltipIncreaseScore') }}
            </QTooltip>
          </QBtn>
          <QBtn
            flat
            round
            dense
            size="xs"
            icon="remove"
            color="grey-4"
            class="banner-quick-btn"
            :disable="leftSide.score <= 0"
            :aria-label="t('tooltipDecreaseScore')"
            @click="adjustSideScore('left', -1)"
          >
            <QTooltip
              class="glass-tooltip"
              anchor="bottom middle"
              self="top middle"
              :offset="[0, 6]"
            >
              {{ t('tooltipDecreaseScore') }}
            </QTooltip>
          </QBtn>
        </div>

        <div class="scoreboard-banner__score">
          <div class="scoreboard-banner__score-slot">
            <span
              v-if="leftSide.progress.isSetWon || leftSide.progress.isMatchPoint"
              class="scoreboard-banner__state-tag"
              :class="leftSide.progress.isSetWon ? 'is-won' : 'is-mp'"
            >
              {{ leftSide.progress.isSetWon ? t('bannerSetWon') : t('bannerMatchPoint') }}
            </span>
            <span
              :key="`left-${leftSide.score}`"
              class="score-value score-value--left"
              :class="[
                scoreAnim.left,
                {
                  'score-value--leading': leftSide.progress.isLeading,
                  'score-value--match-point': leftSide.progress.isMatchPoint,
                  'score-value--winner': leftSide.progress.isSetWon,
                },
              ]"
              >{{ leftSide.score }}</span
            >
          </div>

          <div class="scoreboard-banner__vs-badge" aria-hidden="true">
            <span>VS</span>
          </div>

          <div class="scoreboard-banner__score-slot">
            <span
              v-if="rightSide.progress.isSetWon || rightSide.progress.isMatchPoint"
              class="scoreboard-banner__state-tag"
              :class="rightSide.progress.isSetWon ? 'is-won' : 'is-mp'"
            >
              {{ rightSide.progress.isSetWon ? t('bannerSetWon') : t('bannerMatchPoint') }}
            </span>
            <span
              :key="`right-${rightSide.score}`"
              class="score-value score-value--right"
              :class="[
                scoreAnim.right,
                {
                  'score-value--leading': rightSide.progress.isLeading,
                  'score-value--match-point': rightSide.progress.isMatchPoint,
                  'score-value--winner': rightSide.progress.isSetWon,
                },
              ]"
              >{{ rightSide.score }}</span
            >
          </div>
        </div>

        <div class="scoreboard-banner__quick-col">
          <QBtn
            flat
            round
            dense
            size="xs"
            icon="add"
            class="banner-quick-btn banner-quick-btn--add banner-quick-btn--right"
            :disable="rightSide.score >= 99"
            :aria-label="t('tooltipIncreaseScore')"
            @click="adjustSideScore('right', 1)"
          >
            <QTooltip
              class="glass-tooltip"
              anchor="top middle"
              self="bottom middle"
              :offset="[0, 6]"
            >
              {{ t('tooltipIncreaseScore') }}
            </QTooltip>
          </QBtn>
          <QBtn
            flat
            round
            dense
            size="xs"
            icon="remove"
            color="grey-4"
            class="banner-quick-btn"
            :disable="rightSide.score <= 0"
            :aria-label="t('tooltipDecreaseScore')"
            @click="adjustSideScore('right', -1)"
          >
            <QTooltip
              class="glass-tooltip"
              anchor="bottom middle"
              self="top middle"
              :offset="[0, 6]"
            >
              {{ t('tooltipDecreaseScore') }}
            </QTooltip>
          </QBtn>
        </div>
      </div>

      <div
        v-if="showFormatPips"
        class="scoreboard-banner__pips-row"
        :class="{
          'scoreboard-banner__pips-row--medium': leftSide.progress.pips.length === 5,
          'scoreboard-banner__pips-row--dense': leftSide.progress.pips.length >= 7,
        }"
        aria-hidden="true"
      >
        <div class="scoreboard-banner__pips scoreboard-banner__pips--left">
          <span
            v-for="(filled, idx) in leftSide.progress.pips"
            :key="`lp-${idx}`"
            class="score-pip"
            :class="{
              'score-pip--filled score-pip--left': filled,
              'score-pip--mp score-pip--left':
                !filled && leftSide.progress.isMatchPoint && idx === leftSide.score,
              'score-pip--won': filled && leftSide.progress.isSetWon,
            }"
          />
        </div>
        <span class="scoreboard-banner__pips-divider" />
        <div class="scoreboard-banner__pips scoreboard-banner__pips--right">
          <span
            v-for="(filled, idx) in rightSide.progress.pips"
            :key="`rp-${idx}`"
            class="score-pip"
            :class="{
              'score-pip--filled score-pip--right': filled,
              'score-pip--mp score-pip--right':
                !filled && rightSide.progress.isMatchPoint && idx === rightSide.score,
              'score-pip--won': filled && rightSide.progress.isSetWon,
            }"
          />
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped lang="scss">
.scoreboard-banner {
  --banner-accent-left: #e66b3c;
  --banner-accent-right: #38bdf8;
  --banner-popout: clamp(28px, 3.6vh, 44px);

  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  align-items: stretch;
  height: clamp(256px, 31vh, 368px);
  margin-top: calc(var(--banner-popout) - 10px);
  position: relative;
  overflow: visible;
}

.scoreboard-banner__surface {
  position: absolute;
  inset: 0;
  pointer-events: none;
  z-index: 0;
  overflow: hidden;
  border-radius: 14px !important;
  transition: border-color 0.3s ease;

  &::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.08);
    pointer-events: none;
  }
}

.scoreboard-banner__hero {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
  object-position: center;
  opacity: 0.14;
  filter: blur(6px) saturate(1.25);
  transform: scale(1.08);
  transition: opacity 0.35s ease;
}

.scoreboard-banner__scrim {
  position: absolute;
  inset: 0;
  background:
    radial-gradient(
      ellipse 46% 95% at 50% 50%,
      rgba(10, 12, 18, 0.86) 0%,
      rgba(10, 12, 18, 0.38) 70%,
      rgba(10, 12, 18, 0.24) 100%
    ),
    linear-gradient(180deg, rgba(12, 13, 19, 0.2) 0%, rgba(8, 9, 14, 0.72) 100%);
}

.scoreboard-banner__aura {
  position: absolute;
  inset: 0;
  pointer-events: none;
  opacity: 0.28;
  transition:
    opacity 0.35s ease,
    filter 0.35s ease;

  &.is-leading {
    opacity: 0.44;
  }

  &.is-match-point,
  &.is-winner {
    opacity: 0.56;
  }

  &.is-defeated {
    opacity: 0;
  }
}

.scoreboard-banner__aura--left {
  background: radial-gradient(
    ellipse 38% 105% at 12% 56%,
    var(--banner-accent-left) 0%,
    transparent 74%
  );

  &.is-winner {
    background: radial-gradient(ellipse 42% 105% at 14% 56%, #4caf50 0%, transparent 74%);
  }
}

.scoreboard-banner__aura--right {
  background: radial-gradient(
    ellipse 38% 105% at 88% 56%,
    var(--banner-accent-right) 0%,
    transparent 74%
  );

  &.is-winner {
    background: radial-gradient(ellipse 42% 105% at 86% 56%, #4caf50 0%, transparent 74%);
  }
}

.scoreboard-banner__spotlight {
  position: absolute;
  top: -12%;
  bottom: 0;
  width: 34%;
  pointer-events: none;
  opacity: 0.2;
  transition: opacity 0.35s ease;

  &.is-leading {
    opacity: 0.34;
  }

  &.is-match-point {
    opacity: 0.42;
  }

  &.is-winner {
    opacity: 0.46;
  }

  &.is-defeated {
    opacity: 0;
  }
}

.scoreboard-banner__spotlight--left {
  left: -4%;
  background: radial-gradient(
    ellipse 62% 76% at 32% 30%,
    color-mix(in srgb, var(--banner-accent-left) 72%, #fff 28%) 0%,
    transparent 74%
  );

  &.is-winner {
    background: radial-gradient(
      ellipse 62% 76% at 32% 30%,
      rgba(76, 175, 80, 0.85) 0%,
      transparent 74%
    );
  }
}

.scoreboard-banner__spotlight--right {
  right: -4%;
  background: radial-gradient(
    ellipse 62% 76% at 68% 30%,
    color-mix(in srgb, var(--banner-accent-right) 72%, #fff 28%) 0%,
    transparent 74%
  );

  &.is-winner {
    background: radial-gradient(
      ellipse 62% 76% at 68% 30%,
      rgba(76, 175, 80, 0.85) 0%,
      transparent 74%
    );
  }
}

.scoreboard-banner__floor-scrim {
  position: absolute;
  inset: auto 0 0 0;
  height: 56%;
  pointer-events: none;
  background: linear-gradient(
    180deg,
    transparent 0%,
    rgba(9, 10, 16, 0.38) 54%,
    rgba(7, 8, 13, 0.84) 100%
  );
}

.scoreboard-banner__top-accent {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 2px;
  background: linear-gradient(
    90deg,
    var(--banner-accent-left) 0%,
    rgba(255, 255, 255, 0.22) 50%,
    var(--banner-accent-right) 100%
  );
  opacity: 0.88;

  &.is-left-winner {
    background: linear-gradient(90deg, #4caf50 0%, rgba(255, 255, 255, 0.2) 50%, transparent 100%);
  }

  &.is-right-winner {
    background: linear-gradient(90deg, transparent 0%, rgba(255, 255, 255, 0.2) 50%, #4caf50 100%);
  }
}

.scoreboard-banner__vs-slash {
  position: absolute;
  top: -15%;
  bottom: -15%;
  left: 50%;
  width: 1px;
  transform: translateX(-50%) rotate(12deg);
  background: linear-gradient(
    180deg,
    transparent 0%,
    rgba(255, 255, 255, 0.14) 35%,
    rgba(255, 255, 255, 0.14) 65%,
    transparent 100%
  );
}

.scoreboard-banner__side {
  display: flex;
  position: relative;
  overflow: visible;
  z-index: 2;
  min-width: 0;
  container-type: inline-size;
}

.scoreboard-banner__side--left {
  justify-content: flex-start;
  order: 1;
}

.scoreboard-banner__side--right {
  justify-content: flex-end;
  order: 3;
}

.scoreboard-banner__portrait-clip {
  position: absolute;
  inset: 0;
  pointer-events: none;
  z-index: 1;
}

.scoreboard-banner__side--left .scoreboard-banner__portrait-clip {
  clip-path: inset(-120px -32px 0 0 round 0 0 0 14px);
}

.scoreboard-banner__side--right .scoreboard-banner__portrait-clip {
  clip-path: inset(-120px 0 0 -32px round 0 0 14px 0);
}

.scoreboard-banner__image-wrap {
  position: absolute;
  top: calc(var(--banner-popout) * -1);
  bottom: 0;
  width: clamp(220px, 64%, 400px);
  pointer-events: none;
}

.scoreboard-banner__side--left .scoreboard-banner__image-wrap {
  left: 0;
}

.scoreboard-banner__side--right .scoreboard-banner__image-wrap {
  right: 0;
}

.scoreboard-banner__portraits {
  position: absolute;
  top: calc(var(--banner-popout) * -1);
  bottom: 0;
  left: 0;
  right: 0;
  pointer-events: none;
  overflow: visible;
}

.scoreboard-banner__portrait-anchor {
  position: absolute;
  top: 0;
  bottom: 0;
  width: clamp(220px, 64%, 400px);
  overflow: visible;
  pointer-events: none;
}

.scoreboard-banner__portrait-anchor--left {
  left: var(--slot-offset, 0%);
}

.scoreboard-banner__portrait-anchor--right {
  right: var(--slot-offset, 0%);
}

.scoreboard-banner__portrait-anchor--secondary .scoreboard-banner__image {
  opacity: 0.94;
}

.scoreboard-banner__image {
  position: relative;
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
  object-position: top center;
  transform: scale(1.04);
  transform-origin: top center;
  filter: drop-shadow(0 12px 20px rgba(0, 0, 0, 0.56));
  transition: transform 0.32s cubic-bezier(0.22, 1, 0.36, 1);
}

.scoreboard-banner__side--leading .scoreboard-banner__image,
.scoreboard-banner__side--match-point .scoreboard-banner__image,
.scoreboard-banner__side--winner .scoreboard-banner__image {
  transform: scale(1.06);
}

.scoreboard-banner__side:hover .scoreboard-banner__image {
  transform: translateY(-4px) scale(1.07);
}

.scoreboard-banner__side-floor {
  position: absolute;
  inset: auto 0 0 0;
  height: 40%;
  pointer-events: none;
  z-index: 2;
  background: linear-gradient(
    180deg,
    transparent 0%,
    rgba(10, 11, 17, 0.3) 56%,
    rgba(10, 11, 17, 0.78) 100%
  );

  &--strong {
    height: 54%;
    background: linear-gradient(
      180deg,
      transparent 0%,
      rgba(9, 10, 16, 0.5) 46%,
      rgba(7, 8, 13, 0.9) 100%
    );
  }
}

.scoreboard-banner__side--left .scoreboard-banner__side-floor {
  border-bottom-left-radius: 14px;
}

.scoreboard-banner__side--right .scoreboard-banner__side-floor {
  border-bottom-right-radius: 14px;
}

.scoreboard-banner__empty-art {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  padding: var(--banner-popout) 28px 0 28px;
}

.scoreboard-banner__empty-art--left {
  justify-content: flex-start;
}

.scoreboard-banner__empty-art--right {
  justify-content: flex-end;
}

.scoreboard-banner__empty-icon {
  font-size: clamp(3.6rem, 5.4vw, 5.6rem);
  color: rgba(255, 255, 255, 0.08);
}

.scoreboard-banner__duo-info {
  position: relative;
  z-index: 3;
  width: 100%;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  align-items: end;
  gap: 20px;
  padding: 24px 20px 24px 24px;
  min-width: 0;
  text-shadow: 0 2px 12px rgba(0, 0, 0, 0.92);
}

.scoreboard-banner__duo-info--right {
  padding: 24px 24px 24px 20px;
}

.scoreboard-banner__identity-card {
  display: flex;
  flex-direction: column;
  justify-content: flex-end;
  gap: 6px;
  width: 100%;
  min-width: 0;
  max-width: 100%;
}

.scoreboard-banner__identity-card--left {
  text-align: left;
  align-items: flex-start;
}

.scoreboard-banner__identity-card--right {
  text-align: right;
  align-items: flex-end;

  .scoreboard-banner__identity-meta {
    flex-direction: row-reverse;
  }
}

.scoreboard-banner__duo-info--right .scoreboard-banner__duo-card--outer {
  order: 2;
}

.scoreboard-banner__duo-info--right .scoreboard-banner__duo-card--inner {
  order: 1;
}

.scoreboard-banner__info {
  display: flex;
  flex-direction: column;
  justify-content: flex-end;
  width: 100%;
  padding: 24px 24px 26px 24px;
  z-index: 3;
  min-width: 0;
  max-width: 100%;
  text-shadow: 0 2px 12px rgba(0, 0, 0, 0.92);
  transition: padding 0.25s ease;
}

.scoreboard-banner__identity-meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 7px;
  min-width: 0;
}

.scoreboard-banner__flag {
  width: 22px;
  height: 16px;
  border-radius: 3px;
  object-fit: cover;
  border: 1px solid rgba(255, 255, 255, 0.25);
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.55);
  flex-shrink: 0;
}

.scoreboard-banner__team-pill {
  display: inline-flex;
  align-items: center;
  padding: 2px 8px;
  border-radius: 5px;
  font-size: 0.72rem;
  font-weight: 700;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: rgba(255, 255, 255, 0.92);
  background: rgba(14, 16, 22, 0.8);
  border: 1px solid rgba(255, 255, 255, 0.16);
  max-width: 180px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.scoreboard-banner__title {
  font-size: clamp(0.85rem, 1.25vw, 1.15rem);
  font-weight: 500;
  color: var(--text-muted);
  letter-spacing: 0.08em;
  text-transform: uppercase;
}

.scoreboard-banner__bracket-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 22px;
  height: 20px;
  padding: 0 6px;
  border-radius: 5px;
  font-size: 0.68rem;
  font-weight: 800;
  letter-spacing: 0.05em;
  cursor: pointer;
  border: 1px solid transparent;
  transition:
    transform 0.15s ease,
    filter 0.15s ease;

  &:hover {
    transform: translateY(-1px);
    filter: brightness(1.12);
  }

  &.is-winners {
    background: rgba(76, 175, 80, 0.22);
    color: #81c784;
    border-color: rgba(76, 175, 80, 0.5);
  }

  &.is-losers {
    background: rgba(255, 193, 7, 0.18);
    color: #ffd54f;
    border-color: rgba(255, 193, 7, 0.45);
  }
}

.scoreboard-banner__name {
  font-size: clamp(1.45rem, 2.45vw, 2.5rem);
  font-weight: 900;
  color: #fff;
  line-height: 1.06;
  letter-spacing: -0.015em;
  max-width: 100%;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  text-shadow:
    0 2px 10px rgba(0, 0, 0, 0.95),
    0 0 24px rgba(0, 0, 0, 0.65);
}

.scoreboard-banner__center {
  order: 2;
  display: grid;
  grid-template-rows: 1fr auto 1fr;
  justify-items: center;
  z-index: 3;
  padding: 14px 20px 16px;
  min-width: 0;
}

.scoreboard-banner__match-meta {
  grid-row: 1;
  align-self: start;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  max-width: 100%;
  padding: 4px 10px;
  border-radius: 999px;
  background: rgba(10, 12, 18, 0.72);
  border: 1px solid rgba(255, 255, 255, 0.1);
}

.scoreboard-banner__game-logo {
  height: 18px;
  width: auto;
  max-width: 90px;
  object-fit: contain;
  filter: drop-shadow(0 1px 4px rgba(0, 0, 0, 0.7));
  opacity: 0.94;
}

.scoreboard-banner__round-pill,
.scoreboard-banner__format-pill {
  display: inline-flex;
  align-items: center;
  padding: 2px 9px;
  border-radius: 999px;
  font-size: 0.7rem;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}

.scoreboard-banner__round-pill {
  background: rgba(255, 255, 255, 0.08);
  border: 1px solid rgba(255, 255, 255, 0.14);
  color: rgba(255, 255, 255, 0.92);
  max-width: 180px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.scoreboard-banner__format-pill {
  background: rgba(230, 107, 60, 0.18);
  border: 1px solid rgba(230, 107, 60, 0.42);
  color: #ffb08e;
}

.scoreboard-banner__score-stage {
  grid-row: 2;
  align-self: center;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 12px;
}

.scoreboard-banner__quick-col {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 3px;
  border-radius: 999px;
  background: rgba(12, 14, 20, 0.62);
  border: 1px solid var(--border-subtle);
  opacity: 0.62;
  transition:
    opacity 0.2s ease,
    border-color 0.2s ease,
    background-color 0.2s ease;
}

.scoreboard-banner:hover .scoreboard-banner__quick-col,
.scoreboard-banner:focus-within .scoreboard-banner__quick-col {
  opacity: 1;
  border-color: rgba(255, 255, 255, 0.2);
  background: rgba(14, 16, 24, 0.78);
}

.banner-quick-btn {
  background: rgba(255, 255, 255, 0.04);

  &--left.banner-quick-btn--add {
    color: var(--banner-accent-left);
  }

  &--right.banner-quick-btn--add {
    color: var(--banner-accent-right);
  }
}

.scoreboard-banner__score {
  display: flex;
  align-items: center;
  gap: 20px;
}

.scoreboard-banner__score-slot {
  display: flex;
  flex-direction: column;
  align-items: center;
  position: relative;
}

.scoreboard-banner__state-tag {
  position: absolute;
  top: -16px;
  white-space: nowrap;
  padding: 1px 6px;
  border-radius: 4px;
  font-size: 0.6rem;
  font-weight: 800;
  letter-spacing: 0.07em;
  text-transform: uppercase;
  pointer-events: none;

  &.is-mp {
    background: rgba(255, 193, 7, 0.2);
    border: 1px solid rgba(255, 193, 7, 0.55);
    color: #ffe082;
    animation: mp-pulse 1.8s ease-in-out infinite;
  }

  &.is-won {
    background: rgba(76, 175, 80, 0.24);
    border: 1px solid rgba(76, 175, 80, 0.6);
    color: #a5d6a7;
  }
}

.score-value {
  font-variant-numeric: tabular-nums;
  font-size: clamp(5.2rem, 8vw, 9.2rem);
  font-weight: 900;
  line-height: 0.94;
  color: rgba(255, 255, 255, 0.94);
  text-shadow: 0 6px 28px rgba(0, 0, 0, 0.78);
  transition:
    color 0.25s ease,
    text-shadow 0.25s ease,
    transform 0.2s ease;
  user-select: none;
}

.score-value--left.score-value--leading,
.score-value--left.score-value--match-point {
  color: #fff;
  text-shadow:
    0 4px 24px rgba(0, 0, 0, 0.8),
    0 0 30px color-mix(in srgb, var(--banner-accent-left) 58%, transparent);
}

.score-value--right.score-value--leading,
.score-value--right.score-value--match-point {
  color: #fff;
  text-shadow:
    0 4px 24px rgba(0, 0, 0, 0.8),
    0 0 30px color-mix(in srgb, var(--banner-accent-right) 58%, transparent);
}

.score-value--winner {
  color: #fff;
  text-shadow:
    0 4px 24px rgba(0, 0, 0, 0.8),
    0 0 34px rgba(76, 175, 80, 0.68);
}

.score-value.is-score-up {
  animation: score-flash-up 0.42s cubic-bezier(0.22, 1, 0.36, 1);
}

.score-value.is-score-down {
  animation: score-flash-down 0.32s ease-out;
}

.scoreboard-banner__vs-badge {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  border-radius: 9px;
  transform: rotate(45deg);
  background: rgba(16, 18, 26, 0.9);
  border: 1px solid rgba(255, 255, 255, 0.22);
  box-shadow:
    0 6px 18px rgba(0, 0, 0, 0.52),
    inset 0 1px 0 rgba(255, 255, 255, 0.14);
  font-size: 0.74rem;
  font-weight: 900;
  letter-spacing: 0.08em;
  color: rgba(255, 255, 255, 0.86);
  flex-shrink: 0;

  span {
    transform: rotate(-45deg);
  }
}

.scoreboard-banner__pips-row {
  grid-row: 3;
  align-self: start;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 12px;
  margin-top: 14px;
}

.scoreboard-banner__pips {
  display: flex;
  align-items: center;
  gap: 6px;
}

.scoreboard-banner__pips--left {
  flex-direction: row-reverse;
}

.scoreboard-banner__pips-divider {
  width: 14px;
  height: 1px;
  background: rgba(255, 255, 255, 0.18);
}

.score-pip {
  width: 22px;
  height: 6px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.14);
  border: 1px solid rgba(255, 255, 255, 0.14);
  transition:
    background-color 0.22s ease,
    box-shadow 0.22s ease,
    transform 0.22s ease;
}

.scoreboard-banner__pips-row--medium .score-pip {
  width: 14px;
}

.scoreboard-banner__pips-row--dense {
  gap: 8px;

  .scoreboard-banner__pips {
    gap: 3px;
  }

  .score-pip {
    width: 9px;
  }
}

.score-pip--filled.score-pip--left {
  background: var(--banner-accent-left);
  border-color: rgba(255, 255, 255, 0.45);
  box-shadow: 0 0 10px var(--banner-accent-left);
}

.score-pip--filled.score-pip--right {
  background: var(--banner-accent-right);
  border-color: rgba(255, 255, 255, 0.45);
  box-shadow: 0 0 10px var(--banner-accent-right);
}

.score-pip--filled.score-pip--won {
  background: #4caf50;
  box-shadow: 0 0 12px rgba(76, 175, 80, 0.85);
}

.score-pip--mp.score-pip--left {
  border-color: var(--banner-accent-left);
  animation: mp-pip-pulse 1.6s ease-in-out infinite;
}

.score-pip--mp.score-pip--right {
  border-color: var(--banner-accent-right);
  animation: mp-pip-pulse 1.6s ease-in-out infinite;
}

.portrait-left-enter-active,
.portrait-left-leave-active,
.portrait-right-enter-active,
.portrait-right-leave-active {
  transition:
    opacity 0.26s ease,
    transform 0.3s cubic-bezier(0.22, 1, 0.36, 1);
}

.portrait-left-enter-from {
  opacity: 0;
  transform: translateY(12px) translateX(-18px) scale(0.98);
}

.portrait-left-leave-to {
  opacity: 0;
  transform: translateY(6px) translateX(-10px) scale(0.98);
}

.portrait-right-enter-from {
  opacity: 0;
  transform: translateY(12px) translateX(18px) scale(0.98);
}

.portrait-right-leave-to {
  opacity: 0;
  transform: translateY(6px) translateX(10px) scale(0.98);
}

@keyframes score-flash-up {
  0% {
    transform: scale(1);
    filter: brightness(1);
  }
  35% {
    transform: scale(1.18);
    filter: brightness(1.35);
  }
  100% {
    transform: scale(1);
    filter: brightness(1);
  }
}

@keyframes score-flash-down {
  0% {
    transform: scale(1);
    opacity: 1;
  }
  40% {
    transform: scale(0.9);
    opacity: 0.65;
  }
  100% {
    transform: scale(1);
    opacity: 1;
  }
}

@keyframes mp-pulse {
  0%,
  100% {
    opacity: 0.82;
    transform: scale(1);
  }
  50% {
    opacity: 1;
    transform: scale(1.04);
  }
}

@keyframes mp-pip-pulse {
  0%,
  100% {
    opacity: 0.45;
    transform: scale(1);
  }
  50% {
    opacity: 1;
    transform: scale(1.08);
  }
}

@media (max-width: 768px) {
  .scoreboard-banner {
    --banner-popout: 18px;

    grid-template-columns: 1fr;
    height: auto;
    margin-top: 12px;
  }

  .scoreboard-banner__side {
    height: 172px;
  }

  .scoreboard-banner__side--left {
    order: 1;

    .scoreboard-banner__portrait-clip {
      clip-path: inset(-80px 0 0 0);
    }

    .scoreboard-banner__side-floor {
      border-bottom-left-radius: 0;
    }
  }

  .scoreboard-banner__center {
    order: 2;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 22px;
    padding: 16px 12px;
  }

  .scoreboard-banner__pips-row {
    margin-top: 0;
  }

  .scoreboard-banner__side--right {
    order: 3;

    .scoreboard-banner__portrait-clip {
      clip-path: inset(0 0 0 0 round 0 0 14px 14px);
    }

    .scoreboard-banner__side-floor {
      border-bottom-left-radius: 14px;
      border-bottom-right-radius: 14px;
    }

    .scoreboard-banner__image-wrap,
    .scoreboard-banner__portraits {
      top: 0;
    }

    .scoreboard-banner__empty-art {
      padding-top: 0;
    }
  }

  .scoreboard-banner__vs-slash {
    display: none;
  }
}

@media (prefers-reduced-motion: reduce) {
  .portrait-left-enter-active,
  .portrait-left-leave-active,
  .portrait-right-enter-active,
  .portrait-right-leave-active,
  .scoreboard-banner__surface,
  .scoreboard-banner__aura,
  .scoreboard-banner__spotlight,
  .scoreboard-banner__image,
  .scoreboard-banner__info,
  .score-value,
  .score-pip {
    transition: none;
    animation: none;
  }

  .scoreboard-banner__side:hover .scoreboard-banner__image {
    transform: scale(1.04);
  }
}
</style>
