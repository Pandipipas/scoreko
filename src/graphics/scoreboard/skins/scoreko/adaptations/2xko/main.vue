<script setup lang="ts">
import { computed, ref } from 'vue';
import { useFitText, useScoreboardOverlay } from '@/graphics/shared';

const {
  scoreboard,
  leftName,
  rightName,
  leftTeam,
  rightTeam,
  leftPartnerName,
  rightPartnerName,
  leftPartnerTeam,
  rightPartnerTeam,
  leftFlagUrl,
  rightFlagUrl,
  leftPartnerFlagUrl,
  rightPartnerFlagUrl,
  leftScore,
  rightScore,
  leftBracketStatus,
  rightBracketStatus,
  leftScoreChange,
  rightScoreChange,
  roundText,
} = useScoreboardOverlay();

const leftScorePulseClass = computed(() =>
  leftScoreChange.value ? `score-pulse--${leftScoreChange.value}` : '',
);
const rightScorePulseClass = computed(() =>
  rightScoreChange.value ? `score-pulse--${rightScoreChange.value}` : '',
);

const formatBracketLabel = (status: string) => {
  if (status === 'W') return 'WINNERS';
  if (status === 'L') return 'LOSERS';
  return status;
};

const leftBracketLabel = computed(() => formatBracketLabel(leftBracketStatus.value));
const rightBracketLabel = computed(() => formatBracketLabel(rightBracketStatus.value));

const leftIsDuo = computed(() => Boolean(leftPartnerName.value));
const rightIsDuo = computed(() => Boolean(rightPartnerName.value));

const leftDualFlags = computed(
  () =>
    leftIsDuo.value &&
    Boolean(leftFlagUrl.value) &&
    Boolean(leftPartnerFlagUrl.value) &&
    leftFlagUrl.value !== leftPartnerFlagUrl.value,
);
const rightDualFlags = computed(
  () =>
    rightIsDuo.value &&
    Boolean(rightFlagUrl.value) &&
    Boolean(rightPartnerFlagUrl.value) &&
    rightFlagUrl.value !== rightPartnerFlagUrl.value,
);

const leftSingleFlagUrl = computed(() =>
  leftDualFlags.value ? '' : leftFlagUrl.value || leftPartnerFlagUrl.value,
);
const rightSingleFlagUrl = computed(() =>
  rightDualFlags.value ? '' : rightFlagUrl.value || rightPartnerFlagUrl.value,
);

const leftHasFlag = computed(() => leftDualFlags.value || Boolean(leftSingleFlagUrl.value));
const rightHasFlag = computed(() => rightDualFlags.value || Boolean(rightSingleFlagUrl.value));

const roundWrapperRef = ref<HTMLElement | null>(null);
const roundTextRef = ref<HTMLElement | null>(null);
const leftSoloWrapperRef = ref<HTMLElement | null>(null);
const leftSoloTextRef = ref<HTMLElement | null>(null);
const leftDuoPrimaryWrapperRef = ref<HTMLElement | null>(null);
const leftDuoPrimaryTextRef = ref<HTMLElement | null>(null);
const leftDuoPartnerWrapperRef = ref<HTMLElement | null>(null);
const leftDuoPartnerTextRef = ref<HTMLElement | null>(null);
const rightSoloWrapperRef = ref<HTMLElement | null>(null);
const rightSoloTextRef = ref<HTMLElement | null>(null);
const rightDuoPrimaryWrapperRef = ref<HTMLElement | null>(null);
const rightDuoPrimaryTextRef = ref<HTMLElement | null>(null);
const rightDuoPartnerWrapperRef = ref<HTMLElement | null>(null);
const rightDuoPartnerTextRef = ref<HTMLElement | null>(null);
const leftScoreWrapperRef = ref<HTMLElement | null>(null);
const leftScoreTextRef = ref<HTMLElement | null>(null);
const rightScoreWrapperRef = ref<HTMLElement | null>(null);
const rightScoreTextRef = ref<HTMLElement | null>(null);

const { fit } = useFitText({
  round: {
    container: roundWrapperRef,
    text: roundTextRef,
    maxSize: 20,
    minSize: 11,
    watchSources: [roundText],
  },
  leftSolo: {
    container: leftSoloWrapperRef,
    text: leftSoloTextRef,
    maxSize: 32,
    minSize: 14,
    watchSources: [leftTeam, leftName, leftIsDuo, leftHasFlag],
  },
  leftDuoPrimary: {
    container: leftDuoPrimaryWrapperRef,
    text: leftDuoPrimaryTextRef,
    maxSize: 20,
    minSize: 12,
    watchSources: [leftTeam, leftName, leftIsDuo, leftHasFlag],
  },
  leftDuoPartner: {
    container: leftDuoPartnerWrapperRef,
    text: leftDuoPartnerTextRef,
    maxSize: 20,
    minSize: 12,
    watchSources: [leftPartnerTeam, leftPartnerName, leftIsDuo, leftHasFlag],
  },
  rightSolo: {
    container: rightSoloWrapperRef,
    text: rightSoloTextRef,
    maxSize: 32,
    minSize: 14,
    watchSources: [rightTeam, rightName, rightIsDuo, rightHasFlag],
  },
  rightDuoPrimary: {
    container: rightDuoPrimaryWrapperRef,
    text: rightDuoPrimaryTextRef,
    maxSize: 20,
    minSize: 12,
    watchSources: [rightTeam, rightName, rightIsDuo, rightHasFlag],
  },
  rightDuoPartner: {
    container: rightDuoPartnerWrapperRef,
    text: rightDuoPartnerTextRef,
    maxSize: 20,
    minSize: 12,
    watchSources: [rightPartnerTeam, rightPartnerName, rightIsDuo, rightHasFlag],
  },
  leftScore: {
    container: leftScoreWrapperRef,
    text: leftScoreTextRef,
    maxSize: 34,
    minSize: 18,
    watchSources: [leftScore],
  },
  rightScore: {
    container: rightScoreWrapperRef,
    text: rightScoreTextRef,
    maxSize: 34,
    minSize: 18,
    watchSources: [rightScore],
  },
});

const fitRound = () => fit('round');
const fitLeftSolo = () => fit('leftSolo');
const fitLeftDuoPrimary = () => fit('leftDuoPrimary');
const fitLeftDuoPartner = () => fit('leftDuoPartner');
const fitRightSolo = () => fit('rightSolo');
const fitRightDuoPrimary = () => fit('rightDuoPrimary');
const fitRightDuoPartner = () => fit('rightDuoPartner');
const fitLeftScore = () => fit('leftScore');
const fitRightScore = () => fit('rightScore');
</script>

<template>
  <div class="scoreko-2xko-scoreboard">
    <div class="broadcast-bar">
      <div class="wing-group wing-group--left">
        <div class="player-wing player-wing--left">
          <Transition name="flag-fade">
            <div
              v-if="leftHasFlag"
              :key="`left-${leftDualFlags}-${leftFlagUrl}-${leftPartnerFlagUrl}`"
              class="flag-slot flag-slot--left"
            >
              <div v-if="leftDualFlags" class="flag-split flag-split--left">
                <div class="flag-half flag-half--top">
                  <img class="flag-half-img" :src="leftFlagUrl" alt="" />
                </div>
                <div class="flag-half flag-half--bottom">
                  <img class="flag-half-img" :src="leftPartnerFlagUrl" alt="" />
                </div>
              </div>
              <img v-else class="flag-img" :src="leftSingleFlagUrl" alt="" />
            </div>
          </Transition>

          <div v-if="!leftIsDuo" ref="leftSoloWrapperRef" class="name-slot name-slot--left">
            <div ref="leftSoloTextRef" class="name-fit-box">
              <Transition
                name="text-swap"
                mode="out-in"
                @enter="fitLeftSolo"
                @after-enter="fitLeftSolo"
              >
                <span :key="`${scoreboard.leftPlayerId}-${leftTeam}-${leftName}`" class="name-line">
                  <span v-if="leftTeam" class="team-tag">{{ leftTeam }}</span>
                  <span class="player-tag">{{ leftName }}</span>
                </span>
              </Transition>
            </div>
          </div>

          <div v-else class="duo-stack duo-stack--left">
            <div ref="leftDuoPrimaryWrapperRef" class="duo-row duo-row--left">
              <div ref="leftDuoPrimaryTextRef" class="duo-fit-box">
                <Transition
                  name="text-swap"
                  mode="out-in"
                  @enter="fitLeftDuoPrimary"
                  @after-enter="fitLeftDuoPrimary"
                >
                  <span
                    :key="`${scoreboard.leftPlayerId}-${leftTeam}-${leftName}`"
                    class="name-line name-line--duo"
                  >
                    <span v-if="leftTeam" class="team-tag">{{ leftTeam }}</span>
                    <span class="player-tag">{{ leftName }}</span>
                  </span>
                </Transition>
              </div>
            </div>

            <div ref="leftDuoPartnerWrapperRef" class="duo-row duo-row--left">
              <div ref="leftDuoPartnerTextRef" class="duo-fit-box">
                <Transition
                  name="text-swap"
                  mode="out-in"
                  @enter="fitLeftDuoPartner"
                  @after-enter="fitLeftDuoPartner"
                >
                  <span
                    :key="`${scoreboard.leftPartner.playerId}-${leftPartnerTeam}-${leftPartnerName}`"
                    class="name-line name-line--duo"
                  >
                    <span v-if="leftPartnerTeam" class="team-tag">{{ leftPartnerTeam }}</span>
                    <span class="player-tag">{{ leftPartnerName }}</span>
                  </span>
                </Transition>
              </div>
            </div>
          </div>

          <div ref="leftScoreWrapperRef" class="score-cell score-cell--left">
            <div ref="leftScoreTextRef" class="score-value" :class="leftScorePulseClass">
              <Transition
                name="score-flip"
                mode="out-in"
                @enter="fitLeftScore"
                @after-enter="fitLeftScore"
              >
                <span :key="leftScore">{{ leftScore }}</span>
              </Transition>
            </div>
          </div>
        </div>

        <Transition name="tab-slide">
          <div
            v-if="leftBracketStatus"
            class="bracket-tab bracket-tab--left"
            :class="leftBracketStatus === 'W' ? 'bracket-tab--winners' : 'bracket-tab--losers'"
          >
            <span class="bracket-tab-label">{{ leftBracketLabel }}</span>
          </div>
        </Transition>
      </div>

      <div class="center-bridge">
        <div class="center-accent" />
        <div ref="roundWrapperRef" class="round-slot">
          <div ref="roundTextRef" class="round-fit-box">
            <Transition name="text-swap" mode="out-in" @enter="fitRound" @after-enter="fitRound">
              <span :key="roundText" class="round-text">{{ roundText }}</span>
            </Transition>
          </div>
        </div>
      </div>

      <div class="wing-group wing-group--right">
        <div class="player-wing player-wing--right">
          <div ref="rightScoreWrapperRef" class="score-cell score-cell--right">
            <div ref="rightScoreTextRef" class="score-value" :class="rightScorePulseClass">
              <Transition
                name="score-flip"
                mode="out-in"
                @enter="fitRightScore"
                @after-enter="fitRightScore"
              >
                <span :key="rightScore">{{ rightScore }}</span>
              </Transition>
            </div>
          </div>

          <div v-if="!rightIsDuo" ref="rightSoloWrapperRef" class="name-slot name-slot--right">
            <div ref="rightSoloTextRef" class="name-fit-box">
              <Transition
                name="text-swap"
                mode="out-in"
                @enter="fitRightSolo"
                @after-enter="fitRightSolo"
              >
                <span
                  :key="`${scoreboard.rightPlayerId}-${rightTeam}-${rightName}`"
                  class="name-line"
                >
                  <span v-if="rightTeam" class="team-tag">{{ rightTeam }}</span>
                  <span class="player-tag">{{ rightName }}</span>
                </span>
              </Transition>
            </div>
          </div>

          <div v-else class="duo-stack duo-stack--right">
            <div ref="rightDuoPrimaryWrapperRef" class="duo-row duo-row--right">
              <div ref="rightDuoPrimaryTextRef" class="duo-fit-box">
                <Transition
                  name="text-swap"
                  mode="out-in"
                  @enter="fitRightDuoPrimary"
                  @after-enter="fitRightDuoPrimary"
                >
                  <span
                    :key="`${scoreboard.rightPlayerId}-${rightTeam}-${rightName}`"
                    class="name-line name-line--duo"
                  >
                    <span v-if="rightTeam" class="team-tag">{{ rightTeam }}</span>
                    <span class="player-tag">{{ rightName }}</span>
                  </span>
                </Transition>
              </div>
            </div>

            <div ref="rightDuoPartnerWrapperRef" class="duo-row duo-row--right">
              <div ref="rightDuoPartnerTextRef" class="duo-fit-box">
                <Transition
                  name="text-swap"
                  mode="out-in"
                  @enter="fitRightDuoPartner"
                  @after-enter="fitRightDuoPartner"
                >
                  <span
                    :key="`${scoreboard.rightPartner.playerId}-${rightPartnerTeam}-${rightPartnerName}`"
                    class="name-line name-line--duo"
                  >
                    <span v-if="rightPartnerTeam" class="team-tag">{{ rightPartnerTeam }}</span>
                    <span class="player-tag">{{ rightPartnerName }}</span>
                  </span>
                </Transition>
              </div>
            </div>
          </div>

          <Transition name="flag-fade">
            <div
              v-if="rightHasFlag"
              :key="`right-${rightDualFlags}-${rightFlagUrl}-${rightPartnerFlagUrl}`"
              class="flag-slot flag-slot--right"
            >
              <div v-if="rightDualFlags" class="flag-split flag-split--right">
                <div class="flag-half flag-half--top">
                  <img class="flag-half-img" :src="rightFlagUrl" alt="" />
                </div>
                <div class="flag-half flag-half--bottom">
                  <img class="flag-half-img" :src="rightPartnerFlagUrl" alt="" />
                </div>
              </div>
              <img v-else class="flag-img" :src="rightSingleFlagUrl" alt="" />
            </div>
          </Transition>
        </div>

        <Transition name="tab-slide">
          <div
            v-if="rightBracketStatus"
            class="bracket-tab bracket-tab--right"
            :class="rightBracketStatus === 'W' ? 'bracket-tab--winners' : 'bracket-tab--losers'"
          >
            <span class="bracket-tab-label">{{ rightBracketLabel }}</span>
          </div>
        </Transition>
      </div>
    </div>
  </div>
</template>

<style scoped>
@import '../../../../../shared/fonts/bebas.css';
@import '../../../../../shared/fonts/gilroy.css';
@import '../../../../../shared/fonts/rounded-mplus.css';

/* Sized for 2XKO's 1920x1080 top HUD:
 * wings clear Fuse badges (x=436..854, 1066..1484) using 2XKO's ~13deg slant (11px over 48px)
 * and hover 9px above round pips (y=57), while the center bridge clears pips and timer (y=76). */
.scoreko-2xko-scoreboard {
  --sp-bg-dark: #10131b;
  --sp-bg-panel: #171c28;
  --sp-bg-score: #1e2433;
  --sp-primary: #e66b3c;
  --sp-secondary: #f4a261;
  --sp-winners: #34d399;
  --sp-losers: #ff6b6b;
  --sp-height: 48px;
  --sp-slant: 11px;
  --sp-wing-width: 418px;
  --sp-bridge-width: 212px;

  position: fixed;
  top: 0;
  left: 50%;
  transform: translateX(-50%);
  pointer-events: none;
  user-select: none;
}

.broadcast-bar {
  display: flex;
  align-items: flex-start;
  filter: drop-shadow(0 10px 24px rgba(0, 0, 0, 0.65));
}

.wing-group {
  position: relative;
  flex-shrink: 0;
}

.player-wing {
  display: flex;
  align-items: center;
  width: var(--sp-wing-width);
  height: var(--sp-height);
  background: linear-gradient(180deg, var(--sp-bg-panel) 0%, var(--sp-bg-dark) 100%);
  border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  position: relative;
  overflow: hidden;
  box-sizing: border-box;
}

.player-wing--left {
  clip-path: polygon(0 0, 100% 0, 100% 100%, var(--sp-slant) 100%);
  padding-left: var(--sp-slant);
}

.player-wing--right {
  clip-path: polygon(0 0, 100% 0, calc(100% - var(--sp-slant)) 100%, 0 100%);
  padding-right: var(--sp-slant);
}

.flag-slot {
  flex: 0 0 76px;
  height: 100%;
  overflow: hidden;
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
}

.flag-slot::after {
  content: '';
  position: absolute;
  inset: 0;
  pointer-events: none;
  z-index: 2;
}

.flag-slot--left {
  margin-left: calc(var(--sp-slant) * -1);
  clip-path: polygon(0 0, calc(100% - var(--sp-slant)) 0, 100% 100%, var(--sp-slant) 100%);
}

.flag-slot--left::after {
  background: linear-gradient(
    77deg,
    rgba(16, 19, 27, 0.14) 8%,
    transparent 20%,
    transparent 74%,
    rgba(16, 19, 27, 0.64) 94%
  );
}

.flag-slot--right {
  margin-right: calc(var(--sp-slant) * -1);
  clip-path: polygon(var(--sp-slant) 0, 100% 0, calc(100% - var(--sp-slant)) 100%, 0 100%);
}

.flag-slot--right::after {
  background: linear-gradient(
    283deg,
    rgba(16, 19, 27, 0.14) 8%,
    transparent 20%,
    transparent 74%,
    rgba(16, 19, 27, 0.64) 94%
  );
}

.flag-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  object-position: center;
  display: block;
  filter: saturate(0.95) contrast(1.04);
}

.flag-split {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
}

.flag-half {
  position: relative;
  width: 100%;
  height: 50%;
  overflow: hidden;
  box-sizing: border-box;
}

.flag-half--top {
  border-bottom: 1px solid rgba(16, 19, 27, 0.92);
}

.flag-half-img {
  width: 71px;
  height: 100%;
  object-fit: cover;
  object-position: center;
  display: block;
  filter: saturate(0.95) contrast(1.04);
}

/* Shift each split flag along the 13deg slant so emblems stay centered in their trapezoid. */
.flag-split--left .flag-half--top .flag-half-img {
  margin-left: 0;
}

.flag-split--left .flag-half--bottom .flag-half-img {
  margin-left: 5px;
}

.flag-split--right .flag-half--top .flag-half-img {
  margin-left: 5px;
}

.flag-split--right .flag-half--bottom .flag-half-img {
  margin-left: 0;
}

.name-slot {
  flex: 1 1 0;
  min-width: 0;
  height: 38px;
  padding: 0 12px;
  display: flex;
  align-items: center;
  overflow: hidden;
}

.name-slot--left {
  justify-content: flex-start;
}

.name-slot--right {
  justify-content: flex-end;
}

.name-fit-box {
  display: inline-flex;
  align-items: baseline;
  max-width: 100%;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  font-family: 'Bebas Neue Bold', 'Rounded Mplus Bold', sans-serif;
  font-size: 32px;
  letter-spacing: 0.03em;
  line-height: 1;
}

.duo-stack {
  flex: 1 1 0;
  min-width: 0;
  height: 100%;
  padding: 3px 12px;
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 2px;
  box-sizing: border-box;
  overflow: hidden;
}

.duo-row {
  width: 100%;
  height: 20px;
  display: flex;
  align-items: center;
  overflow: hidden;
}

.duo-row--left {
  justify-content: flex-start;
}

.duo-row--right {
  justify-content: flex-end;
}

.duo-fit-box {
  display: inline-flex;
  align-items: baseline;
  max-width: 100%;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  font-family: 'Bebas Neue Bold', 'Rounded Mplus Bold', sans-serif;
  font-size: 20px;
  letter-spacing: 0.03em;
  line-height: 1;
}

.name-line {
  display: inline-flex;
  align-items: baseline;
  gap: 7px;
}

.name-line--duo {
  gap: 5px;
}

.team-tag {
  color: var(--sp-secondary);
  font-size: 0.82em;
  letter-spacing: 0.04em;
}

.player-tag {
  color: #ffffff;
}

.score-cell {
  flex: 0 0 54px;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  background: linear-gradient(180deg, var(--sp-bg-score) 0%, #141822 100%);
  position: relative;
  box-sizing: border-box;
}

.score-cell--left {
  border-left: 1px solid rgba(255, 255, 255, 0.08);
  border-right: 1px solid rgba(230, 107, 60, 0.35);
  box-shadow: inset 0 -3px 0 var(--sp-primary);
}

.score-cell--right {
  border-right: 1px solid rgba(255, 255, 255, 0.08);
  border-left: 1px solid rgba(230, 107, 60, 0.35);
  box-shadow: inset 0 -3px 0 var(--sp-primary);
}

.score-value {
  color: #ffffff;
  font-family: 'Gilroy', 'Rounded Mplus Bold', monospace;
  font-variant-numeric: tabular-nums;
  font-weight: 800;
  font-size: 34px;
  line-height: 1;
  text-align: center;
}

.bracket-tab {
  position: absolute;
  top: var(--sp-height);
  width: 100px;
  height: 18px;
  box-sizing: border-box;
  display: flex;
  align-items: center;
  justify-content: center;
  font-family: 'Gilroy', 'Rounded Mplus Bold', sans-serif;
  font-size: 10px;
  font-weight: 800;
  line-height: 1;
  letter-spacing: 0.1em;
  text-transform: uppercase;
}

/* Clear round pips (x=791..848, 1071..1129) by 9px and hover 6px above health bars (y=72). */
.bracket-tab--left {
  right: 72px;
  clip-path: polygon(0 0, calc(100% - 4px) 0, 100% 100%, 4px 100%);
}

.bracket-tab--right {
  left: 72px;
  clip-path: polygon(4px 0, 100% 0, calc(100% - 4px) 100%, 0 100%);
}

.bracket-tab--winners {
  color: var(--sp-winners);
  background: linear-gradient(180deg, rgba(16, 46, 40, 0.95) 0%, rgba(12, 30, 28, 0.96) 100%);
  box-shadow: inset 0 -2px 0 rgba(52, 211, 153, 0.85);
}

.bracket-tab--losers {
  color: var(--sp-losers);
  background: linear-gradient(180deg, rgba(52, 18, 24, 0.95) 0%, rgba(32, 12, 18, 0.96) 100%);
  box-shadow: inset 0 -2px 0 rgba(255, 107, 107, 0.85);
}

.bracket-tab-label {
  display: block;
  line-height: 1;
  text-box: trim-both cap alphabetic;
}

.center-bridge {
  width: var(--sp-bridge-width);
  height: 58px;
  background: linear-gradient(180deg, #1b202e 0%, #0e1017 100%);
  border-bottom: 1px solid rgba(230, 107, 60, 0.35);
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 3px 16px 4px;
  box-sizing: border-box;
  flex-shrink: 0;
  clip-path: polygon(
    0 0,
    100% 0,
    100% var(--sp-height),
    calc(100% - 10px) 100%,
    10px 100%,
    0 var(--sp-height)
  );
}

.center-accent {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 3px;
  background: linear-gradient(
    90deg,
    var(--sp-primary) 0%,
    var(--sp-secondary) 50%,
    var(--sp-primary) 100%
  );
}

.round-slot {
  width: 100%;
  height: 30px;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}

.round-fit-box {
  max-width: 100%;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  font-family: 'Bebas Neue Regular', 'Rounded Mplus Bold', sans-serif;
  font-size: 20px;
  letter-spacing: 0.1em;
  text-transform: uppercase;
  line-height: 1;
}

.round-text {
  color: rgba(255, 255, 255, 0.92);
}

.text-swap-enter-active,
.text-swap-leave-active {
  transition:
    opacity 180ms ease,
    transform 180ms ease;
}

.text-swap-enter-from,
.text-swap-leave-to {
  opacity: 0;
  transform: translateY(5px);
}

.score-flip-enter-active,
.score-flip-leave-active {
  transition:
    opacity 180ms ease,
    transform 180ms ease;
  display: inline-block;
}

.score-flip-enter-from {
  opacity: 0;
  transform: translateY(-8px) scale(0.94);
}

.score-flip-leave-to {
  opacity: 0;
  transform: translateY(8px) scale(0.94);
}

.score-pulse--up {
  animation: score-up 420ms ease;
}

.score-pulse--down {
  animation: score-down 420ms ease;
}

.flag-fade-enter-active,
.flag-fade-leave-active {
  transition: opacity 200ms ease;
}

.flag-fade-enter-from,
.flag-fade-leave-to {
  opacity: 0;
}

.tab-slide-enter-active,
.tab-slide-leave-active {
  transition:
    opacity 200ms ease,
    transform 200ms ease;
}

.tab-slide-enter-from,
.tab-slide-leave-to {
  opacity: 0;
  transform: translateY(-6px);
}

@keyframes score-up {
  0% {
    transform: scale(1);
    color: #ffffff;
  }
  45% {
    transform: scale(1.18);
    color: #f4a261;
  }
  100% {
    transform: scale(1);
    color: #ffffff;
  }
}

@keyframes score-down {
  0% {
    transform: scale(1);
    color: #ffffff;
  }
  45% {
    transform: scale(1.14);
    color: #ff8a80;
  }
  100% {
    transform: scale(1);
    color: #ffffff;
  }
}
</style>
