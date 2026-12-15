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
    maxSize: 38,
    minSize: 14,
    watchSources: [leftCommentator],
  },
  rightName: {
    container: rightNameWrapperRef,
    text: rightNameTextRef,
    maxSize: 38,
    minSize: 14,
    watchSources: [rightCommentator],
  },
  leftTwitter: {
    container: leftTwitterWrapperRef,
    text: leftTwitterTextRef,
    maxSize: 24,
    minSize: 12,
    watchSources: [leftCommentatorTwitter],
  },
  rightTwitter: {
    container: rightTwitterWrapperRef,
    text: rightTwitterTextRef,
    maxSize: 24,
    minSize: 12,
    watchSources: [rightCommentatorTwitter],
  },
});

const fitLeftName = () => fit('leftName');
const fitRightName = () => fit('rightName');
const fitLeftTwitter = () => fit('leftTwitter');
const fitRightTwitter = () => fit('rightTwitter');
</script>

<template>
  <div id="commentary">
    <div id="main-panel-wrapper">
      <img id="main-panel" src="./img/main.svg" alt="" />

      <div
        v-if="leftCommentator"
        id="p1-name-text-wrapper"
        ref="leftNameWrapperRef"
        class="name-text-wrapper"
      >
        <div ref="leftNameTextRef" class="fit-text-box">
          <Transition
            name="text-fade"
            mode="out-in"
            @enter="fitLeftName"
            @after-enter="fitLeftName"
          >
            <span :key="leftCommentator" class="gamertag-text">
              {{ leftCommentator }}
            </span>
          </Transition>
        </div>
      </div>

      <div
        v-if="leftCommentatorTwitter"
        id="p1-twitter-text-wrapper"
        ref="leftTwitterWrapperRef"
        class="twitter-text-wrapper"
      >
        <div ref="leftTwitterTextRef" class="fit-text-box">
          <Transition
            name="text-fade"
            mode="out-in"
            @enter="fitLeftTwitter"
            @after-enter="fitLeftTwitter"
          >
            <span :key="leftCommentatorTwitter" class="twitter-text">
              {{ leftCommentatorTwitter }}
            </span>
          </Transition>
        </div>
      </div>

      <div
        v-if="rightCommentatorTwitter"
        id="p2-twitter-text-wrapper"
        ref="rightTwitterWrapperRef"
        class="twitter-text-wrapper"
      >
        <div ref="rightTwitterTextRef" class="fit-text-box">
          <Transition
            name="text-fade"
            mode="out-in"
            @enter="fitRightTwitter"
            @after-enter="fitRightTwitter"
          >
            <span :key="rightCommentatorTwitter" class="twitter-text">
              {{ rightCommentatorTwitter }}
            </span>
          </Transition>
        </div>
      </div>

      <div
        v-if="rightCommentator"
        id="p2-name-text-wrapper"
        ref="rightNameWrapperRef"
        class="name-text-wrapper"
      >
        <div ref="rightNameTextRef" class="fit-text-box">
          <Transition
            name="text-fade"
            mode="out-in"
            @enter="fitRightName"
            @after-enter="fitRightName"
          >
            <span :key="rightCommentator" class="gamertag-text">
              {{ rightCommentator }}
            </span>
          </Transition>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
@import '../../../shared/fonts/bebas.css';
@import '../../../shared/fonts/gilroy.css';
@import '../../../shared/fonts/rounded-mplus.css';

#commentary {
  --font-mono: 'JetBrains Mono', 'Fira Code', 'Gilroy', monospace;
  position: fixed;
  bottom: 10%;
  left: 50%;
  transform: translateX(-50%);
  pointer-events: none;
  font-family: 'Bebas Neue Regular', 'Rounded Mplus Bold', 'Segoe UI', sans-serif;
}

#main-panel {
  filter: drop-shadow(0px 5px 5px #222);
}

#main-panel-wrapper {
  position: absolute;
  height: 100px;
  bottom: 25%;
  left: 50%;
  z-index: 0;
  transform: translateX(-50%);
}

.name-text-wrapper {
  position: absolute;
  top: 45px;
  height: 50px;
  width: 260px;
  line-height: 50px;
  font-family: 'Bebas Neue Bold', 'Rounded Mplus Bold', var(--font-mono, monospace), sans-serif;
  text-align: center;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.twitter-text-wrapper {
  position: absolute;
  top: 0px;
  height: 40px;
  width: 260px;
  line-height: 40px;
  font-family: 'Bebas Neue Regular', 'Rounded Mplus Bold', var(--font-mono, monospace), sans-serif;
  text-align: center;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

#p1-name-text-wrapper {
  left: 50px;
}

#p1-twitter-text-wrapper {
  left: 50px;
}

#p2-twitter-text-wrapper {
  right: 50px;
}

#p2-name-text-wrapper {
  right: 50px;
}

.fit-text-box {
  display: inline-block;
  width: max-content;
  max-width: 100%;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.gamertag-text {
  color: white;
  font-size: inherit;
  white-space: nowrap;
  display: inline-block;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
}

.twitter-text {
  color: #a5a5a5;
  font-size: inherit;
  white-space: nowrap;
  display: inline-block;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
}

.text-fade-enter-active,
.text-fade-leave-active {
  transition:
    opacity 200ms ease,
    transform 200ms ease;
}

.text-fade-enter-from,
.text-fade-leave-to {
  opacity: 0;
  transform: translateY(4px);
}

img {
  height: 100%;
}
</style>
