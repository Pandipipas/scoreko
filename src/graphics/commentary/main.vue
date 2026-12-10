<script setup lang="ts">
import { defineAsyncComponent, type Component } from 'vue';
import OverlayHost from '../OverlayHost.vue';

const skins: Record<string, Component> = {
  'opeik-commentary': defineAsyncComponent({
    loader: () => import('./skins/opeik-commentary/main.vue'),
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
    title="Commentary"
    label="Commentary"
    skin-setting-key="commentarySkin"
    default-skin="opeik-commentary"
    :skins="skins"
  />
</template>
