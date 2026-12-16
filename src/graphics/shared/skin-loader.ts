import { defineAsyncComponent, type AsyncComponentLoader, type Component } from 'vue';

export function createSkinLoader(loader: AsyncComponentLoader<Component>): Component {
  return defineAsyncComponent({
    loader,
    onError(_error, retry, fail, attempts) {
      if (attempts <= 2) {
        setTimeout(retry, 1000);
      } else {
        fail();
      }
    },
  });
}
