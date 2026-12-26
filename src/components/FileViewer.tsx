import { useBlame } from "./Blame";
import Editor from "@monaco-editor/react";
import { useRepositoryFile } from "../lib/repository-file";
import { QueryState } from "./QueryState";
import { getLang } from "../lib/lang";

export function FileViewer({
  repo,
  filePath,
  currentRef,
}: {
  repo: string;
  filePath: string | null;
  currentRef: string | null;
}) {
  const {
    data: fileData,
    isLoading,
    error,
  } = useRepositoryFile(repo, filePath, currentRef);

  if (!filePath) {
    return (
      <div className="flex flex-1 items-center justify-center text-neutral-500">
        Select a file to view
      </div>
    );
  }

  if (isLoading || error || !fileData) {
    return (
      <QueryState error={error}>
        {isLoading ? "Loading file…" : "File not found at this ref"}
      </QueryState>
    );
  }

  if (fileData.isBinary) {
    return (
      <div className="flex flex-1 items-center justify-center text-neutral-500">
        Binary file
      </div>
    );
  }

  return (
    <TextFile
      key={JSON.stringify([repo, filePath, currentRef])}
      repo={repo}
      filePath={filePath}
      currentRef={currentRef}
      fileData={fileData}
    />
  );
}

function TextFile({
  repo,
  filePath,
  currentRef,
  fileData,
}: {
  repo: string;
  filePath: string;
  currentRef: string | null;
  fileData: { displayPath: string; content: string };
}) {
  const { bind, action } = useBlame(repo);
  return (
    <div className="flex flex-1 flex-col">
      <div className="flex items-center justify-between border-b border-neutral-700 bg-neutral-800 px-4 py-1.5 text-sm">
        <span className="truncate">{fileData.displayPath}</span>
        {action}
      </div>
      <div className="flex-1">
        <Editor
          onMount={(editor) =>
            bind(editor, { path: filePath, ref: currentRef })
          }
          value={fileData.content}
          language={getLang(fileData.displayPath)}
          theme="vs-dark"
          options={{
            readOnly: true,
            minimap: { enabled: false },
            scrollBeyondLastLine: false,
          }}
        />
      </div>
    </div>
  );
}
