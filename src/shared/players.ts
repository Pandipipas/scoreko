export interface PlayerRecord {
  gamertag: string;
  name: string;
  country: string;
  team: string;
  twitter: string;
  twitch: string;
  avatarUrl: string;
  startggId: string;
  challongeId: string;
}

export interface PlayerRowRecord extends PlayerRecord {
  id: string;
}

export interface DuplicatePlayerGroup {
  normalizedTag: string;
  suggestedPrimaryId: string;
  candidates: PlayerRowRecord[];
}

export interface ParsedBackupResult {
  players: Record<string, PlayerRecord>;
  invalidRows: number;
  format: 'json' | 'csv';
}

export const getCoreTag = (tag: string): string => {
  let cleaned = tag.trim().toLowerCase();
  const pipeIndex = cleaned.lastIndexOf('|');
  if (pipeIndex !== -1) {
    cleaned = cleaned.substring(pipeIndex + 1).trim();
  }
  return cleaned;
};

export const normalizeSocialHandle = (raw: string, platform: 'twitter' | 'twitch'): string => {
  let cleaned = raw.trim();
  if (!cleaned) return '';

  if (platform === 'twitter') {
    cleaned = cleaned.replace(/^https?:\/\/(?:www\.|mobile\.)?(?:twitter\.com|x\.com)\//i, '');
  } else {
    cleaned = cleaned.replace(/^https?:\/\/(?:www\.|m\.)?twitch\.tv\//i, '');
  }

  cleaned = cleaned.replace(/^[@/]+/, '');
  const stopIdx = cleaned.search(/[/?#]/);
  if (stopIdx !== -1) {
    cleaned = cleaned.slice(0, stopIdx);
  }
  return cleaned.trim();
};

export const parseStartggInput = (raw: string): string => {
  const trimmed = raw.trim();
  if (!trimmed) return '';

  const userMatch = trimmed.match(/\/user\/([^/?#]+)/i);
  if (userMatch?.[1]) {
    return `user/${userMatch[1].trim()}`;
  }

  if (/^user\//i.test(trimmed)) {
    const seg = trimmed.slice(5).split(/[/?#]/)[0]?.trim() ?? '';
    return seg ? `user/${seg}` : '';
  }

  if (/^\d+$/.test(trimmed)) {
    return trimmed;
  }

  const cleanSeg = trimmed.replace(/^\/+/, '').split(/[/?#]/)[0]?.trim() ?? '';
  return cleanSeg ? `user/${cleanSeg}` : '';
};

export const parseChallongeInput = (raw: string): string => {
  const trimmed = raw.trim();
  if (!trimmed) return '';

  const userMatch = trimmed.match(/\/users\/([^/?#]+)/i);
  if (userMatch?.[1]) {
    return userMatch[1].trim();
  }

  const cleaned = trimmed
    .replace(/^https?:\/\/(?:www\.)?challonge\.com\//i, '')
    .replace(/^[@/]+/, '');
  return cleaned.split(/[/?#]/)[0]?.trim() ?? '';
};

export const normalizePlayerRecord = (input: unknown): PlayerRecord => {
  const candidate =
    typeof input === 'object' && input !== null ? (input as Record<string, unknown>) : {};
  const str = (val: unknown): string => (typeof val === 'string' ? val.trim() : '');
  const idStr = (val: unknown): string => {
    if (typeof val === 'string') return val.trim();
    if (typeof val === 'number' && Number.isFinite(val)) return String(val);
    return '';
  };

  return {
    gamertag: str(candidate.gamertag),
    name: str(candidate.name),
    team: str(candidate.team),
    country: str(candidate.country),
    twitter: normalizeSocialHandle(str(candidate.twitter), 'twitter'),
    twitch: normalizeSocialHandle(str(candidate.twitch), 'twitch'),
    avatarUrl: str(candidate.avatarUrl),
    startggId: idStr(candidate.startggId),
    challongeId: idStr(candidate.challongeId),
  };
};

const CSV_HEADERS = [
  'ID',
  'Gamertag',
  'Name',
  'Team',
  'Country',
  'Twitter',
  'Twitch',
  'AvatarUrl',
  'StartggId',
  'ChallongeId',
] as const;

const escapeCsvField = (value: string): string => {
  const str = String(value ?? '');
  if (/[",\r\n]/.test(str)) {
    return `"${str.replace(/"/g, '""')}"`;
  }
  return `"${str}"`;
};

export const serializePlayersToCsv = (rows: PlayerRowRecord[]): string => {
  const lines = [CSV_HEADERS.join(',')];
  for (const p of rows) {
    lines.push(
      [
        p.id,
        p.gamertag,
        p.name,
        p.team,
        p.country,
        p.twitter,
        p.twitch || '',
        p.avatarUrl || '',
        p.startggId || '',
        p.challongeId || '',
      ]
        .map(escapeCsvField)
        .join(','),
    );
  }
  return `\uFEFF${lines.join('\r\n')}`;
};

const parseCsvRecords = (rawText: string): string[][] => {
  const text = rawText.replace(/^\uFEFF/, '');
  const records: string[][] = [];
  let currentRow: string[] = [];
  let currentField = '';
  let inQuotes = false;

  for (let i = 0; i < text.length; i++) {
    const ch = text[i]!;
    if (inQuotes) {
      if (ch === '"') {
        if (text[i + 1] === '"') {
          currentField += '"';
          i++;
        } else {
          inQuotes = false;
        }
      } else {
        currentField += ch;
      }
      continue;
    }

    if (ch === '"') {
      inQuotes = true;
    } else if (ch === ',') {
      currentRow.push(currentField);
      currentField = '';
    } else if (ch === '\r') {
      if (text[i + 1] === '\n') {
        i++;
      }
      currentRow.push(currentField);
      if (currentRow.some((cell) => cell.trim() !== '')) {
        records.push(currentRow);
      }
      currentRow = [];
      currentField = '';
    } else if (ch === '\n') {
      currentRow.push(currentField);
      if (currentRow.some((cell) => cell.trim() !== '')) {
        records.push(currentRow);
      }
      currentRow = [];
      currentField = '';
    } else {
      currentField += ch;
    }
  }

  currentRow.push(currentField);
  if (currentRow.some((cell) => cell.trim() !== '')) {
    records.push(currentRow);
  }

  return records;
};

export const generatePlayerId = (): string =>
  typeof crypto !== 'undefined' && 'randomUUID' in crypto
    ? crypto.randomUUID()
    : `${Date.now()}-${Math.random().toString(16).slice(2)}`;

export const parsePlayersCsv = (
  rawText: string,
): { players: Record<string, PlayerRecord>; invalidRows: number } => {
  const records = parseCsvRecords(rawText);
  if (records.length < 2) {
    throw new Error('CSV file does not contain any player rows');
  }

  const headerRow = records[0]!.map((h) =>
    h
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9]/g, ''),
  );
  const colIndex = (names: string[], fallback: number): number => {
    for (const name of names) {
      const idx = headerRow.indexOf(name);
      if (idx !== -1) return idx;
    }
    return fallback;
  };

  const hasRecognizedHeader = headerRow.includes('gamertag');
  if (!hasRecognizedHeader) {
    throw new Error('CSV header must include a Gamertag column');
  }

  const idxId = colIndex(['id'], -1);
  const idxGamertag = colIndex(['gamertag'], -1);
  const idxName = colIndex(['name', 'realname'], -1);
  const idxTeam = colIndex(['team', 'tag', 'sponsor'], -1);
  const idxCountry = colIndex(['country', 'countrycode'], -1);
  const idxTwitter = colIndex(['twitter', 'x'], -1);
  const idxTwitch = colIndex(['twitch'], -1);
  const idxAvatar = colIndex(['avatarurl', 'avatar'], -1);
  const idxStartgg = colIndex(['startggid', 'startgg'], -1);
  const idxChallonge = colIndex(['challongeid', 'challonge'], -1);

  const cell = (row: string[], idx: number): string => (idx >= 0 ? (row[idx] ?? '').trim() : '');

  const players: Record<string, PlayerRecord> = {};
  let invalidRows = 0;

  for (let i = 1; i < records.length; i++) {
    const row = records[i]!;
    const gamertag = cell(row, idxGamertag);
    if (!gamertag) {
      invalidRows++;
      continue;
    }

    const id = cell(row, idxId) || generatePlayerId();
    players[id] = normalizePlayerRecord({
      gamertag,
      name: cell(row, idxName),
      team: cell(row, idxTeam),
      country: cell(row, idxCountry),
      twitter: cell(row, idxTwitter),
      twitch: cell(row, idxTwitch),
      avatarUrl: cell(row, idxAvatar),
      startggId: cell(row, idxStartgg),
      challongeId: cell(row, idxChallonge),
    });
  }

  return { players, invalidRows };
};

export const parsePlayersBackupFile = (text: string, filename: string): ParsedBackupResult => {
  const isCsv = filename.toLowerCase().endsWith('.csv');
  if (isCsv) {
    const { players, invalidRows } = parsePlayersCsv(text);
    return { players, invalidRows, format: 'csv' };
  }

  const parsed = JSON.parse(text) as unknown;
  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    throw new Error('JSON backup must be an object mapping player IDs to player records');
  }

  const players: Record<string, PlayerRecord> = {};
  let invalidRows = 0;

  for (const [id, rawValue] of Object.entries(parsed as Record<string, unknown>)) {
    if (!id || typeof rawValue !== 'object' || rawValue === null || Array.isArray(rawValue)) {
      invalidRows++;
      continue;
    }
    const normalized = normalizePlayerRecord(rawValue);
    if (!normalized.gamertag) {
      invalidRows++;
      continue;
    }
    players[id] = normalized;
  }

  return { players, invalidRows, format: 'json' };
};

export const computeMergedPlayerPreview = (
  primary: PlayerRecord,
  sources: PlayerRecord[],
): PlayerRecord => {
  let merged: PlayerRecord = { ...primary };
  for (const src of sources) {
    merged = {
      gamertag: merged.gamertag || src.gamertag,
      name: merged.name || src.name,
      team: merged.team || src.team,
      country: merged.country || src.country,
      twitter: merged.twitter || src.twitter,
      twitch: merged.twitch || src.twitch,
      avatarUrl: merged.avatarUrl || src.avatarUrl,
      startggId: merged.startggId || src.startggId,
      challongeId: merged.challongeId || src.challongeId,
    };
  }
  return normalizePlayerRecord(merged);
};

const countPopulatedFields = (p: PlayerRecord): number => {
  let score = 0;
  if (p.name) score++;
  if (p.team) score++;
  if (p.country) score++;
  if (p.twitter) score++;
  if (p.twitch) score++;
  if (p.avatarUrl) score++;
  if (p.startggId) score++;
  if (p.challongeId) score++;
  return score;
};

export const detectDuplicatePlayerGroups = (
  rows: PlayerRowRecord[],
  isTournamentOnly?: (id: string) => boolean,
): DuplicatePlayerGroup[] => {
  const groupsMap = new Map<string, PlayerRowRecord[]>();

  for (const p of rows) {
    const cleanTag = getCoreTag(p.gamertag).replace(/[^a-z0-9]/g, '');
    if (!cleanTag) continue;

    const list = groupsMap.get(cleanTag);
    if (list) {
      list.push(p);
    } else {
      groupsMap.set(cleanTag, [p]);
    }
  }

  const groups: DuplicatePlayerGroup[] = [];
  groupsMap.forEach((candidates, normalizedTag) => {
    if (candidates.length < 2) return;

    const sorted = [...candidates].sort((a, b) => {
      const aTournamentOnly = isTournamentOnly ? (isTournamentOnly(a.id) ? 1 : 0) : 0;
      const bTournamentOnly = isTournamentOnly ? (isTournamentOnly(b.id) ? 1 : 0) : 0;
      if (aTournamentOnly !== bTournamentOnly) return aTournamentOnly - bTournamentOnly;
      return countPopulatedFields(b) - countPopulatedFields(a);
    });

    groups.push({
      normalizedTag,
      suggestedPrimaryId: sorted[0]!.id,
      candidates: sorted,
    });
  });

  return groups;
};
