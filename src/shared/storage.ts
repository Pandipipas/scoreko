function getStorage(): Storage | null {
  if (typeof window === 'undefined') {
    return null;
  }
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

export function readStorage(key: string): string | null {
  const storage = getStorage();
  if (!storage) {
    return null;
  }

  try {
    return storage.getItem(key);
  } catch {
    return null;
  }
}

export function writeStorage(key: string, value: string): void {
  const storage = getStorage();
  if (!storage) {
    return;
  }

  try {
    storage.setItem(key, value);
  } catch {
    // ignore quota or private-mode storage errors
  }
}

export function removeStorage(key: string): void {
  const storage = getStorage();
  if (!storage) {
    return;
  }

  try {
    storage.removeItem(key);
  } catch {
    // ignore if storage isn't available
  }
}

export function readBooleanStorage(key: string, defaultValue = false): boolean {
  const raw = readStorage(key);
  if (raw === null) {
    return defaultValue;
  }
  return raw === 'true';
}

export function writeBooleanStorage(key: string, value: boolean): void {
  writeStorage(key, String(value));
}

export function readJsonStorage<T>(key: string): T | null {
  const raw = readStorage(key);
  if (!raw) {
    return null;
  }
  try {
    return JSON.parse(raw) as T;
  } catch {
    return null;
  }
}

export function writeJsonStorage<T>(key: string, value: T): void {
  try {
    writeStorage(key, JSON.stringify(value));
  } catch {
    // ignore stringify or storage errors
  }
}
