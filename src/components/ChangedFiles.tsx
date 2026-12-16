import clsx from "clsx";
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { repositoryQuery } from "../graphql";
import { filterChangedPaths } from "../lib/filter-paths";

export type DiffEntry = {
  path: string;
  displayPath: string;
  oldPath: string | null;
  oldDisplayPath: string | null;
  status: "ADDED" | "DELETED" | "MODIFIED" | "RENAMED";
  additions: number;
  deletions: number;
};

const STATUS_STYLE = {
  ADDED: "bg-green-900 text-green-300",
  DELETED: "bg-red-900 text-red-300",
  MODIFIED: "bg-yellow-900 text-yellow-300",
  RENAMED: "bg-blue-900 text-blue-300",
} as const;

export function useDiffEntries(
  repo: string,
  base: string | null,
  head: string | null,
  ignoreWhitespace: boolean,
) {
  return useQuery({
    queryKey: ["diff", repo, base, head, ignoreWhitespace],
    queryFn: () =>
      repositoryQuery<{ diff: DiffEntry[] }>(
        repo,
        `query Diff($repo: String!, $base: String, $head: String!, $ignoreWhitespace: Boolean) {
          repository(path: $repo) {
            diff(base: $base, head: $head, ignoreWhitespace: $ignoreWhitespace) {
              path displayPath oldPath oldDisplayPath status additions deletions
            }
          }
        }`,
        { base, head, ignoreWhitespace },
      ).then((result) => result.diff),
    enabled: head !== null,
    refetchInterval: head === "__working__" ? 2000 : false,
  });
}

export function ChangedFiles({
  entries,
  selected,
  onSelect,
}: {
  entries: DiffEntry[];
  selected: string | null;
  onSelect: (path: string) => void;
}) {
  const [filter, setFilter] = useState("");
  const filtered = filterChangedPaths(entries, filter);
  return (
    <aside
      aria-label="Changed files"
      className="w-72 shrink-0 overflow-y-auto border-r border-neutral-700"
    >
      <div className="border-b border-neutral-700 p-2">
        <input
          type="search"
          aria-label="Filter changed files by path"
          className="w-full rounded border border-neutral-600 bg-neutral-900 px-2 py-1 text-sm"
          placeholder="Filter changed files…"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
        />
        {filter.trim() && (
          <p role="status" className="mt-1 text-xs text-neutral-400">
            {filtered.length} of {entries.length} changed files
          </p>
        )}
      </div>
      {filtered.map((entry) => {
        const label = entry.oldDisplayPath
          ? `${entry.oldDisplayPath} → ${entry.displayPath}`
          : entry.displayPath;
        return (
          <button
            type="button"
            key={entry.path}
            title={label}
            aria-current={selected === entry.path ? "true" : undefined}
            onClick={() => onSelect(entry.path)}
            className={clsx(
              "flex w-full cursor-pointer items-center gap-2 px-3 py-1.5 text-left text-sm hover:bg-neutral-800",
              selected === entry.path && "bg-neutral-800",
            )}
          >
            <span
              aria-label={entry.status.toLowerCase()}
              className={clsx(
                "shrink-0 rounded px-1 py-0.5 font-mono text-xs",
                STATUS_STYLE[entry.status],
              )}
            >
              {entry.status[0]}
            </span>
            <span className="min-w-0 flex-1 truncate font-mono text-neutral-300">
              {label}
            </span>
            <span className="shrink-0 text-xs text-green-400">
              +{entry.additions}
            </span>
            <span className="shrink-0 text-xs text-red-400">
              -{entry.deletions}
            </span>
          </button>
        );
      })}
    </aside>
  );
}
