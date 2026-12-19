export const DEFAULT_TOURNAMENT_TTL_SEC = 12 * 60 * 60;

export const CUSTOM_LEFT_PLAYER_ID = '__custom_left_player__';
export const CUSTOM_RIGHT_PLAYER_ID = '__custom_right_player__';
export const CUSTOM_LEFT_PARTNER_ID = '__custom_left_partner__';
export const CUSTOM_RIGHT_PARTNER_ID = '__custom_right_partner__';

export const LS_KEYS = {
  SCOREBOARD: 'app.scoreboard',
  PLAYERS: 'app.players',
  GLOBAL_SHORTCUT_SETTINGS: 'app.global-shortcut-settings',
  GRAPHICS_SETTINGS: 'app.graphics-settings',
  TOURNAMENT_PLAYERS: 'app.tournament-players',
  SIDEBAR_COLLAPSED: 'app.sidebar-collapsed',
  BRACKET_PANEL_CUSTOM_TEXT: 'app.bracket-panel-custom-text',
  AUTO_MARK_IN_PROGRESS: 'app.auto-mark-in-progress',
  AUTO_SYNC_ENABLED: 'app.auto-sync-enabled',
  ACTIVE_MATCH_STARTED_AT: 'app.active-match-started-at',
  MATCH_TIMER_WARNING_MINUTES: 'app.match-timer-warning-minutes',
  QUEUE_ALERTS_ENABLED: 'app.queue-alerts-enabled',
  QUEUE_SOUND_ENABLED: 'app.queue-sound-enabled',
  REPORT_HISTORY_BY_TOURNAMENT: 'app.report-history',
  STATION_ASSIGNMENTS_BY_TOURNAMENT: 'app.station-assignments',
  SELECTED_STATION_FILTER: 'app.selected-station-filter',
  MATCH_FORMAT_BY_TOURNAMENT: 'app.match-format-by-tournament',
  PINNED_TOURNAMENTS_HISTORY: 'app.pinned-tournaments-history',
  LANGUAGE: 'app.language',
  ONBOARDING_DISMISSED: 'app.onboarding-dismissed',
  COMPLETED_TOURS: 'app.completed-tours',
  SHOW_SHORTCUT_HINTS: 'app.show-shortcut-hints',
  ATTACHED_BRACKET: 'app.attached-bracket',
} as const;
