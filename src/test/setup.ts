import { vi } from 'vitest';

const mockFetch = vi.fn(async () => ({
  ok: true,
  status: 200,
  json: async () => ({ ok: true, data: {} }),
  text: async () => '{}',
}));

vi.stubGlobal('fetch', mockFetch);

if (typeof window !== 'undefined') {
  class NoopWebSocket {
    static readonly CONNECTING = 0;
    static readonly OPEN = 1;
    static readonly CLOSING = 2;
    static readonly CLOSED = 3;
    readyState = NoopWebSocket.CLOSED;
    addEventListener() {}
    removeEventListener() {}
    send() {}
    close() {}
  }

  vi.stubGlobal('WebSocket', NoopWebSocket);
}
