// @vitest-environment happy-dom
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { appBridge, handleWsMessage, isEqual, serverSnapshot, useReplicant } from '../client';

describe('bridge client', () => {
  beforeEach(() => {
    vi.mocked(fetch).mockClear();
  });

  describe('isEqual utility', () => {
    it('compares primitives correctly', () => {
      expect(isEqual(1, 1)).toBe(true);
      expect(isEqual(1, 2)).toBe(false);
      expect(isEqual('hello', 'hello')).toBe(true);
      expect(isEqual('hello', 'world')).toBe(false);
      expect(isEqual(true, true)).toBe(true);
      expect(isEqual(true, false)).toBe(false);
      expect(isEqual(null, null)).toBe(true);
      expect(isEqual(undefined, undefined)).toBe(true);
      expect(isEqual(null, undefined)).toBe(false);
      expect(isEqual(0, '0')).toBe(false);
      expect(isEqual(NaN, NaN)).toBe(true);
    });

    it('compares shallow and nested objects deeply', () => {
      const objA = { name: 'Player1', score: 10, meta: { active: true } };
      const objB = { name: 'Player1', score: 10, meta: { active: true } };
      const objDiff = { name: 'Player1', score: 10, meta: { active: false } };
      const objMissingKey = { name: 'Player1', score: 10 };

      expect(isEqual(objA, objB)).toBe(true);
      expect(isEqual(objA, objDiff)).toBe(false);
      expect(isEqual(objA, objMissingKey)).toBe(false);
      expect(isEqual(objA, null)).toBe(false);
      expect(isEqual({}, {})).toBe(true);
    });

    it('compares arrays correctly', () => {
      expect(isEqual([1, 2, 3], [1, 2, 3])).toBe(true);
      expect(isEqual([1, 2], [1, 2, 3])).toBe(false);
      expect(isEqual([{ id: 'a' }], [{ id: 'a' }])).toBe(true);
      expect(isEqual([{ id: 'a' }], [{ id: 'b' }])).toBe(false);
    });
  });

  describe('WS message handling', () => {
    it('handles "init" message by populating replicants', () => {
      const replicant = useReplicant<{ title: string; count: number }>('initTestRep', {
        defaultValue: { title: 'initial', count: 0 },
      });

      expect(replicant.data).toEqual({ title: 'initial', count: 0 });

      handleWsMessage({
        type: 'init',
        replicants: {
          initTestRep: { title: 'updated-from-init', count: 42 },
          unregisteredRep: 'snapshot-value',
        },
      });

      expect(replicant.data).toEqual({ title: 'updated-from-init', count: 42 });
      expect(serverSnapshot.get('unregisteredRep')).toBe('snapshot-value');
    });

    it('handles "replicant:update" message to update registered replicants', () => {
      const rep = useReplicant<{ status: string }>('statusRep', {
        defaultValue: { status: 'idle' },
      });

      expect(rep.data?.status).toBe('idle');

      handleWsMessage({
        type: 'replicant:update',
        name: 'statusRep',
        value: { status: 'running' },
      });

      expect(rep.data?.status).toBe('running');
      expect(serverSnapshot.get('statusRep')).toEqual({ status: 'running' });
    });

    it('filters out redundant remote updates when values are equal (isEqual)', () => {
      const rep = useReplicant<{ val: number }>('filterTestRep', {
        defaultValue: { val: 100 },
      });

      handleWsMessage({
        type: 'replicant:update',
        name: 'filterTestRep',
        value: { val: 200 },
      });

      expect(rep.data).toEqual({ val: 200 });
      const firstRef = rep.data;

      // same payload shouldn't replace the object reference
      handleWsMessage({
        type: 'replicant:update',
        name: 'filterTestRep',
        value: { val: 200 },
      });

      expect(rep.data).toBe(firstRef);
      expect(rep.changed).toBe(false);
    });

    it('parses raw JSON string WS messages and ignores malformed JSON gracefully', () => {
      const rep = useReplicant<{ text: string }>('jsonParseRep', {
        defaultValue: { text: 'start' },
      });

      const spyError = vi.spyOn(console, 'error').mockImplementation(() => {});

      handleWsMessage(
        JSON.stringify({
          type: 'replicant:update',
          name: 'jsonParseRep',
          value: { text: 'parsed-from-string' },
        }),
      );

      expect(rep.data?.text).toBe('parsed-from-string');

      handleWsMessage('{ invalid json string ...');
      expect(spyError).toHaveBeenCalled();

      spyError.mockRestore();
    });

    it('does not bounce remote updates back as local saves', async () => {
      vi.useFakeTimers();
      try {
        const rep = useReplicant<{ count: number }>('noBounceRep', {
          defaultValue: { count: 0 },
          debounceMs: 50,
        });

        handleWsMessage({
          type: 'replicant:update',
          name: 'noBounceRep',
          value: { count: 99 },
        });

        await Promise.resolve();
        vi.advanceTimersByTime(100);

        expect(rep.data).toEqual({ count: 99 });
        expect(rep.changed).toBe(false);
        expect(fetch).not.toHaveBeenCalled();
      } finally {
        vi.useRealTimers();
      }
    });

    it('preserves pending debounced local edits when server echoes last synced value', async () => {
      vi.useFakeTimers();
      try {
        const rep = useReplicant<{ count: number }>('pendingEchoRep', {
          defaultValue: { count: 0 },
          debounceMs: 100,
        });

        handleWsMessage({
          type: 'replicant:update',
          name: 'pendingEchoRep',
          value: { count: 1 },
        });
        expect(rep.data).toEqual({ count: 1 });

        rep.data!.count = 2;
        await Promise.resolve();
        expect(rep.changed).toBe(true);

        handleWsMessage({
          type: 'init',
          replicants: { pendingEchoRep: { count: 1 } },
        });

        vi.advanceTimersByTime(150);
        expect(fetch).toHaveBeenCalledTimes(1);
        expect(fetch).toHaveBeenCalledWith(
          '/api/replicants/pendingEchoRep',
          expect.objectContaining({
            method: 'PUT',
            body: JSON.stringify({ count: 2 }),
          }),
        );
        const [, init] = vi.mocked(fetch).mock.calls[0]!;
        expect((init as RequestInit).keepalive).toBeUndefined();
      } finally {
        vi.useRealTimers();
      }
    });

    it('omits keepalive during unload flush when payload exceeds 60 KiB', () => {
      const rep = useReplicant<{ blob: string }>('largePayloadRep', {
        defaultValue: { blob: '' },
        debounceMs: 100,
      });

      rep.data!.blob = 'x'.repeat(65_000);
      window.dispatchEvent(new Event('pagehide'));

      expect(fetch).toHaveBeenCalledTimes(1);
      const [, init] = vi.mocked(fetch).mock.calls[0]!;
      expect((init as RequestInit).keepalive).toBeUndefined();
    });

    it('updates readOnly replicants from remote messages without scheduling local saves', async () => {
      vi.useFakeTimers();
      try {
        const rep = useReplicant<{ score: number }>('readOnlyRep', {
          defaultValue: { score: 0 },
          debounceMs: 50,
          readOnly: true,
        });

        handleWsMessage({
          type: 'replicant:update',
          name: 'readOnlyRep',
          value: { score: 3 },
        });

        expect(rep.data).toEqual({ score: 3 });

        rep.data!.score = 4;
        await Promise.resolve();
        vi.advanceTimersByTime(100);

        expect(rep.changed).toBe(false);
        expect(fetch).not.toHaveBeenCalled();
      } finally {
        vi.useRealTimers();
      }
    });

    it('keeps failed HTTP PUT edits dirty across reconnect init and retries them', async () => {
      const spyError = vi.spyOn(console, 'error').mockImplementation(() => {});
      const fetchMock = vi.mocked(fetch);
      fetchMock.mockRejectedValueOnce(new Error('network down'));

      try {
        const rep = useReplicant<{ count: number }>('failedPutRep', {
          defaultValue: { count: 0 },
          debounceMs: 0,
        });

        handleWsMessage({
          type: 'init',
          replicants: { failedPutRep: { count: 1 } },
        });
        expect(rep.data).toEqual({ count: 1 });

        rep.data!.count = 2;
        await Promise.resolve();
        await Promise.resolve();

        expect(fetchMock).toHaveBeenCalledTimes(1);
        expect(rep.changed).toBe(true);
        expect(rep.data).toEqual({ count: 2 });

        // Server reconnect init still carries the old value; local edit must not revert.
        handleWsMessage({
          type: 'init',
          replicants: { failedPutRep: { count: 1 } },
        });

        expect(rep.data).toEqual({ count: 2 });
        expect(fetchMock).toHaveBeenCalledTimes(2);
        expect(fetchMock).toHaveBeenLastCalledWith(
          '/api/replicants/failedPutRep',
          expect.objectContaining({
            method: 'PUT',
            body: JSON.stringify({ count: 2 }),
          }),
        );

        await Promise.resolve();
        await Promise.resolve();
        expect(rep.changed).toBe(false);
      } finally {
        spyError.mockRestore();
      }
    });

    it('keeps non-OK HTTP PUT responses dirty and retries on reconnect init', async () => {
      const spyError = vi.spyOn(console, 'error').mockImplementation(() => {});
      const fetchMock = vi.mocked(fetch);
      fetchMock.mockResolvedValueOnce({
        ok: false,
        status: 500,
        json: async () => ({ ok: false }),
        text: async () => 'error',
      } as Response);

      try {
        const rep = useReplicant<{ count: number }>('http500Rep', {
          defaultValue: { count: 0 },
          debounceMs: 0,
        });

        handleWsMessage({
          type: 'init',
          replicants: { http500Rep: { count: 10 } },
        });

        rep.data!.count = 11;
        await Promise.resolve();
        await Promise.resolve();

        expect(fetchMock).toHaveBeenCalledTimes(1);
        expect(rep.changed).toBe(true);

        handleWsMessage({
          type: 'init',
          replicants: { http500Rep: { count: 10 } },
        });

        expect(rep.data).toEqual({ count: 11 });
        expect(fetchMock).toHaveBeenCalledTimes(2);

        await Promise.resolve();
        await Promise.resolve();
        expect(rep.changed).toBe(false);
      } finally {
        spyError.mockRestore();
      }
    });

    it('falls back to HTTP PUT when ws.send throws', async () => {
      const spyError = vi.spyOn(console, 'error').mockImplementation(() => {});
      const OriginalWs = globalThis.WebSocket;
      class ThrowingWebSocket {
        static readonly CONNECTING = 0;
        static readonly OPEN = 1;
        static readonly CLOSING = 2;
        static readonly CLOSED = 3;
        readyState = ThrowingWebSocket.OPEN;
        addEventListener() {}
        removeEventListener() {}
        send() {
          throw new Error('socket closing');
        }
        close() {}
      }

      try {
        vi.resetModules();
        vi.stubGlobal('WebSocket', ThrowingWebSocket);
        const freshClient = await import('../client');
        const rep = freshClient.useReplicant<{ score: number }>('wsThrowRep', {
          defaultValue: { score: 0 },
          debounceMs: 0,
        });

        rep.data!.score = 5;
        await Promise.resolve();
        await Promise.resolve();

        expect(fetch).toHaveBeenCalledWith(
          '/api/replicants/wsThrowRep',
          expect.objectContaining({
            method: 'PUT',
            body: JSON.stringify({ score: 5 }),
          }),
        );
        expect(rep.changed).toBe(false);
      } finally {
        vi.stubGlobal('WebSocket', OriginalWs);
        vi.resetModules();
        spyError.mockRestore();
      }
    });
  });

  describe('appBridge.sendMessage timeout', () => {
    it('attaches an AbortSignal by default and omits it when timeoutMs is 0', async () => {
      vi.mocked(fetch).mockResolvedValue({
        ok: true,
        status: 200,
        json: async () => ({ ok: true, data: 'ok' }),
      } as Response);

      await appBridge.sendMessage('test:defaultTimeout', { a: 1 });
      const firstInit = vi.mocked(fetch).mock.calls[0]?.[1];
      expect(firstInit?.signal).toBeInstanceOf(AbortSignal);

      vi.mocked(fetch).mockClear();
      await appBridge.sendMessage('test:noTimeout', { a: 1 }, { timeoutMs: 0 });
      const secondInit = vi.mocked(fetch).mock.calls[0]?.[1];
      expect(secondInit?.signal).toBeUndefined();
    });

    it('wraps TimeoutError in a clear BridgeError message', async () => {
      const timeoutErr = new DOMException('The operation timed out', 'TimeoutError');
      vi.mocked(fetch).mockRejectedValueOnce(timeoutErr);

      await expect(appBridge.sendMessage('test:slow', null, { timeoutMs: 250 })).rejects.toThrow(
        'RPC "test:slow" timed out after 250ms',
      );
    });

    it('surfaces server JSON error on non-OK HTTP status and falls back when body is not JSON', async () => {
      vi.mocked(fetch).mockResolvedValueOnce({
        ok: false,
        status: 500,
        json: async () => ({ ok: false, error: 'backend exploded' }),
      } as Response);

      await expect(appBridge.sendMessage('test:failJson')).rejects.toThrow('backend exploded');

      vi.mocked(fetch).mockResolvedValueOnce({
        ok: false,
        status: 502,
        json: async () => {
          throw new SyntaxError('invalid json');
        },
      } as unknown as Response);

      await expect(appBridge.sendMessage('test:failText')).rejects.toThrow(
        'RPC "test:failText" failed with HTTP 502',
      );
    });

    it('throws BridgeError when HTTP 200 payload has ok: false or fetch rejects', async () => {
      vi.mocked(fetch).mockResolvedValueOnce({
        ok: true,
        status: 200,
        json: async () => ({ ok: false, error: 'invalid params' }),
      } as Response);

      await expect(appBridge.sendMessage('test:rpcError')).rejects.toThrow('invalid params');

      vi.mocked(fetch).mockRejectedValueOnce(new Error('ECONNREFUSED'));

      await expect(appBridge.sendMessage('test:netError')).rejects.toThrow('ECONNREFUSED');
    });
  });

  describe('WebSocket reconnect and heartbeat', () => {
    it('backs off reconnect delays up to 5000ms and resets on open', async () => {
      vi.useFakeTimers();
      const OriginalWs = globalThis.WebSocket;
      const instances: FakeWebSocket[] = [];

      class FakeWebSocket {
        static readonly CONNECTING = 0;
        static readonly OPEN = 1;
        static readonly CLOSING = 2;
        static readonly CLOSED = 3;
        readyState = FakeWebSocket.CONNECTING;
        sent: string[] = [];
        closed = false;
        private listeners = new Map<string, Array<(event?: unknown) => void>>();

        constructor() {
          instances.push(this);
        }

        addEventListener(type: string, cb: (event?: unknown) => void) {
          const list = this.listeners.get(type) ?? [];
          list.push(cb);
          this.listeners.set(type, list);
        }

        emit(type: string, event?: unknown) {
          for (const cb of this.listeners.get(type) ?? []) {
            cb(event);
          }
        }

        send(data: string) {
          this.sent.push(data);
        }

        close() {
          this.closed = true;
          this.readyState = FakeWebSocket.CLOSED;
          this.emit('close');
        }
      }

      try {
        vi.resetModules();
        vi.stubGlobal('WebSocket', FakeWebSocket);
        const fresh = await import('../client');

        expect(instances).toHaveLength(1);
        expect(fresh.wsConnectionStatus.value).toBe('connecting');

        // 1st close: 1000ms delay
        instances[0]!.close();
        expect(fresh.wsConnectionStatus.value).toBe('disconnected');
        vi.advanceTimersByTime(999);
        expect(instances).toHaveLength(1);
        vi.advanceTimersByTime(1);
        expect(instances).toHaveLength(2);
        expect(fresh.wsConnectionStatus.value).toBe('reconnecting');

        // 2nd -> 5th closes: 1500ms, 2250ms, 3375ms, capped at 5000ms
        const expectedDelays = [1500, 2250, 3375, 5000];
        for (const delay of expectedDelays) {
          const countBefore = instances.length;
          instances[countBefore - 1]!.close();
          vi.advanceTimersByTime(delay - 1);
          expect(instances).toHaveLength(countBefore);
          vi.advanceTimersByTime(1);
          expect(instances).toHaveLength(countBefore + 1);
        }

        // open resets backoff back to 1000ms
        const latest = instances[instances.length - 1]!;
        latest.readyState = FakeWebSocket.OPEN;
        latest.emit('open');
        expect(fresh.wsConnectionStatus.value).toBe('connected');

        const countAfterOpen = instances.length;
        latest.close();
        vi.advanceTimersByTime(1000);
        expect(instances).toHaveLength(countAfterOpen + 1);
      } finally {
        vi.clearAllTimers();
        vi.stubGlobal('WebSocket', OriginalWs);
        vi.resetModules();
        vi.useRealTimers();
      }
    });

    it('sends heartbeat ping and closes socket when pong times out', async () => {
      vi.useFakeTimers();
      const OriginalWs = globalThis.WebSocket;
      const instances: FakeWebSocket[] = [];

      class FakeWebSocket {
        static readonly CONNECTING = 0;
        static readonly OPEN = 1;
        static readonly CLOSING = 2;
        static readonly CLOSED = 3;
        readyState = FakeWebSocket.CONNECTING;
        sent: string[] = [];
        closed = false;
        private listeners = new Map<string, Array<(event?: unknown) => void>>();

        constructor() {
          instances.push(this);
        }

        addEventListener(type: string, cb: (event?: unknown) => void) {
          const list = this.listeners.get(type) ?? [];
          list.push(cb);
          this.listeners.set(type, list);
        }

        emit(type: string, event?: unknown) {
          for (const cb of this.listeners.get(type) ?? []) {
            cb(event);
          }
        }

        send(data: string) {
          this.sent.push(data);
        }

        close() {
          this.closed = true;
          this.readyState = FakeWebSocket.CLOSED;
          this.emit('close');
        }
      }

      try {
        vi.resetModules();
        vi.stubGlobal('WebSocket', FakeWebSocket);
        await import('../client');

        const socket = instances[0]!;
        socket.readyState = FakeWebSocket.OPEN;
        socket.emit('open');

        // 1st heartbeat gets a pong reply in time -> stays open
        vi.advanceTimersByTime(25_000);
        expect(socket.sent).toEqual([JSON.stringify({ type: 'ping' })]);
        vi.advanceTimersByTime(5_000);
        socket.emit('message', { data: JSON.stringify({ type: 'pong' }) });
        vi.advanceTimersByTime(6_000);
        expect(socket.closed).toBe(false);

        // 2nd heartbeat gets no reply -> closes after 10s pong timeout
        vi.advanceTimersByTime(14_000);
        expect(socket.sent).toHaveLength(2);
        vi.advanceTimersByTime(9_999);
        expect(socket.closed).toBe(false);
        vi.advanceTimersByTime(1);
        expect(socket.closed).toBe(true);
      } finally {
        vi.clearAllTimers();
        vi.stubGlobal('WebSocket', OriginalWs);
        vi.resetModules();
        vi.useRealTimers();
      }
    });
  });
});
