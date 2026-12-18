<script setup lang="ts">
import { ref } from 'vue';
import { useCommentaryOverlay, useFitText } from '@/graphics/shared';

const { leftCommentator, rightCommentator, leftCommentatorTwitter, rightCommentatorTwitter } =
  useCommentaryOverlay();

const leftNameWrapperRef = ref<HTMLElement | null>(null);
const leftNameTextRef = ref<HTMLElement | null>(null);
const rightNameWrapperRef = ref<HTMLElement | null>(null);
const rightNameTextRef = ref<HTMLElement | null>(null);
const leftTwitterWrapperRef = ref<HTMLElement | null>(null);
const leftTwitterTextRef = ref<HTMLElement | null>(null);
const rightTwitterWrapperRef = ref<HTMLElement | null>(null);
const rightTwitterTextRef = ref<HTMLElement | null>(null);

const { fit } = useFitText({
  leftName: {
    container: leftNameWrapperRef,
    text: leftNameTextRef,
    maxSize: 34,
    minSize: 15,
    watchSources: [leftCommentator],
  },
  rightName: {
    container: rightNameWrapperRef,
    text: rightNameTextRef,
    maxSize: 34,
    minSize: 15,
    watchSources: [rightCommentator],
  },
  leftTwitter: {
    container: leftTwitterWrapperRef,
    text: leftTwitterTextRef,
    maxSize: 18,
    minSize: 11,
    watchSources: [leftCommentatorTwitter],
  },
  rightTwitter: {
    container: rightTwitterWrapperRef,
    text: rightTwitterTextRef,
    maxSize: 18,
    minSize: 11,
    watchSources: [rightCommentatorTwitter],
  },
});

const fitLeftName = () => fit('leftName');
const fitRightName = () => fit('rightName');
const fitLeftTwitter = () => fit('leftTwitter');
const fitRightTwitter = () => fit('rightTwitter');
</script>

<template>
  <div class="scoreko-commentary">
    <div class="commentary-bar">
      <Transition name="plate-fade">
        <div v-if="leftCommentator" class="commentator-plate commentator-plate--left">
          <div class="plate-accent" />
          <div class="plate-body">
            <div ref="leftNameWrapperRef" class="name-slot">
              <div ref="leftNameTextRef" class="fit-box name-text">
                <Transition
                  name="text-swap"
                  mode="out-in"
                  @enter="fitLeftName"
                  @after-enter="fitLeftName"
                >
                  <span :key="leftCommentator">{{ leftCommentator }}</span>
                </Transition>
              </div>
            </div>

            <div v-if="leftCommentatorTwitter" ref="leftTwitterWrapperRef" class="handle-slot">
              <div ref="leftTwitterTextRef" class="fit-box handle-text">
                <Transition
                  name="text-swap"
                  mode="out-in"
                  @enter="fitLeftTwitter"
                  @after-enter="fitLeftTwitter"
                >
                  <span :key="leftCommentatorTwitter">{{ leftCommentatorTwitter }}</span>
                </Transition>
              </div>
            </div>
          </div>
        </div>
      </Transition>

      <div class="mic-emblem" aria-hidden="true">
        <svg class="mic-icon" viewBox="0 0 24 24" fill="none">
          <path
            d="M12 14a3 3 0 0 0 3-3V6a3 3 0 1 0-6 0v5a3 3 0 0 0 3 3Z"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
          <path
            d="M19 11a7 7 0 0 1-14 0M12 18v3M8 21h8"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        </svg>
      </div>

      <Transition name="plate-fade">
        <div v-if="rightCommentator" class="commentator-plate commentator-plate--right">
          <div class="plate-accent" />
          <div class="plate-body">
            <div ref="rightNameWrapperRef" class="name-slot">
              <div ref="rightNameTextRef" class="fit-box name-text">
                <Transition
                  name="text-swap"
                  mode="out-in"
                  @enter="fitRightName"
                  @after-enter="fitRightName"
                >
                  <span :key="rightCommentator">{{ rightCommentator }}</span>
                </Transition>
              </div>
            </div>

            <div v-if="rightCommentatorTwitter" ref="rightTwitterWrapperRef" class="handle-slot">
              <div ref="rightTwitterTextRef" class="fit-box handle-text">
                <Transition
                  name="text-swap"
                  mode="out-in"
                  @enter="fitRightTwitter"
                  @after-enter="fitRightTwitter"
                >
                  <span :key="rightCommentatorTwitter">{{ rightCommentatorTwitter }}</span>
                </Transition>
              </div>
            </div>
          </div>
        </div>
      </Transition>
    </div>
  </div>
</template>

<style scoped>
@import '../../../shared/fonts/bebas.css';
@import '../../../shared/fonts/gilroy.css';
@import '../../../shared/fonts/rounded-mplus.css';

.scoreko-commentary {
  --sp-bg-dark: #10131b;
  --sp-bg-panel: #171c28;
  --sp-primary: #e66b3c;
  --sp-secondary: #f4a261;
  --sp-border: rgba(255, 255, 255, 0.13);

  position: fixed;
  bottom: 96px;
  left: 50%;
  transform: translateX(-50%);
  pointer-events: none;
  user-select: none;
}

.commentary-bar {
  display: flex;
  align-items: center;
  justify-content: center;
  filter: drop-shadow(0 12px 24px rgba(0, 0, 0, 0.65));
}

.commentator-plate {
  width: 390px;
  height: 82px;
  background: linear-gradient(180deg, var(--sp-bg-panel) 0%, var(--sp-bg-dark) 100%);
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  box-sizing: border-box;
}

.commentator-plate--left {
  clip-path: polygon(18px 0, 100% 0, 100% 100%, 0 100%);
  padding: 0 28px 0 36px;
}

.commentator-plate--right {
  clip-path: polygon(0 0, calc(100% - 18px) 0, 100% 100%, 0 100%);
  padding: 0 36px 0 28px;
}

.plate-accent {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 3px;
  background: linear-gradient(90deg, var(--sp-primary) 0%, var(--sp-secondary) 100%);
}

.commentator-plate--right .plate-accent {
  background: linear-gradient(90deg, var(--sp-secondary) 0%, var(--sp-primary) 100%);
}

.plate-body {
  width: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
}

.name-slot {
  width: 100%;
  height: 38px;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}

.handle-slot {
  width: 100%;
  height: 22px;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}

.fit-box {
  display: inline-block;
  max-width: 100%;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.name-text {
  color: #ffffff;
  font-family: 'Bebas Neue Bold', 'Rounded Mplus Bold', sans-serif;
  font-size: 34px;
  letter-spacing: 0.04em;
  line-height: 1;
}

.handle-text {
  color: var(--sp-secondary);
  font-family: 'Gilroy', 'Rounded Mplus Regular', sans-serif;
  font-size: 16px;
  font-weight: 800;
  letter-spacing: 0.03em;
  line-height: 1.1;
  opacity: 0.9;
}

.mic-emblem {
  width: 56px;
  height: 82px;
  background: linear-gradient(180deg, #212738 0%, #12151f 100%);
  border-top: 3px solid var(--sp-primary);
  border-left: 1px solid rgba(230, 107, 60, 0.4);
  border-right: 1px solid rgba(230, 107, 60, 0.4);
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  box-sizing: border-box;
}

.mic-icon {
  width: 24px;
  height: 24px;
  color: var(--sp-primary);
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
  transform: translateY(4px);
}

.plate-fade-enter-active,
.plate-fade-leave-active {
  transition:
    opacity 220ms ease,
    transform 220ms ease;
}

.plate-fade-enter-from,
.plate-fade-leave-to {
  opacity: 0;
  transform: translateY(8px);
}
</style>
