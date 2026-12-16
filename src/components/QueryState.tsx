import type { ReactNode } from "react";

export function QueryState({
  error,
  children,
}: {
  error?: Error | null;
  children?: ReactNode;
}) {
  return (
    <div
      role={error ? "alert" : "status"}
      className="px-4 py-3 text-sm text-neutral-400"
    >
      {error ? error.message : children}
    </div>
  );
}
