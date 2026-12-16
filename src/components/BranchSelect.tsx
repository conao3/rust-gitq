import { ChevronDownIcon } from "lucide-react";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";

export type Branch = {
  name: string;
  reference: string;
  isHead: boolean;
  remote: string | null;
};

export function BranchSelect({
  value,
  onChange,
  branches,
  placeholder,
  label,
  headLabel = "HEAD",
  includeWorking = false,
}: {
  value: string | null;
  onChange: (ref: string) => void;
  branches: Branch[];
  placeholder?: string;
  label: string;
  headLabel?: string;
  includeWorking?: boolean;
}) {
  const localBranches = branches.filter((b) => !b.remote);
  const remoteNames = [
    ...new Set(branches.filter((b) => b.remote).map((b) => b.remote!)),
  ];

  const displayText =
    value === "__working__"
      ? "Working tree"
      : value === "HEAD"
        ? headLabel
        : (branches.find((branch) => branch.reference === value)?.name ??
          (value || placeholder || "Select a ref"));

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          aria-label={`${label}: ${displayText}`}
          className="flex items-center gap-1 rounded border border-neutral-600 bg-neutral-700 px-2 py-1 text-sm hover:bg-neutral-600"
        >
          <span className={value === "__working__" ? "italic" : ""}>
            {displayText}
          </span>
          <ChevronDownIcon className="ml-1 size-3" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        <DropdownMenuItem
          className={value === "HEAD" ? "bg-accent" : ""}
          onSelect={() => onChange("HEAD")}
        >
          {headLabel}
        </DropdownMenuItem>
        {includeWorking && (
          <DropdownMenuItem
            className={value === "__working__" ? "italic bg-accent" : "italic"}
            onSelect={() => onChange("__working__")}
          >
            Working tree
          </DropdownMenuItem>
        )}
        {localBranches.map((b) => (
          <DropdownMenuItem
            key={b.reference}
            className={value === b.reference ? "bg-accent" : ""}
            onSelect={() => onChange(b.reference)}
          >
            {b.name}
          </DropdownMenuItem>
        ))}
        {remoteNames.length > 0 && <DropdownMenuSeparator />}
        {remoteNames.map((remote) => (
          <DropdownMenuSub key={remote}>
            <DropdownMenuSubTrigger>{remote}</DropdownMenuSubTrigger>
            <DropdownMenuSubContent>
              {branches
                .filter((b) => b.remote === remote)
                .map((b) => (
                  <DropdownMenuItem
                    key={b.reference}
                    className={value === b.reference ? "bg-accent" : ""}
                    onSelect={() => onChange(b.reference)}
                  >
                    {b.name.slice(remote.length + 1)}
                  </DropdownMenuItem>
                ))}
            </DropdownMenuSubContent>
          </DropdownMenuSub>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
