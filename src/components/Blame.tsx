import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import type { editor } from "monaco-editor";
import { repositoryQuery } from "../graphql";
import { selectedLines, type BlameRequest, type Source } from "../lib/blame";
import { QueryState } from "./QueryState";

type Origin = {
  lines: number[];
  commit: {
    oid: string;
    shortId: string;
    message: string;
    authorName: string;
    authorEmail: string;
    authorTime: number;
  } | null;
  patch: string;
};

export function useBlame(repo: string) {
  const [selection, setSelection] = useState<BlameRequest | null>(null);
  const [request, setRequest] = useState<BlameRequest | null>(null);

  function bind(editor: editor.IStandaloneCodeEditor, source: Source | null) {
    const read = () => selectedLines(source, editor.getSelection());
    const update = () => setSelection(read());
    editor.onDidFocusEditorText(update);
    editor.onDidChangeCursorSelection(() => {
      if (editor.hasTextFocus()) update();
    });
    if (source) {
      editor.addAction({
        id: "gitq.blame",
        label: "Show originating commit diff",
        contextMenuGroupId: "navigation",
        run: () => setRequest(read()),
      });
    }
  }

  const action = (
    <>
      <button
        type="button"
        disabled={!selection}
        title="Place the cursor on a line or select up to 100 lines"
        className="shrink-0 rounded px-2 py-1 text-xs text-blue-300 hover:bg-neutral-700 disabled:text-neutral-500"
        onClick={() => setRequest(selection)}
      >
        {selection
          ? `Blame ${selection.start === selection.end ? "line " + selection.start : "lines " + selection.start + "-" + selection.end}`
          : "Select lines to blame"}
      </button>
      {request && (
        <BlameDialog
          repo={repo}
          request={request}
          close={() => setRequest(null)}
        />
      )}
    </>
  );
  return { bind, action };
}

function BlameDialog({
  repo,
  request,
  close,
}: {
  repo: string;
  request: BlameRequest;
  close: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [index, setIndex] = useState(0);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  const { data, error } = useQuery({
    queryKey: ["blame", repo, request],
    queryFn: () =>
      repositoryQuery<{ blame: Origin[] }>(
        repo,
        `query Blame($repo: String!, $path: String!, $ref: String, $start: Int!, $end: Int!) {
        repository(path: $repo) {
          blame(path: $path, ref: $ref, start: $start, end: $end) {
            lines patch
            commit { oid shortId message authorName authorEmail authorTime }
          }
        }
      }`,
        request,
      ).then((result) => result.blame),
    retry: false,
    gcTime: 0,
    refetchOnWindowFocus: false,
  });
  const origin = data?.[index];
  const commit = origin?.commit;
  return (
    <dialog
      ref={dialog}
      aria-label="Originating commit diff"
      onClose={close}
      className="m-auto h-[85vh] w-[90vw] rounded-lg border border-neutral-600 bg-neutral-900 text-sm text-neutral-200 backdrop:bg-black/60"
    >
      <div className="flex h-full flex-col">
        <div className="flex items-center gap-3 border-b border-neutral-700 p-3">
          <button
            type="button"
            className="rounded bg-neutral-700 px-3 py-1 hover:bg-neutral-600"
            onClick={() => dialog.current?.close()}
          >
            Back
          </button>
          <strong>Originating commit</strong>
          {data && data.length > 1 && (
            <select
              aria-label="Commit by line"
              className="min-w-0 max-w-[50%] bg-neutral-800 p-1"
              value={index}
              onChange={(e) => setIndex(Number(e.target.value))}
            >
              {data.map(({ lines, commit }, i) => (
                <option key={i} value={i}>
                  {commit?.shortId ?? "Uncommitted"} (lines {lines.join(", ")})
                </option>
              ))}
            </select>
          )}
        </div>
        {!origin ? (
          <QueryState error={error}>Loading commit diff…</QueryState>
        ) : !commit ? (
          <QueryState>These lines have uncommitted changes.</QueryState>
        ) : (
          <>
            <div className="break-words border-b border-neutral-700 p-3">
              <h2 className="font-semibold">{commit.message}</h2>
              <div>
                {commit.authorName} &lt;{commit.authorEmail}&gt; on{" "}
                {new Date(commit.authorTime * 1000).toLocaleString()}
              </div>
              <code className="text-xs text-neutral-400">{commit.oid}</code>
            </div>
            <pre key={commit.oid} className="flex-1 overflow-auto p-3 text-xs">
              {origin.patch || "No changes in this commit"}
            </pre>
          </>
        )}
      </div>
    </dialog>
  );
}
