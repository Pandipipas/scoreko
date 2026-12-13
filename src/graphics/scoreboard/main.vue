<script setup lang="ts">
import { defineAsyncComponent, type Component } from 'vue';
import OverlayHost from '../OverlayHost.vue';

const skins: Record<string, Component> = {
  'opeik-runback': defineAsyncComponent({
    loader: () => import('./skins/opeik-runback/main.vue'),
    onError(_error, retry, fail, attempts) {
      if (attempts <= 2) {
        setTimeout(retry, 1000);
      } else {
        fail();
      }
    },
  }),
};
</script>

<template>
  <OverlayHost
    title="Scoreboard"
    label="Scoreboard"
    skin-setting-key="scoreboardSkin"
    default-skin="opeik-runback"
    :skins="skins"
  />
</template>
