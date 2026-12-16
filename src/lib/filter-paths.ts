export function filterChangedPaths<
  T extends { displayPath: string; oldDisplayPath: string | null },
>(entries: T[], filter: string): T[] {
  const needle = filter.trim().toLowerCase();
  if (!needle) return entries;
  return entries.filter(
    (entry) =>
      entry.displayPath.toLowerCase().includes(needle) ||
      entry.oldDisplayPath?.toLowerCase().includes(needle),
  );
}
