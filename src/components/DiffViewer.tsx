import { DiffEditor, type DiffEditorProps } from "@monaco-editor/react";
import { useState, useCallback, useLayoutEffect, useRef } from "react";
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
  const [ready, setReady] = useState(false);

  const handleMount = useCallback(() => {
    requestAnimationFrame(() => setReady(true));
  }, []);

  const original = useRepositoryFile(
    repo,
    file && compareBase !== null && file.status !== "ADDED"
      ? (file.oldPath ?? file.path)
      : null,
    compareBase,
  );
  const modified = useRepositoryFile(
    repo,
    file && file.status !== "DELETED" ? file.path : null,
    compareHead,
  );

  if (!file) {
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
    <div className={ready ? "h-full" : "h-full invisible"}>
      <SafeDiffEditor
        original={originalFile?.content ?? ""}
        modified={modifiedFile?.content ?? ""}
        language={getLang(file.displayPath)}
        theme="vs-dark"
        onMount={handleMount}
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
  );
}
