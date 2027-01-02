<script setup lang="ts">
import { computed, ref } from 'vue';
import { useFitText, useScoreboardOverlay } from '@/graphics/shared';

import side1WinnersUrl from './img/side1-winners.svg?url';
import side1LosersUrl from './img/side1-losers.svg?url';
import side2WinnersUrl from './img/side2-winners.svg?url';
import side2LosersUrl from './img/side2-losers.svg?url';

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
  leftScoreChange.value ? `score-${leftScoreChange.value}` : '',
);
const rightScorePulseClass = computed(() =>
  rightScoreChange.value ? `score-${rightScoreChange.value}` : '',
);

const leftSidePanelPath = computed(() =>
  leftBracketStatus.value === 'W' ? side1WinnersUrl : side1LosersUrl,
);
const rightSidePanelPath = computed(() =>
  rightBracketStatus.value === 'W' ? side2WinnersUrl : side2LosersUrl,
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
    maxSize: 35,
    watchSources: [roundText],
  },
  leftName: {
    container: leftNameWrapperRef,
    text: leftNameTextRef,
    maxSize: 45,
    watchSources: [leftTeam, leftName, leftPartnerTeam, leftPartnerName],
  },
  rightName: {
    container: rightNameWrapperRef,
    text: rightNameTextRef,
    maxSize: 45,
    watchSources: [rightTeam, rightName, rightPartnerTeam, rightPartnerName],
  },
  leftScore: {
    container: leftScoreWrapperRef,
    text: leftScoreTextRef,
    maxSize: 55,
    watchSources: [leftScore],
  },
  rightScore: {
    container: rightScoreWrapperRef,
    text: rightScoreTextRef,
    maxSize: 55,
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
  <div id="scoreboard">
    <div id="back-panel-wrapper">
      <img id="back-panel" src="./img/back.svg" alt="" />
    </div>

    <div id="main-panel-wrapper">
      <img id="main-panel" src="./img/main.svg" alt="" />

      <div id="progress-text-wrapper" ref="roundWrapperRef">
        <div id="progress-text" ref="roundTextRef">
          <Transition name="text-fade" mode="out-in" @enter="fitRound" @after-enter="fitRound">
            <span :key="roundText">{{ roundText }}</span>
          </Transition>
        </div>
      </div>

      <Transition name="side-fade">
        <div v-if="scoreboard.leftBracketStatus" id="p1-side-wrapper" class="side-wrapper">
          <img :src="leftSidePanelPath" alt="" />
          <div id="p1-side-text" class="side-text-wrapper">
            <span>
              {{ scoreboard.leftBracketStatus }}
            </span>
          </div>
        </div>
      </Transition>

      <Transition name="side-fade">
        <div v-if="scoreboard.rightBracketStatus" id="p2-side-wrapper" class="side-wrapper">
          <img :src="rightSidePanelPath" alt="" />
          <div id="p2-side-text" class="side-text-wrapper">
            <span>
              {{ scoreboard.rightBracketStatus }}
            </span>
          </div>
        </div>
      </Transition>

      <div id="p1-games-text-wrapper" ref="leftScoreWrapperRef" class="games-text-wrapper">
        <div ref="leftScoreTextRef" class="games-text" :class="leftScorePulseClass">
          <Transition
            name="score-flip"
            mode="out-in"
            @enter="fitLeftScore"
            @after-enter="fitLeftScore"
          >
            <span :key="scoreboard.leftScore">{{ scoreboard.leftScore }}</span>
          </Transition>
        </div>
      </div>

      <div id="p2-games-text-wrapper" ref="rightScoreWrapperRef" class="games-text-wrapper">
        <div ref="rightScoreTextRef" class="games-text" :class="rightScorePulseClass">
          <Transition
            name="score-flip"
            mode="out-in"
            @enter="fitRightScore"
            @after-enter="fitRightScore"
          >
            <span :key="scoreboard.rightScore">{{ scoreboard.rightScore }}</span>
          </Transition>
        </div>
      </div>

      <div id="p1-name-wrapper" class="name-wrapper">
        <img src="./img/name1.svg" alt="" />

        <div id="p1-name-text-wrapper" ref="leftNameWrapperRef" class="name-text-wrapper">
          <div ref="leftNameTextRef">
            <Transition
              name="text-fade"
              mode="out-in"
              @enter="fitLeftName"
              @after-enter="fitLeftName"
            >
              <span
                :key="`${scoreboard.leftPlayerId}-${leftTeam}-${leftName}-${leftPartnerTeam}-${leftPartnerName}`"
              >
                <span v-if="leftTeam" class="team-text">
                  {{ leftTeam }}
                </span>
                <span class="gamertag-text">
                  {{ leftName }}
                </span>
                <template v-if="leftPartnerName">
                  <span class="duo-sep"> / </span>
                  <span v-if="leftPartnerTeam && !leftHasSharedTeam" class="team-text">
                    {{ leftPartnerTeam }}
                  </span>
                  <span class="gamertag-text">
                    {{ leftPartnerName }}
                  </span>
                </template>
              </span>
            </Transition>
          </div>
        </div>

        <Transition name="flag-swap">
          <div
            v-if="leftFlagUrl"
            id="p1-flag-wrapper"
            :key="`left-${scoreboard.leftCountryOverride}-${leftFlagUrl}`"
            class="flag-wrapper"
          >
            <div class="flag-mask">
              <img class="flag" :src="leftFlagUrl" alt="" />
            </div>
          </div>
        </Transition>
      </div>

      <div id="p2-name-wrapper" class="name-wrapper">
        <img src="./img/name2.svg" alt="" />

        <div id="p2-name-text-wrapper" ref="rightNameWrapperRef" class="name-text-wrapper">
          <div ref="rightNameTextRef">
            <Transition
              name="text-fade"
              mode="out-in"
              @enter="fitRightName"
              @after-enter="fitRightName"
            >
              <span
                :key="`${scoreboard.rightPlayerId}-${rightTeam}-${rightName}-${rightPartnerTeam}-${rightPartnerName}`"
              >
                <span v-if="rightTeam" class="team-text">
                  {{ rightTeam }}
                </span>
                <span class="gamertag-text">
                  {{ rightName }}
                </span>
                <template v-if="rightPartnerName">
                  <span class="duo-sep"> / </span>
                  <span v-if="rightPartnerTeam && !rightHasSharedTeam" class="team-text">
                    {{ rightPartnerTeam }}
                  </span>
                  <span class="gamertag-text">
                    {{ rightPartnerName }}
                  </span>
                </template>
              </span>
            </Transition>
          </div>
        </div>

        <Transition name="flag-swap">
          <div
            v-if="rightFlagUrl"
            id="p2-flag-wrapper"
            :key="`right-${scoreboard.rightCountryOverride}-${rightFlagUrl}`"
            class="flag-wrapper"
          >
            <div class="flag-mask">
              <img class="flag" :src="rightFlagUrl" alt="" />
            </div>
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

#scoreboard {
  --font-mono: 'JetBrains Mono', 'Fira Code', 'Gilroy', monospace;

  --main-panel-height: 60px;
  --main-panel-width: 409.28px;

  --back-panel-height: 50px;
  --back-panel-width: 596.6px;

  --side-panel-height: calc(var(--main-panel-height) * 0.5);
  --side-panel-width: 43px;
  --side-text-height: var(--side-panel-height);
  --side-text-width: var(--side-panel-width);
  --side-end-x: calc(var(--side-panel-width) * 0.8 * -1);

  --name-panel-height: 50px;
  --name-panel-width: 499.19px;
  --name-panel-offset: calc(var(--name-panel-width) * 0.95 * -1);

  --name-text-width: calc(var(--name-panel-width) * 0.845);
  --name-text-height: calc(var(--name-panel-height) * 0.8);
  --name-text-offset-x: calc(var(--name-panel-width) * 0.325);
  --name-text-offset-y: calc(var(--name-panel-height) * 0.5 - (var(--name-text-height) * 0.5));

  --flag-height: 50px;
  --flag-width: 120px;
  --flag-offset-x: calc(var(--flag-width) * (0.25 + 0.01));

  --games-text-width: calc(var(--main-panel-width) * 0.11);
  --games-text-height: calc(var(--main-panel-height) * 0.8);
  --games-text-offset-x: calc(var(--main-panel-width) * 0.04);
  --games-text-offset-y: calc(var(--main-panel-height) * 0.5 - (var(--games-text-height) * 0.5));

  --progress-text-width: calc(var(--main-panel-width) * 0.65);
  --progress-text-height: calc(var(--main-panel-height) * 0.55);
  --progress-text-offset-x: calc(var(--main-panel-width) * 0.5);
  --progress-text-offset-y: calc(
    var(--main-panel-height) * 0.35 - (var(--progress-text-height) * 0.5)
  );

  position: fixed;
  top: 0;
  left: 50%;
  transform: translateX(-50%);
  pointer-events: none;
}

img {
  height: 100%;
}

#back-panel-wrapper {
  position: absolute;
  height: var(--back-panel-height);
  top: 0;
  left: 0;
  z-index: -2;
  transform: translateX(-50%) translate3d(0, 0, 0);
}

#main-panel {
  filter: drop-shadow(0px 5px 5px rgba(34, 34, 34, 0.85));
}

#main-panel-wrapper {
  position: absolute;
  height: var(--main-panel-height);
  top: 0;
  left: 0;
  z-index: 0;
  transform: translateX(-50%);
}

#progress-text-wrapper {
  position: absolute;
  top: var(--progress-text-offset-y);
  left: var(--progress-text-offset-x);
  width: var(--progress-text-width);
  height: var(--progress-text-height);
  text-align: center;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  justify-content: center;
}

#progress-text {
  color: #ffffff;
  font-family: 'Bebas Neue Regular', 'Rounded Mplus Regular', sans-serif;
  font-size: 35px;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 100%;
}

#p1-name-wrapper {
  left: var(--name-panel-offset);
  padding-left: var(--flag-width);
  margin-left: calc(var(--flag-width) * -1);
  text-align: left;
}

#p2-name-wrapper {
  right: var(--name-panel-offset);
  padding-right: var(--flag-width);
  margin-right: calc(var(--flag-width) * -1);
  text-align: right;
}

#p1-name-text-wrapper {
  left: var(--name-text-offset-x);
  text-align: left;
}

#p2-name-text-wrapper {
  right: var(--name-text-offset-x);
  text-align: right;
}

#p1-games-text-wrapper {
  left: var(--games-text-offset-x);
}

#p2-games-text-wrapper {
  right: var(--games-text-offset-x);
}

.name-wrapper {
  position: absolute;
  height: var(--name-panel-height);
  top: 0;
  z-index: -2;
  overflow: visible;
  padding-bottom: 20px;
  filter: drop-shadow(0px 2px 5px rgba(34, 34, 34, 0.85));
}

.name-text-wrapper {
  position: absolute;
  top: var(--name-text-offset-y);
  height: var(--name-text-height);
  width: var(--name-text-width);
  line-height: var(--name-text-height);
  font-family: 'Bebas Neue Bold', 'Rounded Mplus Bold', var(--font-mono, monospace), sans-serif;
  font-size: 45px;
  letter-spacing: 0.02em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.name-text-wrapper > div {
  display: inline-block;
  width: max-content;
  max-width: 100%;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.team-text {
  color: #a5a5a5;
  margin-right: 8px;
}

.flag-wrapper {
  position: absolute;
  top: 0;
  height: var(--flag-height);
  width: var(--flag-width);
  z-index: -3;
}

#p1-flag-wrapper {
  left: var(--flag-offset-x);
  clip-path: polygon(0 0, 75% 0, 100% 100%, 25% 100%);
}

#p2-flag-wrapper {
  right: var(--flag-offset-x);
  clip-path: polygon(25% 0, 100% 0, 75% 100%, 0 100%);
}

.flag-mask {
  width: 100%;
  height: var(--flag-height);
}

.flag {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.games-text-wrapper {
  position: absolute;
  top: var(--games-text-offset-y);
  height: var(--games-text-height);
  width: var(--games-text-width);
  text-align: center;
  line-height: var(--games-text-height);
}

.games-text {
  color: #ffffff;
  font-family: var(--font-mono, 'Gilroy', monospace);
  font-variant-numeric: tabular-nums;
  font-weight: bold;
  font-size: 55px;
}

.gamertag-text {
  color: #ffffff;
}

.duo-sep {
  color: rgba(255, 255, 255, 0.5);
}

.side-wrapper {
  position: absolute;
  height: var(--side-panel-height);
  width: var(--side-panel-width);
  top: 0;
  z-index: -1;
  overflow: visible;
  filter: drop-shadow(0px 2px 5px rgba(34, 34, 34, 0.85));
}

#p1-side-wrapper {
  left: var(--side-end-x);
}

#p2-side-wrapper {
  right: var(--side-end-x);
}

.side-text-wrapper {
  position: absolute;
  height: var(--side-text-height);
  width: var(--side-text-width);
  top: 0;
  font-family: 'Bebas Neue Bold', 'Rounded Mplus Bold', sans-serif;
  text-align: center;
  line-height: var(--side-panel-height);
  font-size: 30px;
  color: black;
}

.text-fade-enter-active,
.text-fade-leave-active {
  transition:
    opacity 180ms ease,
    transform 180ms ease;
}

.text-fade-enter-from,
.text-fade-leave-to {
  opacity: 0;
  transform: translateY(6px);
}

.score-flip-enter-active,
.score-flip-leave-active {
  transition:
    opacity 200ms ease,
    transform 200ms ease;
  display: inline-block;
}

.score-flip-enter-from {
  opacity: 0;
  transform: translateY(-10px) scale(0.95);
}

.score-flip-leave-to {
  opacity: 0;
  transform: translateY(10px) scale(0.95);
}

.score-up {
  animation: score-up-pulse 420ms ease;
}

.score-down {
  animation: score-down-pulse 420ms ease;
}

.flag-swap-enter-active,
.flag-swap-leave-active {
  transition:
    opacity 200ms ease,
    transform 200ms ease;
}

.flag-swap-enter-from,
.flag-swap-leave-to {
  opacity: 0;
  transform: scale(0.92);
}

.side-fade-enter-active,
.side-fade-leave-active {
  transition:
    opacity 250ms ease,
    transform 250ms ease;
}

.side-fade-enter-from,
.side-fade-leave-to {
  opacity: 0;
  transform: translateX(0);
}
#p1-side-wrapper.side-fade-enter-from,
#p1-side-wrapper.side-fade-leave-to {
  transform: translateX(10px);
}
#p2-side-wrapper.side-fade-enter-from,
#p2-side-wrapper.side-fade-leave-to {
  transform: translateX(-10px);
}

@keyframes score-up-pulse {
  0% {
    transform: scale(1);
    color: #ffffff;
  }
  50% {
    transform: scale(1.2);
    color: #a7ffcf;
  }
  100% {
    transform: scale(1);
    color: #ffffff;
  }
}

@keyframes score-down-pulse {
  0% {
    transform: scale(1);
    color: #ffffff;
  }
  50% {
    transform: scale(1.2);
    color: #ffd0d0;
  }
  100% {
    transform: scale(1);
    color: #ffffff;
  }
}
</style>
