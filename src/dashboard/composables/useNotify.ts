import { Notify, type QNotifyAction, type QNotifyCreateOptions } from 'quasar';
import { t } from '../i18n';
import { formatApiError } from '../util/api-errors';

export type NotifyVariant = 'success' | 'error' | 'warning' | 'info';

export interface NotifyAction {
  label?: string;
  icon?: string;
  color?: string;
  handler?: () => void;
}

export interface NotifyOptions {
  caption?: string;
  timeout?: number;
  actions?: NotifyAction[];
  group?: string | boolean;
  progress?: boolean;
}

const NOTIFY_DEFAULTS: Record<NotifyVariant, { icon: string; timeout: number }> = {
  success: { icon: 'check_circle', timeout: 3000 },
  error: { icon: 'error', timeout: 5500 },
  warning: { icon: 'warning', timeout: 4000 },
  info: { icon: 'info', timeout: 3000 },
};

function buildNotifyConfig(
  variant: NotifyVariant,
  message: string,
  options?: NotifyOptions,
): QNotifyCreateOptions {
  const defaults = NOTIFY_DEFAULTS[variant];

  const customActions: QNotifyAction[] = (options?.actions ?? []).map((action) => ({
    label: action.label,
    icon: action.icon,
    color: action.color,
    handler: action.handler,
    noCaps: true,
    flat: true,
    dense: true,
    class: 'app-notify__action',
  }));

  const closeAction: QNotifyAction = {
    icon: 'close',
    color: 'grey-5',
    size: 'sm',
    round: true,
    dense: true,
    flat: true,
    class: 'app-notify__close',
    'aria-label': t('commonClose'),
  };

  return {
    message,
    caption: options?.caption,
    icon: defaults.icon,
    position: 'bottom-right',
    timeout: options?.timeout ?? defaults.timeout,
    progress: options?.progress ?? true,
    group: options?.group ?? `${variant}:${message}`,
    classes: `glass-panel app-notify app-notify--${variant}`,
    textColor: 'white',
    color: 'dark',
    actions: [...customActions, closeAction],
  };
}

export function useNotify() {
  const notifySuccess = (message: string, options?: NotifyOptions) => {
    Notify.create(buildNotifyConfig('success', message, options));
  };

  const notifyError = (message: string, options?: NotifyOptions) => {
    Notify.create(buildNotifyConfig('error', formatApiError(message), options));
  };

  const notifyWarning = (message: string, options?: NotifyOptions) => {
    Notify.create(buildNotifyConfig('warning', message, options));
  };

  const notifyInfo = (message: string, options?: NotifyOptions) => {
    Notify.create(buildNotifyConfig('info', message, options));
  };

  return {
    notifySuccess,
    notifyError,
    notifyWarning,
    notifyInfo,
  };
}
