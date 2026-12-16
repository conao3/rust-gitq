import clsx from "clsx";
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { repositoryQuery } from "../graphql";
import { BranchSelect, type Branch } from "./BranchSelect";
import { ChangedFiles, useDiffEntries } from "./ChangedFiles";
import { DiffPanel } from "./DiffViewer";
import { QueryState } from "./QueryState";

export function BranchCompare({
  repo,
  branches,
  hasWorkingTree,
  compareBase,
  compareHead,
  onBaseChange,
  onHeadChange,
}: {
  repo: string;
  branches: Branch[];
  hasWorkingTree: boolean;
  compareBase: string;
  compareHead: string | null;
  onBaseChange: (ref: string) => void;
  onHeadChange: (ref: string) => void;
}) {
  const [selectedPath, setSelectedPath] = useState<string | null>(null);
  const [layout, setLayout] = useState<"unified" | "split">("unified");
  const [hideWhitespace, setHideWhitespace] = useState(false);
  const [useMergeBase, setUseMergeBase] = useState(false);

  const mergeBaseRef2 = compareHead === "__working__" ? "HEAD" : compareHead;
  const needsMergeBase =
    useMergeBase && !!mergeBaseRef2 && compareBase !== mergeBaseRef2;
  const mergeBase = useQuery({
    queryKey: ["mergeBase", repo, compareBase, mergeBaseRef2],
    queryFn: () =>
      repositoryQuery<{ mergeBase: string }>(
        repo,
        `query MergeBase($repo: String!, $ref1: String!, $ref2: String!) {
          repository(path: $repo) { mergeBase(ref1: $ref1, ref2: $ref2) }
        }`,
        { ref1: compareBase, ref2: mergeBaseRef2 },
      ).then((data) => data.mergeBase),
    enabled: needsMergeBase,
  });
  const effectiveBase = needsMergeBase ? mergeBase.data : compareBase;
  const sameRef = compareBase === compareHead;
  const canCompare = !!effectiveBase && !sameRef && !!compareHead;
  const diff = useDiffEntries(
    repo,
    effectiveBase ?? null,
    canCompare ? compareHead : null,
    hideWhitespace,
  );
  const entries = diff.data ?? [];
  const selected = entries.find((entry) => entry.path === selectedPath) ?? null;

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-wrap items-center gap-3 border-b border-neutral-700 bg-neutral-800 px-4 py-2 text-sm">
        <BranchSelect
          value={compareBase}
          onChange={onBaseChange}
          branches={branches}
          label="Base ref"
        />
        <span aria-hidden="true" className="text-neutral-500">
          ...
        </span>
        <BranchSelect
          value={compareHead}
          onChange={onHeadChange}
          branches={branches}
          label="Head ref"
          includeWorking={hasWorkingTree}
        />
        {needsMergeBase && mergeBase.data && (
          <span className="font-mono text-xs text-neutral-400">
            base: {mergeBase.data.slice(0, 7)}
          </span>
        )}
        <div className="ml-auto flex items-center gap-3">
          <LayoutSelect value={layout} onChange={setLayout} />
          <label className="flex cursor-pointer items-center gap-1.5 text-xs text-neutral-400">
            <input
              type="checkbox"
              checked={useMergeBase}
              onChange={(event) => setUseMergeBase(event.target.checked)}
              className="accent-neutral-500"
            />
            Merge base
          </label>
          <label className="flex cursor-pointer items-center gap-1.5 text-xs text-neutral-400">
            <input
              type="checkbox"
              checked={hideWhitespace}
              onChange={(event) => setHideWhitespace(event.target.checked)}
              className="accent-neutral-500"
            />
            Hide whitespace
          </label>
        </div>
      </div>
      {needsMergeBase && (mergeBase.isLoading || mergeBase.error) ? (
        <QueryState error={mergeBase.error}>Finding merge base…</QueryState>
      ) : diff.error || diff.isLoading || entries.length === 0 ? (
        <QueryState error={diff.error}>
          {diff.isLoading
            ? "Loading changes…"
            : sameRef
              ? "Same ref selected"
              : canCompare
                ? "No differences"
                : "Select a head ref to compare"}
        </QueryState>
      ) : (
        <div className="flex min-h-0 flex-1">
          <ChangedFiles
            entries={entries}
            selected={selectedPath}
            onSelect={setSelectedPath}
          />
          <div className="min-w-0 flex-1 overflow-y-auto">
            <DiffPanel
              file={selected}
              repo={repo}
              compareBase={effectiveBase ?? null}
              compareHead={compareHead!}
              layout={layout}
              hideWhitespace={hideWhitespace}
            />
          </div>
        </div>
      )}
    </div>
  );
}

export function LayoutSelect({
  value,
  onChange,
}: {
  value: "unified" | "split";
  onChange: (layout: "unified" | "split") => void;
}) {
  return (
    <div
      aria-label="Diff layout"
      role="group"
      className="flex overflow-hidden rounded border border-neutral-600"
    >
      {(["unified", "split"] as const).map((layout) => (
        <button
          key={layout}
          type="button"
          aria-pressed={value === layout}
          onClick={() => onChange(layout)}
          className={clsx(
            "px-2 py-0.5 text-xs capitalize",
            value === layout
              ? "bg-neutral-600 text-neutral-200"
              : "text-neutral-400 hover:bg-neutral-700",
          )}
        >
          {layout}
        </button>
      ))}
    </div>
  );
}
