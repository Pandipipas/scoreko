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
  leftHasSharedTeam,
  rightHasSharedTeam,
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
    maxSize: 22,
    minSize: 12,
    watchSources: [roundText],
  },
  leftName: {
    container: leftNameWrapperRef,
    text: leftNameTextRef,
    maxSize: 34,
    minSize: 14,
    watchSources: [
      leftTeam,
      leftName,
      leftPartnerTeam,
      leftPartnerName,
      leftFlagUrl,
      leftBracketStatus,
    ],
  },
  rightName: {
    container: rightNameWrapperRef,
    text: rightNameTextRef,
    maxSize: 34,
    minSize: 14,
    watchSources: [
      rightTeam,
      rightName,
      rightPartnerTeam,
      rightPartnerName,
      rightFlagUrl,
      rightBracketStatus,
    ],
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
  <div class="scoreko-scoreboard">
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
              <span
                :key="`${scoreboard.leftPlayerId}-${leftTeam}-${leftName}-${leftPartnerTeam}-${leftPartnerName}`"
                class="name-line"
              >
                <span v-if="leftTeam" class="team-tag">{{ leftTeam }}</span>
                <span class="player-tag">{{ leftName }}</span>
                <template v-if="leftPartnerName">
                  <span class="duo-sep">/</span>
                  <span v-if="leftPartnerTeam && !leftHasSharedTeam" class="team-tag">
                    {{ leftPartnerTeam }}
                  </span>
                  <span class="player-tag">{{ leftPartnerName }}</span>
                </template>
              </span>
            </Transition>
          </div>
        </div>

        <Transition name="badge-pop">
          <div
            v-if="leftBracketStatus"
            class="bracket-badge"
            :class="leftBracketStatus === 'W' ? 'bracket-badge--winners' : 'bracket-badge--losers'"
          >
            <span class="bracket-badge-label">{{ leftBracketStatus }}</span>
          </div>
        </Transition>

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
        <div ref="roundWrapperRef" class="round-slot">
          <div ref="roundTextRef" class="round-fit-box">
            <Transition name="text-swap" mode="out-in" @enter="fitRound" @after-enter="fitRound">
              <span :key="roundText" class="round-text">{{ roundText }}</span>
            </Transition>
          </div>
        </div>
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

        <Transition name="badge-pop">
          <div
            v-if="rightBracketStatus"
            class="bracket-badge"
            :class="rightBracketStatus === 'W' ? 'bracket-badge--winners' : 'bracket-badge--losers'"
          >
            <span class="bracket-badge-label">{{ rightBracketStatus }}</span>
          </div>
        </Transition>

        <div ref="rightNameWrapperRef" class="name-slot name-slot--right">
          <div ref="rightNameTextRef" class="name-fit-box">
            <Transition
              name="text-swap"
              mode="out-in"
              @enter="fitRightName"
              @after-enter="fitRightName"
            >
              <span
                :key="`${scoreboard.rightPlayerId}-${rightTeam}-${rightName}-${rightPartnerTeam}-${rightPartnerName}`"
                class="name-line"
              >
                <span v-if="rightTeam" class="team-tag">{{ rightTeam }}</span>
                <span class="player-tag">{{ rightName }}</span>
                <template v-if="rightPartnerName">
                  <span class="duo-sep">/</span>
                  <span v-if="rightPartnerTeam && !rightHasSharedTeam" class="team-tag">
                    {{ rightPartnerTeam }}
                  </span>
                  <span class="player-tag">{{ rightPartnerName }}</span>
                </template>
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
@import '../../../shared/fonts/bebas.css';
@import '../../../shared/fonts/gilroy.css';
@import '../../../shared/fonts/rounded-mplus.css';

.scoreko-scoreboard {
  --sp-bg-dark: #10131b;
  --sp-bg-panel: #171c28;
  --sp-bg-score: #1e2433;
  --sp-primary: #e66b3c;
  --sp-secondary: #f4a261;
  --sp-winners: #34d399;
  --sp-losers: #ff6b6b;
  --sp-height: 54px;
  --sp-slant: 54px;

  position: fixed;
  top: 0;
  left: 50%;
  transform: translateX(-50%);
  pointer-events: none;
  user-select: none;
}

.broadcast-bar {
  display: flex;
  align-items: stretch;
  height: var(--sp-height);
  filter: drop-shadow(0 10px 24px rgba(0, 0, 0, 0.65));
}

.player-wing {
  display: flex;
  align-items: center;
  width: 626px;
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
  flex: 0 0 162px;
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
    45deg,
    rgba(16, 19, 27, 0.14) 25%,
    transparent 35%,
    transparent 60%,
    rgba(16, 19, 27, 0.62) 75%
  );
}

.flag-slot--right {
  margin-right: calc(var(--sp-slant) * -1);
  clip-path: polygon(var(--sp-slant) 0, 100% 0, calc(100% - var(--sp-slant)) 100%, 0 100%);
}

.flag-slot--right::after {
  background: linear-gradient(
    315deg,
    rgba(16, 19, 27, 0.14) 25%,
    transparent 35%,
    transparent 60%,
    rgba(16, 19, 27, 0.62) 75%
  );
}

.flag-img {
  width: 74%;
  height: 100%;
  object-fit: cover;
  object-position: center;
  transform: scaleX(1.36);
  display: block;
  filter: saturate(0.95) contrast(1.04);
}

.name-slot {
  flex: 1 1 0;
  min-width: 0;
  height: 42px;
  padding: 0 16px;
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

.duo-sep {
  color: rgba(255, 255, 255, 0.42);
  font-size: 0.78em;
}

.bracket-badge {
  flex: 0 0 auto;
  min-width: 28px;
  height: 28px;
  padding: 0 4px;
  margin: 0 10px;
  border-radius: 5px;
  box-sizing: border-box;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-family: 'Gilroy', 'Rounded Mplus Bold', sans-serif;
  font-size: 14px;
  font-weight: 800;
  line-height: 1;
  letter-spacing: 0;
  text-transform: uppercase;
}

.bracket-badge-label {
  display: block;
  line-height: 1;
  text-box: trim-both cap alphabetic;
}

.bracket-badge--winners {
  color: var(--sp-winners);
  background: rgba(52, 211, 153, 0.14);
  border: 1px solid rgba(52, 211, 153, 0.45);
}

.bracket-badge--losers {
  color: var(--sp-losers);
  background: rgba(255, 107, 107, 0.14);
  border: 1px solid rgba(255, 107, 107, 0.45);
}

.score-cell {
  flex: 0 0 68px;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  background: linear-gradient(180deg, var(--sp-bg-score) 0%, #141822 100%);
  position: relative;
}

.score-cell--left {
  border-left: 1px solid rgba(255, 255, 255, 0.08);
  box-shadow: inset 0 -3px 0 var(--sp-primary);
}

.score-cell--right {
  border-right: 1px solid rgba(255, 255, 255, 0.08);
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
  width: 240px;
  height: var(--sp-height);
  background: linear-gradient(180deg, #1b202e 0%, #0e1017 100%);
  border-left: 1px solid rgba(230, 107, 60, 0.35);
  border-right: 1px solid rgba(230, 107, 60, 0.35);
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 0 14px;
  box-sizing: border-box;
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
  height: 34px;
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
  font-size: 22px;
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

.badge-pop-enter-active,
.badge-pop-leave-active {
  transition:
    opacity 200ms ease,
    transform 200ms ease;
}

.badge-pop-enter-from,
.badge-pop-leave-to {
  opacity: 0;
  transform: scale(0.86);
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
