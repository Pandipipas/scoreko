export interface CommandPaletteItem {
  id: string;
  label: string;
  subtitle?: string;
  keywords?: string[];
  category: 'navigation' | 'scoreboard' | 'tournament' | 'help';
  icon: string;
  shortcut?: string;
  action: () => void;
}

export const filterCommandPaletteItems = (
  items: CommandPaletteItem[],
  query: string,
): CommandPaletteItem[] => {
  const trimmed = query.trim().toLowerCase();
  if (!trimmed) {
    return items;
  }

  const tokens = trimmed.split(/\s+/).filter(Boolean);
  return items.filter((item) => {
    const haystack = [item.label, item.subtitle ?? '', ...(item.keywords ?? [])]
      .join(' ')
      .toLowerCase();
    return tokens.every((token) => haystack.includes(token));
  });
};
