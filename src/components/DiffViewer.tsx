import { DiffEditor, type DiffEditorProps } from "@monaco-editor/react";
import { useBlame } from "./Blame";
import { diffSources } from "../lib/blame";
import { useState, useLayoutEffect, useRef } from "react";
import { useRepositoryFile } from "../lib/repository-file";
import type { DiffEntry } from "./ChangedFiles";
import { QueryState } from "./QueryState";
import { getLang } from "../lib/lang";
import type { editor } from "monaco-editor";

function SafeDiffEditor(props: DiffEditorProps) {
  const editorRef = useRef<editor.IStandaloneDiffEditor | null>(null);

  useLayoutEffect(() => {
    return () => {
      editorRef.current?.setModel(null);
    };
  }, []);

  return (
    <DiffEditor
      {...props}
      onMount={(e, monaco) => {
        editorRef.current = e;
        props.onMount?.(e, monaco);
      }}
    />
  );
}

export function DiffPanel({
  file,
  repo,
  compareBase,
  compareHead,
  layout,
  hideWhitespace,
}: {
  file: DiffEntry | null;
  repo: string;
  compareBase: string | null;
  compareHead: string;
  layout: "unified" | "split";
  hideWhitespace: boolean;
}) {
  const sources = file && diffSources(file, compareBase, compareHead);
  const original = useRepositoryFile(
    repo,
    sources?.original?.path ?? null,
    compareBase,
  );
  const modified = useRepositoryFile(
    repo,
    sources?.modified?.path ?? null,
    compareHead,
  );

  if (!file || !sources) {
    return <QueryState>Select a file to view its diff</QueryState>;
  }

  const error = original.error ?? modified.error;
  if (error || original.isLoading || modified.isLoading) {
    return <QueryState error={error}>Loading diff…</QueryState>;
  }

  const originalFile = original.data;
  const modifiedFile = modified.data;
  if (!originalFile && !modifiedFile) {
    return <QueryState>File content is unavailable</QueryState>;
  }

  if (originalFile?.isBinary || modifiedFile?.isBinary) {
    return (
      <div className="flex flex-1 items-center justify-center text-neutral-500">
        Binary file
      </div>
    );
  }

  return (
    <TextDiff
      key={JSON.stringify([repo, sources])}
      repo={repo}
      sources={sources}
      layout={layout}
      hideWhitespace={hideWhitespace}
      original={originalFile?.content ?? ""}
      modified={modifiedFile?.content ?? ""}
      language={getLang(file.displayPath)}
    />
  );
}

function TextDiff({
  repo,
  sources,
  layout,
  hideWhitespace,
  original,
  modified,
  language,
}: {
  repo: string;
  sources: ReturnType<typeof diffSources>;
  layout: "unified" | "split";
  hideWhitespace: boolean;
  original: string;
  modified: string;
  language: string | undefined;
}) {
  const [ready, setReady] = useState(false);
  const { bind, action } = useBlame(repo);
  return (
    <div className="flex h-full flex-col">
      <div className="flex justify-end border-b border-neutral-700 px-2">
        {action}
      </div>
      <div className={ready ? "min-h-0 flex-1" : "invisible min-h-0 flex-1"}>
        <SafeDiffEditor
          original={original}
          modified={modified}
          language={language}
          theme="vs-dark"
          onMount={(editor) => {
            bind(editor.getOriginalEditor(), sources.original);
            bind(editor.getModifiedEditor(), sources.modified);
            requestAnimationFrame(() => setReady(true));
          }}
          options={{
            readOnly: true,
            minimap: { enabled: false },
            scrollBeyondLastLine: false,
            renderSideBySide: layout === "split",
            ignoreTrimWhitespace: hideWhitespace,
            hideUnchangedRegions: {
              enabled: true,
              contextLineCount: 2,
              minimumLineCount: 1,
              revealLineCount: 10,
            },
          }}
        />
      </div>
    </div>
  );
}
