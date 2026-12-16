import clsx from "clsx";
import { useState } from "react";
import { useInfiniteQuery } from "@tanstack/react-query";
import { repositoryQuery } from "../graphql";
import { ChangedFiles, useDiffEntries } from "./ChangedFiles";
import { LayoutSelect } from "./BranchCompare";
import { QueryState } from "./QueryState";
import { DiffPanel } from "./DiffViewer";

type CommitDecoration = {
  name: string;
  kind: "LOCAL_BRANCH" | "REMOTE_BRANCH" | "TAG" | "HEAD";
};

type CommitNode = {
  oid: string;
  shortId: string;
  message: string;
  authorName: string;
  authorTime: number;
  parentIds: string[];
  decorations: CommitDecoration[];
};

type CommitLog = {
  commits: CommitNode[];
  hasMore: boolean;
};

const LANE_COLORS = [
  "#4ec9b0",
  "#569cd6",
  "#c586c0",
  "#ce9178",
  "#dcdcaa",
  "#9cdcfe",
  "#d16969",
  "#6a9955",
] as const;

const COL_W = 16;
const ROW_H = 28;

type LaneSegment = {
  fromCol: number;
  toCol: number;
  color: string;
};

type GraphRow = {
  column: number;
  color: string;
  segments: LaneSegment[];
  maxCols: number;
};

function calculateGraph(commits: CommitNode[]): GraphRow[] {
  const activeLanes: (string | null)[] = [];
  let colorIdx = 0;
  const laneColorMap = new Map<string, string>();

  function getColor(oid: string): string {
    if (!laneColorMap.has(oid)) {
      laneColorMap.set(oid, LANE_COLORS[colorIdx % LANE_COLORS.length]);
      colorIdx++;
    }
    return laneColorMap.get(oid)!;
  }

  return commits.map((commit) => {
    let col = activeLanes.indexOf(commit.oid);
    if (col === -1) {
      col = activeLanes.indexOf(null);
      if (col === -1) {
        col = activeLanes.length;
        activeLanes.push(null);
      }
    }

    const commitColor = getColor(commit.oid);
    const segments: LaneSegment[] = [];

    for (let i = 0; i < activeLanes.length; i++) {
      if (i !== col && activeLanes[i] !== null) {
        segments.push({
          fromCol: i,
          toCol: i,
          color: getColor(activeLanes[i]!),
        });
      }
    }

    activeLanes[col] = null;

    if (commit.parentIds.length > 0) {
      // An already-active parent must keep its existing lane.
      const first = commit.parentIds[0];
      const firstLane = activeLanes.indexOf(first);
      if (firstLane === -1) activeLanes[col] = first;
      segments.push({
        fromCol: col,
        toCol: firstLane === -1 ? col : firstLane,
        color: getColor(first),
      });

      for (let p = 1; p < commit.parentIds.length; p++) {
        const parentOid = commit.parentIds[p];
        const existing = activeLanes.indexOf(parentOid);
        if (existing !== -1) {
          segments.push({
            fromCol: col,
            toCol: existing,
            color: getColor(parentOid),
          });
        } else {
          let slot = activeLanes.indexOf(null);
          if (slot === -1) {
            slot = activeLanes.length;
            activeLanes.push(null);
          }
          activeLanes[slot] = parentOid;
          segments.push({
            fromCol: col,
            toCol: slot,
            color: getColor(parentOid),
          });
        }
      }
    }

    while (
      activeLanes.length > 0 &&
      activeLanes[activeLanes.length - 1] === null
    ) {
      activeLanes.pop();
    }

    return {
      column: col,
      color: commitColor,
      segments,
      maxCols: Math.max(activeLanes.length, col + 1),
    };
  });
}

function GraphCell({ row }: { row: GraphRow }) {
  const width = Math.max(row.maxCols, 1) * COL_W + 8;
  const cy = ROW_H / 2;

  return (
    <svg aria-hidden="true" width={width} height={ROW_H} className="shrink-0">
      {row.segments.map((seg, i) => {
        const x1 = seg.fromCol * COL_W + COL_W / 2;
        const x2 = seg.toCol * COL_W + COL_W / 2;
        if (x1 === x2) {
          return (
            <line
              key={i}
              x1={x1}
              y1={0}
              x2={x2}
              y2={ROW_H}
              stroke={seg.color}
              strokeWidth={2}
            />
          );
        }
        return (
          <path
            key={i}
            d={`M${x1},${cy} C${x1},${ROW_H} ${x2},0 ${x2},${cy}`}
            stroke={seg.color}
            strokeWidth={2}
            fill="none"
          />
        );
      })}
      <circle
        cx={row.column * COL_W + COL_W / 2}
        cy={cy}
        r={4}
        fill={row.color}
      />
    </svg>
  );
}

const DECOR_STYLE = {
  LOCAL_BRANCH: "border-green-600 text-green-400",
  REMOTE_BRANCH: "border-red-600 text-red-400",
  TAG: "border-yellow-600 text-yellow-400",
  HEAD: "border-blue-600 text-blue-400",
} as const;

function formatTime(ts: number): string {
  const d = new Date(ts * 1000);
  return (
    d.toLocaleDateString("en-CA") +
    " " +
    d.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })
  );
}

export function CommitHistory({
  repo,
  currentRef,
}: {
  repo: string;
  currentRef: string | null;
}) {
  const [selectedOid, setSelectedOid] = useState<string | null>(null);
  const {
    data,
    fetchNextPage,
    hasNextPage,
    isFetchingNextPage,
    error,
    isLoading,
  } = useInfiniteQuery({
    queryKey: ["commitLog", repo, currentRef],
    queryFn: ({ pageParam }) =>
      repositoryQuery<{ log: CommitLog }>(
        repo,
        `query Log($repo: String!, $ref: String, $skip: Int, $limit: Int) {
            repository(path: $repo) {
              log(ref: $ref, skip: $skip, limit: $limit) {
                commits {
                  oid shortId message authorName authorTime parentIds
                  decorations { name kind }
                }
                hasMore
              }
            }
          }`,
        { ref: currentRef, skip: pageParam, limit: 50 },
      ).then((result) => result.log),
    initialPageParam: 0,
    getNextPageParam: (lastPage, allPages) =>
      lastPage.hasMore
        ? allPages.reduce((acc, page) => acc + page.commits.length, 0)
        : undefined,
  });

  const commits = data?.pages.flatMap((page) => page.commits) ?? [];
  const graphRows = calculateGraph(commits);
  const selectedCommit = commits.find((commit) => commit.oid === selectedOid);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div
        className={clsx(
          "overflow-y-auto",
          selectedCommit ? "h-1/2 shrink-0" : "flex-1",
        )}
      >
        {(isLoading || error || commits.length === 0) && (
          <QueryState error={error}>
            {isLoading ? "Loading history…" : "No commits yet"}
          </QueryState>
        )}
        <table
          aria-label="Commit history"
          className="w-full border-collapse text-sm"
        >
          <tbody>
            {commits.map((commit, i) => (
              <tr
                key={commit.oid}
                onClick={() =>
                  setSelectedOid(selectedOid === commit.oid ? null : commit.oid)
                }
                className={clsx(
                  "cursor-pointer border-b border-neutral-800 hover:bg-neutral-800/50",
                  selectedCommit?.oid === commit.oid && "bg-neutral-800",
                )}
              >
                <td className="w-0 py-0 pl-2 pr-0">
                  {graphRows[i] && <GraphCell row={graphRows[i]} />}
                </td>
                <td className="w-[5.5rem] shrink-0 px-2 py-1 font-mono text-xs text-blue-400">
                  <button
                    type="button"
                    aria-pressed={selectedOid === commit.oid}
                    aria-label={`Show commit ${commit.shortId}: ${commit.message}`}
                    onClick={(event) => {
                      event.stopPropagation();
                      setSelectedOid(
                        selectedOid === commit.oid ? null : commit.oid,
                      );
                    }}
                    className="cursor-pointer rounded px-0.5 underline-offset-2 hover:underline"
                  >
                    {commit.shortId}
                  </button>
                </td>
                <td className="px-2 py-1">
                  <span className="text-neutral-200">{commit.message}</span>
                  {commit.decorations.map((d) => (
                    <span
                      key={`${d.kind}:${d.name}`}
                      className={clsx(
                        "ml-2 inline-block rounded border px-1 py-0 text-xs",
                        DECOR_STYLE[d.kind],
                      )}
                    >
                      {d.name}
                    </span>
                  ))}
                </td>
                <td className="w-40 shrink-0 px-2 py-1 text-right text-xs text-neutral-500">
                  {commit.authorName}
                </td>
                <td className="w-36 shrink-0 px-2 py-1 text-right font-mono text-xs text-neutral-600">
                  {formatTime(commit.authorTime)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        {hasNextPage && (
          <div className="flex justify-center py-3">
            <button
              onClick={() => fetchNextPage()}
              disabled={isFetchingNextPage}
              className="rounded border border-neutral-600 px-4 py-1 text-sm text-neutral-400 hover:bg-neutral-800"
            >
              {isFetchingNextPage ? "Loading..." : "Load More"}
            </button>
          </div>
        )}
      </div>
      {selectedCommit && (
        <CommitDiff
          key={selectedCommit.oid}
          repo={repo}
          commit={selectedCommit}
        />
      )}
    </div>
  );
}

function CommitDiff({ repo, commit }: { repo: string; commit: CommitNode }) {
  const [selectedPath, setSelectedPath] = useState<string | null>(null);
  const [layout, setLayout] = useState<"unified" | "split">("unified");
  const parent = commit.parentIds[0] ?? null;
  const {
    data: entries = [],
    isLoading,
    error,
  } = useDiffEntries(repo, parent, commit.oid, false);
  const selected =
    entries.find((entry) => entry.path === selectedPath) ?? entries[0] ?? null;

  return (
    <section
      aria-label="Commit changes"
      className="flex min-h-0 flex-1 flex-col border-t border-neutral-700"
    >
      <div className="flex items-center gap-3 bg-neutral-800 px-4 py-1.5 text-sm">
        <span className="font-mono text-blue-400">{commit.shortId}</span>
        <span className="text-neutral-300">{commit.message}</span>
        {!parent && (
          <span className="text-xs text-neutral-400">Initial commit</span>
        )}
        <div className="ml-auto">
          <LayoutSelect value={layout} onChange={setLayout} />
        </div>
      </div>
      {error || isLoading || entries.length === 0 ? (
        <QueryState error={error}>
          {isLoading ? "Loading changes…" : "No changed files"}
        </QueryState>
      ) : (
        <div className="flex min-h-0 flex-1">
          <ChangedFiles
            entries={entries}
            selected={selected?.path ?? null}
            onSelect={setSelectedPath}
          />
          <div className="min-w-0 flex-1 overflow-y-auto">
            <DiffPanel
              file={selected}
              repo={repo}
              compareBase={parent}
              compareHead={commit.oid}
              layout={layout}
              hideWhitespace={false}
            />
          </div>
        </div>
      )}
    </section>
  );
}
