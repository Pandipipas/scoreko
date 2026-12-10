import '@quasar/extras/material-icons/material-icons.css';
import '@quasar/extras/roboto-font/roboto-font.css';
import { createHead } from '@unhead/vue/client';
import { createPinia } from 'pinia';
import { Dark, Quasar, Dialog, Notify } from 'quasar';
import 'quasar/src/css/index.sass';
import { createApp } from 'vue';
import App from './main.vue';
import router, { navigationError } from './router';

const app = createApp(App);
const head = createHead();
const pinia = createPinia();

app.config.errorHandler = (err, _instance, info) => {
  console.error(`[Vue] Unhandled error (${info}):`, err);
  if (!navigationError.value) {
    navigationError.value = err instanceof Error ? err : new Error(String(err));
  }
};

window.addEventListener('unhandledrejection', (event) => {
  const reason = event.reason as { name?: string; message?: string } | undefined;
  if (reason?.name === 'AbortError') return;
  console.error('[Window] Unhandled promise rejection:', event.reason);
});

app.use(Quasar, {
  plugins: {
    Dialog,
    Notify,
  },
  config: {
    notify: {
      position: 'bottom-right',
      timeout: 3000,
      progress: true,
      classes: 'glass-panel app-notify app-notify--info',
    },
  },
});
app.use(head);
app.use(router);
app.use(pinia);
app.mount('#app');
Dark.set(true);
