<script setup lang="ts">
import type { Component } from 'vue';
import OverlayHost from '../OverlayHost.vue';
import { createSkinLoader } from '../shared';

const skins: Record<string, Component> = {
  'opeik-runback': createSkinLoader(() => import('./skins/opeik-runback/main.vue')),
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
