import { reactive, ref, toRaw, watch } from 'vue';

export interface UseReplicantOptions<T> {
  defaultValue?: T;
  debounceMs?: number;
  readOnly?: boolean;
}

export interface Replicant<T> {
  data: T | undefined;
  changed: boolean;
  save: (immediate?: boolean) => void;
}

export interface SendMessageOptions {
  timeoutMs?: number;
}

export interface BridgeClient {
  sendMessage: <T = unknown>(
    messageName: string,
    data?: unknown,
    options?: SendMessageOptions,
  ) => Promise<T>;
}

interface RpcResponsePayload<T = unknown> {
  ok: boolean;
  data?: T;
  error?: string;
}

interface WsInitMessage {
  type: 'init';
  replicants?: Record<string, unknown>;
}

interface WsReplicantUpdateMessage {
  type: 'replicant:update';
  name: string;
  value: unknown;
  revision?: number;
}

interface WsErrorMessage {
  type: 'error';
  error: string;
}

interface WsPongMessage {
  type: 'pong';
}

interface WsShortcutActionMessage {
  type: 'shortcut:action';
  action: string;
}

type WsServerMessage =
  | WsInitMessage
  | WsReplicantUpdateMessage
  | WsErrorMessage
  | WsPongMessage
  | WsShortcutActionMessage;

interface InternalReplicantEntry {
  name: string;
  replicant: Replicant<unknown>;
  defaultValue: unknown;
  lastSyncedJson: string | undefined;
  initialized: boolean;
  applyingRemote: boolean;
  dirty: boolean;
  saveSeq: number;
  debounceTimer?: ReturnType<typeof setTimeout> | null;
  flushPendingSave?: (keepalive?: boolean) => void;
  flushDirty?: (keepalive?: boolean) => void;
}

class BridgeError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'BridgeError';
  }

  override toString(): string {
    return this.message;
  }
}

const replicantEntries = new Map<string, InternalReplicantEntry>();
export const serverSnapshot = new Map<string, unknown>();

export type WsConnectionStatus = 'connecting' | 'connected' | 'reconnecting' | 'disconnected';

export const wsConnectionStatus = ref<WsConnectionStatus>('connecting');
export const wsInitialized = ref(false);

const WS_HEARTBEAT_INTERVAL_MS = 25_000;
const WS_PONG_TIMEOUT_MS = 10_000;

let ws: WebSocket | null = null;
let wsReconnectTimer: ReturnType<typeof setTimeout> | null = null;
let wsHeartbeatTimer: ReturnType<typeof setInterval> | null = null;
let wsPongTimeoutTimer: ReturnType<typeof setTimeout> | null = null;
let reconnectAttempts = 0;
let wsStarted = false;

function stopHeartbeat(): void {
  if (wsHeartbeatTimer) {
    clearInterval(wsHeartbeatTimer);
    wsHeartbeatTimer = null;
  }
  if (wsPongTimeoutTimer) {
    clearTimeout(wsPongTimeoutTimer);
    wsPongTimeoutTimer = null;
  }
}

function clearPongTimeout(): void {
  if (wsPongTimeoutTimer) {
    clearTimeout(wsPongTimeoutTimer);
    wsPongTimeoutTimer = null;
  }
}

function startHeartbeat(socket: WebSocket): void {
  stopHeartbeat();
  wsHeartbeatTimer = setInterval(() => {
    if (ws !== socket || socket.readyState !== WebSocket.OPEN) {
      stopHeartbeat();
      return;
    }
    try {
      socket.send(JSON.stringify({ type: 'ping' }));
      clearPongTimeout();
      wsPongTimeoutTimer = setTimeout(() => {
        if (ws === socket) {
          socket.close();
        }
      }, WS_PONG_TIMEOUT_MS);
    } catch {
      socket.close();
    }
  }, WS_HEARTBEAT_INTERVAL_MS);
}

function cloneFromJson<T>(value: T, serialized: string | undefined): T {
  if (serialized === undefined || value === null || typeof value !== 'object') {
    return value;
  }
  try {
    return JSON.parse(serialized) as T;
  } catch {
    return value;
  }
}

function cloneValue<T>(value: T): T {
  if (value === undefined || value === null || typeof value !== 'object') {
    return value;
  }
  try {
    return JSON.parse(JSON.stringify(value)) as T;
  } catch {
    return value;
  }
}

function getWsUrl(): string {
  const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  return `${protocol}//${window.location.host}/ws`;
}

export function isEqual(a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  if (typeof a !== 'object' || a === null || typeof b !== 'object' || b === null) {
    return false;
  }

  const objA = a as Record<string, unknown>;
  const objB = b as Record<string, unknown>;
  const keysA = Object.keys(objA);
  const keysB = Object.keys(objB);

  if (keysA.length !== keysB.length) return false;

  for (const key of keysA) {
    if (!Object.prototype.hasOwnProperty.call(objB, key)) return false;
    const valA = objA[key];
    const valB = objB[key];
    if (Object.is(valA, valB)) continue;
    if (typeof valA === 'object' && valA !== null && typeof valB === 'object' && valB !== null) {
      if (!isEqual(valA, valB)) return false;
    } else {
      return false;
    }
  }

  return true;
}

function applyRemoteReplicantValue(name: string, value: unknown): void {
  const entry = replicantEntries.get(name);
  if (!entry) {
    serverSnapshot.set(name, value);
    return;
  }

  const incomingJson = JSON.stringify(value);

  // Keep failed/in-flight local writes alive across reconnect init until confirmed by server.
  if (entry.dirty) {
    if (isEqual(value, entry.replicant.data)) {
      entry.dirty = false;
      entry.lastSyncedJson = incomingJson;
      entry.initialized = true;
      entry.replicant.changed = false;
      serverSnapshot.set(name, cloneFromJson(value, incomingJson));
    }
    return;
  }

  serverSnapshot.set(name, cloneFromJson(value, incomingJson));

  if (entry.initialized && isEqual(value, entry.replicant.data)) {
    if (entry.debounceTimer) {
      clearTimeout(entry.debounceTimer);
      entry.debounceTimer = null;
      entry.flushPendingSave = undefined;
    }
    entry.lastSyncedJson = incomingJson;
    entry.replicant.changed = false;
    return;
  }

  // Keep any pending local debounced edit alive when the server echoes our last synced snapshot.
  if (entry.initialized && incomingJson === entry.lastSyncedJson) {
    return;
  }

  if (entry.debounceTimer) {
    clearTimeout(entry.debounceTimer);
    entry.debounceTimer = null;
    entry.flushPendingSave = undefined;
  }

  // flush: 'sync' on the watcher guarantees this guard is still active during assignment
  entry.applyingRemote = true;
  try {
    entry.lastSyncedJson = incomingJson;
    entry.initialized = true;
    entry.replicant.data = cloneFromJson(value, incomingJson);
    entry.replicant.changed = false;
  } finally {
    entry.applyingRemote = false;
  }
}

const MAX_KEEPALIVE_BODY_BYTES = 60_000;

function sendReplicantSet(
  entry: InternalReplicantEntry,
  value: unknown,
  options: { serialized: string; keepalive?: boolean; seq: number },
): void {
  const { name } = entry;
  const { serialized, keepalive, seq } = options;

  if (ws && ws.readyState === WebSocket.OPEN) {
    try {
      ws.send(
        JSON.stringify({
          type: 'replicant:set',
          name,
          value,
        }),
      );
      if (entry.saveSeq === seq) {
        entry.lastSyncedJson = serialized;
        entry.dirty = false;
        entry.initialized = true;
        entry.replicant.changed = false;
        serverSnapshot.set(name, cloneFromJson(value, serialized));
      }
      return;
    } catch (err) {
      console.error(`[bridge] Failed to send replicant "${name}" over WebSocket:`, err);
    }
  }

  // fall back to HTTP PUT if the socket isn't up yet or ws.send threw
  if (typeof window !== 'undefined' && typeof fetch === 'function') {
    entry.dirty = true;
    entry.replicant.changed = true;
    const useKeepalive = Boolean(keepalive) && serialized.length <= MAX_KEEPALIVE_BODY_BYTES;
    void fetch(`/api/replicants/${encodeURIComponent(name)}`, {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: serialized,
      ...(useKeepalive ? { keepalive: true } : {}),
    })
      .then((response) => {
        if (!response.ok) {
          throw new Error(`HTTP ${response.status}`);
        }
        if (entry.saveSeq === seq) {
          entry.lastSyncedJson = serialized;
          entry.dirty = false;
          entry.initialized = true;
          entry.replicant.changed = false;
          serverSnapshot.set(name, cloneFromJson(value, serialized));
        }
      })
      .catch((err) => {
        console.error(`[bridge] Failed to persist replicant "${name}" via HTTP:`, err);
        if (entry.saveSeq === seq) {
          entry.dirty = true;
          entry.replicant.changed = true;
        }
      });
    return;
  }

  entry.dirty = true;
  entry.replicant.changed = true;
}

function retryDirtyReplicants(): void {
  for (const entry of replicantEntries.values()) {
    if (entry.dirty && !entry.debounceTimer && entry.flushDirty) {
      entry.flushDirty(false);
    }
  }
}

function scheduleReconnect(): void {
  if (wsReconnectTimer || typeof window === 'undefined') {
    return;
  }

  wsConnectionStatus.value = reconnectAttempts > 0 ? 'reconnecting' : 'disconnected';
  const delay = Math.min(1000 * Math.pow(1.5, reconnectAttempts), 5000);
  reconnectAttempts += 1;

  wsReconnectTimer = setTimeout(() => {
    wsReconnectTimer = null;
    connectWebSocket();
  }, delay);
}

export function handleWsMessage(rawOrMsg: string | WsServerMessage): void {
  try {
    const msg: WsServerMessage =
      typeof rawOrMsg === 'string' ? (JSON.parse(rawOrMsg) as WsServerMessage) : rawOrMsg;

    if (msg.type === 'init') {
      if (msg.replicants && typeof msg.replicants === 'object') {
        for (const [name, val] of Object.entries(msg.replicants)) {
          applyRemoteReplicantValue(name, val);
        }
      }
      wsInitialized.value = true;
      retryDirtyReplicants();
    } else if (msg.type === 'replicant:update') {
      applyRemoteReplicantValue(msg.name, msg.value);
    } else if (msg.type === 'shortcut:action') {
      if (typeof window !== 'undefined') {
        window.dispatchEvent(
          new CustomEvent('app:shortcut-action', {
            detail: { action: msg.action },
          }),
        );
      }
    } else if (msg.type === 'error') {
      console.error('[bridge] Server WebSocket error:', msg.error);
    }
  } catch (err) {
    console.error('[bridge] Failed to parse WebSocket message:', err);
  }
}

function connectWebSocket(): void {
  if (typeof window === 'undefined' || typeof WebSocket === 'undefined') {
    return;
  }

  if (ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) {
    return;
  }

  try {
    wsConnectionStatus.value = reconnectAttempts > 0 ? 'reconnecting' : 'connecting';
    const socket = new WebSocket(getWsUrl());
    ws = socket;

    socket.addEventListener('open', () => {
      reconnectAttempts = 0;
      wsConnectionStatus.value = 'connected';
      startHeartbeat(socket);
    });

    socket.addEventListener('message', (event: MessageEvent) => {
      clearPongTimeout();
      if (typeof event.data !== 'string') {
        return;
      }
      handleWsMessage(event.data);
    });

    socket.addEventListener('close', () => {
      if (ws === socket) {
        stopHeartbeat();
        ws = null;
      }
      scheduleReconnect();
    });

    socket.addEventListener('error', () => {
      socket.close();
    });
  } catch (err) {
    console.error('[bridge] Failed to open WebSocket connection:', err);
    scheduleReconnect();
  }
}

function ensureWebSocketStarted(): void {
  if (wsStarted || typeof window === 'undefined') {
    return;
  }
  wsStarted = true;
  connectWebSocket();
}

export function useReplicant<T>(name: string, options?: UseReplicantOptions<T>): Replicant<T> {
  ensureWebSocketStarted();

  const existing = replicantEntries.get(name);
  if (existing) {
    if (
      existing.replicant.data === undefined &&
      options?.defaultValue !== undefined &&
      !existing.initialized
    ) {
      existing.defaultValue = cloneValue(options.defaultValue);
      existing.replicant.data = cloneValue(options.defaultValue);
    }
    return existing.replicant as Replicant<T>;
  }

  const hasSnapshot = serverSnapshot.has(name);
  const initialValue = hasSnapshot
    ? cloneValue(serverSnapshot.get(name) as T)
    : options?.defaultValue !== undefined
      ? cloneValue(options.defaultValue)
      : undefined;

  const entry: InternalReplicantEntry = {
    name,
    defaultValue: cloneValue(options?.defaultValue),
    lastSyncedJson: hasSnapshot ? JSON.stringify(initialValue) : undefined,
    initialized: hasSnapshot,
    applyingRemote: false,
    dirty: false,
    saveSeq: 0,
    replicant: null as unknown as Replicant<unknown>,
  };

  const DEFAULT_DEBOUNCE_MS = 120;
  const debounceMs = options?.debounceMs !== undefined ? options.debounceMs : DEFAULT_DEBOUNCE_MS;

  const flushSave = (keepalive = false): void => {
    if (entry.debounceTimer) {
      clearTimeout(entry.debounceTimer);
      entry.debounceTimer = null;
    }
    entry.flushPendingSave = undefined;

    if (replicant.data === undefined) {
      return;
    }
    const serialized = JSON.stringify(toRaw(replicant.data));
    if (!entry.dirty && serialized === entry.lastSyncedJson) {
      replicant.changed = false;
      return;
    }
    const seq = ++entry.saveSeq;
    sendReplicantSet(entry, JSON.parse(serialized) as unknown, { serialized, keepalive, seq });
  };
  entry.flushDirty = flushSave;

  const save = (immediate = false): void => {
    if (replicant.data === undefined) {
      return;
    }

    if (immediate || debounceMs <= 0) {
      flushSave();
      return;
    }

    replicant.changed = true;
    if (entry.debounceTimer) {
      clearTimeout(entry.debounceTimer);
    }
    entry.flushPendingSave = flushSave;
    entry.debounceTimer = setTimeout(() => {
      entry.debounceTimer = null;
      flushSave();
    }, debounceMs);
  };

  const replicant = reactive<Replicant<T>>({
    data: initialValue,
    changed: false,
    save,
  }) as Replicant<T>;

  entry.replicant = replicant as Replicant<unknown>;
  replicantEntries.set(name, entry);

  if (!options?.readOnly) {
    watch(
      () => replicant.data,
      (newVal) => {
        if (entry.applyingRemote || newVal === undefined) {
          return;
        }
        if (debounceMs > 0) {
          replicant.changed = true;
          save(false);
          return;
        }
        const rawData = toRaw(newVal);
        const serialized = JSON.stringify(rawData);
        if (serialized !== entry.lastSyncedJson) {
          replicant.changed = true;
          save(false);
        }
      },
      { deep: true, flush: 'sync' },
    );
  }

  if (!hasSnapshot && ws && ws.readyState === WebSocket.OPEN) {
    try {
      ws.send(JSON.stringify({ type: 'replicant:get', name }));
    } catch (err) {
      console.error(`[bridge] Failed to request replicant "${name}" over WebSocket:`, err);
    }
  }

  return replicant;
}

const DEFAULT_RPC_TIMEOUT_MS = 30_000;

async function sendMessageImpl<T = unknown>(
  messageName: string,
  payload?: unknown,
  options?: SendMessageOptions,
): Promise<T> {
  const timeoutMs = options?.timeoutMs ?? DEFAULT_RPC_TIMEOUT_MS;
  const signal =
    timeoutMs > 0 && typeof AbortSignal !== 'undefined' && typeof AbortSignal.timeout === 'function'
      ? AbortSignal.timeout(timeoutMs)
      : undefined;

  try {
    const response = await fetch('/api/rpc', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        method: messageName,
        params: payload === undefined ? null : payload,
      }),
      ...(signal ? { signal } : {}),
    });

    let body: RpcResponsePayload<T> | null = null;
    try {
      body = (await response.json()) as RpcResponsePayload<T>;
    } catch {
      body = null;
    }

    if (!response.ok || !body || !body.ok) {
      const errorMessage =
        body?.error || `RPC "${messageName}" failed with HTTP ${response.status}`;
      throw new BridgeError(errorMessage);
    }

    return body.data as T;
  } catch (err) {
    if (err instanceof BridgeError) {
      throw err;
    }
    if (err instanceof Error && err.name === 'TimeoutError') {
      throw new BridgeError(`RPC "${messageName}" timed out after ${timeoutMs}ms`);
    }
    throw new BridgeError(err instanceof Error ? err.message : String(err));
  }
}

export const appBridge: BridgeClient = {
  sendMessage: sendMessageImpl,
};

function flushAllPendingReplicants(): void {
  for (const entry of replicantEntries.values()) {
    if (entry.flushPendingSave) {
      entry.flushPendingSave(true);
    } else if (entry.dirty && entry.flushDirty) {
      entry.flushDirty(true);
    }
  }
}

if (typeof window !== 'undefined') {
  window.addEventListener('beforeunload', flushAllPendingReplicants);
  window.addEventListener('pagehide', flushAllPendingReplicants);
  ensureWebSocketStarted();
}
