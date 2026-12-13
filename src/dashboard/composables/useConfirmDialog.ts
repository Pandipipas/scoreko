import { useQuasar } from 'quasar';
import { t } from '../i18n';

export interface ConfirmActionOptions {
  title: string;
  message: string;
  confirmLabel?: string;
  cancelLabel?: string;
  destructive?: boolean;
  confirmColor?: string;
  promptMatch?: string;
}

export function useConfirmDialog() {
  const $q = useQuasar();

  const confirmAction = (options: ConfirmActionOptions): Promise<boolean> => {
    const okColor = options.confirmColor ?? (options.destructive ? 'negative' : 'primary');
    return new Promise((resolve) => {
      $q.dialog({
        title: options.title,
        message: options.message,
        dark: true,
        class: 'glass-panel',
        ...(options.promptMatch !== undefined
          ? {
              prompt: {
                model: '',
                type: 'text',
                outlined: true,
                dense: true,
                isValid: (val: string) =>
                  val.trim().toLowerCase() === options.promptMatch!.trim().toLowerCase(),
              },
            }
          : {}),
        cancel: {
          label: options.cancelLabel || t('dialogCancel'),
          flat: true,
          color: 'secondary',
          noCaps: true,
          class: 'flat-back-btn',
        },
        ok: {
          label: options.confirmLabel || t('dialogConfirm'),
          unelevated: true,
          color: okColor,
          noCaps: true,
          class: 'primary-action-btn',
        },
        persistent: true,
      })
        .onOk(() => {
          resolve(true);
        })
        .onCancel(() => {
          resolve(false);
        });
    });
  };

  return { confirmAction };
}
