import { ref } from 'vue';
import { createRouter, createWebHashHistory } from 'vue-router';
import { parseAboutTabFromHash } from '@/shared/about-utils';
import { resolveSettingsTabFromHash } from '@/shared/settings-utils';
import { useDashboardUi } from './composables/useDashboardUi';
import { t } from './i18n';

export const navigationError = ref<Error | null>(null);

export function clearNavigationError(): void {
  navigationError.value = null;
}

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', name: 'dashboard', component: () => import('./views/Dashboard.vue') },
    { path: '/graphics', name: 'graphics', component: () => import('./views/Graphics.vue') },
    { path: '/packs', name: 'packs', component: () => import('./views/Packs.vue') },
    { path: '/players', name: 'players', component: () => import('./views/Players.vue') },
    {
      path: '/tournament',
      name: 'tournamentHub',
      component: () => import('./views/TournamentHub.vue'),
    },
    {
      path: '/settings',
      name: 'settings',
      redirect: (to) => {
        useDashboardUi().openSettings(resolveSettingsTabFromHash(to.hash));
        return { path: '/' };
      },
    },
    {
      path: '/about',
      name: 'about',
      redirect: (to) => {
        useDashboardUi().openAbout(parseAboutTabFromHash(to.hash));
        return { path: '/' };
      },
    },
    { path: '/:pathMatch(.*)*', name: 'notFound', component: () => import('./views/NotFound.vue') },
  ],
});

router.beforeEach(() => {
  navigationError.value = null;
});

router.onError((error) => {
  console.error('[Router] Navigation error:', error);
  const message = error instanceof Error ? error.message : String(error);
  const isChunkError =
    /Failed to fetch dynamically imported module|Importing a module script failed|Loading chunk/i.test(
      message,
    );
  navigationError.value = new Error(isChunkError ? t('routerChunkLoadError') : message);
});

export default router;
