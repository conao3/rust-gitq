export type Source = { path: string; ref: string | null };
export type BlameRequest = Source & { start: number; end: number };

export function diffSources(
  file: { path: string; oldPath: string | null; status: string },
  base: string | null,
  head: string,
) {
  return {
    original:
      base !== null && file.status !== "ADDED"
        ? { path: file.oldPath ?? file.path, ref: base }
        : null,
    modified: file.status !== "DELETED" ? { path: file.path, ref: head } : null,
  };
}

export function selectedLines(
  source: Source | null,
  selection: {
    startLineNumber: number;
    endLineNumber: number;
    endColumn: number;
  } | null,
): BlameRequest | null {
  if (!source || !selection) return null;
  const { startLineNumber: start, endLineNumber, endColumn } = selection;
  // Monaco's selection end is exclusive, including for whole-line selections.
  const end =
    endColumn === 1 && endLineNumber > start
      ? endLineNumber - 1
      : endLineNumber;
  return { ...source, start, end };
}
