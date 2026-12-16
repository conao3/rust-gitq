import clsx from "clsx";
import { BranchSelect, type Branch } from "./BranchSelect";

export type ViewMode = "browse" | "history" | "compare";

export function Header({
  repoPath,
  branches,
  currentBranch,
  currentRef,
  hasWorkingTree,
  viewMode,
  onBranchChange,
  onChangeRepo,
  onViewModeChange,
}: {
  repoPath: string;
  branches: Branch[];
  currentBranch: string;
  currentRef: string | null;
  hasWorkingTree: boolean;
  viewMode: ViewMode;
  onBranchChange: (ref: string) => void;
  onChangeRepo: () => void;
  onViewModeChange: (mode: ViewMode) => void;
}) {
  const repoName = repoPath.split("/").filter(Boolean).pop() || repoPath;

  return (
    <div className="flex items-center gap-4 border-b border-neutral-700 bg-neutral-800 px-4 py-2">
      <button
        type="button"
        onClick={onChangeRepo}
        className="rounded border border-neutral-600 px-2 py-1 text-sm hover:bg-neutral-700"
      >
        &larr; Back
      </button>
      <span className="font-semibold">{repoName}</span>
      {viewMode !== "compare" && (
        <BranchSelect
          value={currentRef ?? "HEAD"}
          label="Repository ref"
          onChange={onBranchChange}
          branches={branches}
          headLabel={
            currentBranch === "HEAD" ? "HEAD" : `HEAD (${currentBranch})`
          }
          includeWorking={viewMode === "browse" && hasWorkingTree}
        />
      )}
      <nav
        aria-label="Repository views"
        className="flex overflow-hidden rounded border border-neutral-600"
      >
        {(["browse", "history", "compare"] as const).map((mode) => (
          <button
            type="button"
            key={mode}
            aria-current={viewMode === mode ? "page" : undefined}
            onClick={() => onViewModeChange(mode)}
            className={clsx(
              "px-2.5 py-1 text-xs capitalize",
              viewMode === mode
                ? "bg-neutral-600 text-neutral-200"
                : "text-neutral-400 hover:bg-neutral-700",
            )}
          >
            {mode}
          </button>
        ))}
      </nav>
    </div>
  );
}
