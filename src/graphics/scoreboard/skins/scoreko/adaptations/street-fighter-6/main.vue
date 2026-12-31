<script setup lang="ts">
import { computed, ref } from 'vue';
import { useFitText, useScoreboardOverlay } from '@/graphics/shared';

const {
  scoreboard,
  leftName,
  rightName,
  leftTeam,
  rightTeam,
  leftFlagUrl,
  rightFlagUrl,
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

const roundWrapperRef = ref<HTMLElement | null>(null);
const roundTextRef = ref<HTMLElement | null>(null);
const leftNameWrapperRef = ref<HTMLElement | null>(null);
const leftNameTextRef = ref<HTMLElement | null>(null);
const rightNameWrapperRef = ref<HTMLElement | null>(null);
const rightNameTextRef = ref<HTMLElement | null>(null);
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
  leftName: {
    container: leftNameWrapperRef,
    text: leftNameTextRef,
    maxSize: 34,
    minSize: 14,
    watchSources: [leftTeam, leftName, leftFlagUrl],
  },
  rightName: {
    container: rightNameWrapperRef,
    text: rightNameTextRef,
    maxSize: 34,
    minSize: 14,
    watchSources: [rightTeam, rightName, rightFlagUrl],
  },
  leftScore: {
    container: leftScoreWrapperRef,
    text: leftScoreTextRef,
    maxSize: 36,
    minSize: 18,
    watchSources: [leftScore],
  },
  rightScore: {
    container: rightScoreWrapperRef,
    text: rightScoreTextRef,
    maxSize: 36,
    minSize: 18,
    watchSources: [rightScore],
  },
});

const fitRound = () => fit('round');
const fitLeftName = () => fit('leftName');
const fitRightName = () => fit('rightName');
const fitLeftScore = () => fit('leftScore');
const fitRightScore = () => fit('rightScore');
</script>

<template>
  <div class="scoreko-sf6-scoreboard">
    <div class="broadcast-bar">
      <div class="player-wing player-wing--left">
        <Transition name="flag-fade">
          <div
            v-if="leftFlagUrl"
            :key="`left-${scoreboard.leftCountryOverride}-${leftFlagUrl}`"
            class="flag-slot flag-slot--left"
          >
            <img class="flag-img" :src="leftFlagUrl" alt="" />
          </div>
        </Transition>

        <div ref="leftNameWrapperRef" class="name-slot name-slot--left">
          <div ref="leftNameTextRef" class="name-fit-box">
            <Transition
              name="text-swap"
              mode="out-in"
              @enter="fitLeftName"
              @after-enter="fitLeftName"
            >
              <span :key="`${scoreboard.leftPlayerId}-${leftTeam}-${leftName}`" class="name-line">
                <span v-if="leftTeam" class="team-tag">{{ leftTeam }}</span>
                <span class="player-tag">{{ leftName }}</span>
              </span>
            </Transition>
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

      <div class="center-bridge">
        <div class="center-accent" />
        <div class="center-rail" />

        <Transition name="tab-slide">
          <div
            v-if="leftBracketStatus"
            class="bracket-tab bracket-tab--left"
            :class="leftBracketStatus === 'W' ? 'bracket-tab--winners' : 'bracket-tab--losers'"
          >
            <span class="bracket-tab-label">{{ leftBracketLabel }}</span>
          </div>
        </Transition>

        <div class="round-plate">
          <div ref="roundWrapperRef" class="round-slot">
            <div ref="roundTextRef" class="round-fit-box">
              <Transition name="text-swap" mode="out-in" @enter="fitRound" @after-enter="fitRound">
                <span :key="roundText" class="round-text">{{ roundText }}</span>
              </Transition>
            </div>
          </div>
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

        <div ref="rightNameWrapperRef" class="name-slot name-slot--right">
          <div ref="rightNameTextRef" class="name-fit-box">
            <Transition
              name="text-swap"
              mode="out-in"
              @enter="fitRightName"
              @after-enter="fitRightName"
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

        <Transition name="flag-fade">
          <div
            v-if="rightFlagUrl"
            :key="`right-${scoreboard.rightCountryOverride}-${rightFlagUrl}`"
            class="flag-slot flag-slot--right"
          >
            <img class="flag-img" :src="rightFlagUrl" alt="" />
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

/* Sized for Street Fighter 6's 1920x1080 top HUD:
 * wings clear portraits and M/C badges (x=248..744, 1176..1672), cover title banners (y=12..53),
 * and hover 8px above lifebars (y=62) using the lifebar bevel ratio (~0.71).
 * The stepped center bridge clears round pips (x=764..823, 1097..1156) and timer (y=50). */
.scoreko-sf6-scoreboard {
  --sp-bg-dark: #10131b;
  --sp-bg-panel: #171c28;
  --sp-bg-score: #1e2433;
  --sp-primary: #e66b3c;
  --sp-secondary: #f4a261;
  --sp-winners: #34d399;
  --sp-losers: #ff6b6b;
  --sp-height: 54px;
  --sp-slant: 38px;
  --sp-wing-width: 496px;
  --sp-bridge-width: 432px;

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
  flex: 0 0 132px;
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
}

.flag-slot--left {
  margin-left: calc(var(--sp-slant) * -1);
  clip-path: polygon(0 0, calc(100% - var(--sp-slant)) 0, 100% 100%, var(--sp-slant) 100%);
}

.flag-slot--left::after {
  background: linear-gradient(
    55deg,
    rgba(16, 19, 27, 0.14) 24%,
    transparent 36%,
    transparent 58%,
    rgba(16, 19, 27, 0.62) 76%
  );
}

.flag-slot--right {
  margin-right: calc(var(--sp-slant) * -1);
  clip-path: polygon(var(--sp-slant) 0, 100% 0, calc(100% - var(--sp-slant)) 100%, 0 100%);
}

.flag-slot--right::after {
  background: linear-gradient(
    305deg,
    rgba(16, 19, 27, 0.14) 24%,
    transparent 36%,
    transparent 58%,
    rgba(16, 19, 27, 0.62) 76%
  );
}

.flag-img {
  width: 80%;
  height: 100%;
  object-fit: cover;
  object-position: center;
  transform: scaleX(1.26);
  display: block;
  filter: saturate(0.95) contrast(1.04);
}

.name-slot {
  flex: 1 1 0;
  min-width: 0;
  height: 40px;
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
  font-size: 34px;
  letter-spacing: 0.03em;
  line-height: 1;
}

.name-line {
  display: inline-flex;
  align-items: baseline;
  gap: 8px;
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
  flex: 0 0 60px;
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
  font-size: 36px;
  line-height: 1;
  text-align: center;
}

.center-bridge {
  width: var(--sp-bridge-width);
  height: 34px;
  position: relative;
  display: flex;
  align-items: flex-start;
  justify-content: center;
  flex-shrink: 0;
}

.center-accent {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 3px;
  z-index: 2;
  background: linear-gradient(
    90deg,
    var(--sp-primary) 0%,
    var(--sp-secondary) 50%,
    var(--sp-primary) 100%
  );
}

.center-rail {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 6px;
  z-index: 1;
  background: linear-gradient(180deg, #1b202e 0%, #0e1017 100%);
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  box-sizing: border-box;
}

.bracket-tab {
  position: absolute;
  top: 6px;
  width: 94px;
  height: 20px;
  z-index: 0;
  box-sizing: border-box;
  display: flex;
  align-items: center;
  justify-content: center;
  font-family: 'Gilroy', 'Rounded Mplus Bold', sans-serif;
  font-size: 10.5px;
  font-weight: 800;
  line-height: 1;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}

.bracket-tab--left {
  left: 0;
  padding-right: 12px;
  clip-path: polygon(0 0, calc(100% - 14px) 0, 100% 100%, 0 100%);
}

.bracket-tab--right {
  right: 0;
  padding-left: 12px;
  clip-path: polygon(14px 0, 100% 0, 100% 100%, 0 100%);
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

.round-plate {
  position: relative;
  z-index: 1;
  width: 254px;
  height: 34px;
  background: linear-gradient(180deg, #1b202e 0%, #0e1017 100%);
  border-bottom: 1px solid rgba(230, 107, 60, 0.35);
  box-sizing: border-box;
  padding: 3px 26px 0;
  display: flex;
  align-items: center;
  justify-content: center;
  clip-path: polygon(0 0, 100% 0, 100% 6px, calc(100% - 20px) 100%, 20px 100%, 0 6px);
}

.round-slot {
  width: 100%;
  height: 24px;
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
