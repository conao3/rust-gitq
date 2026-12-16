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
    <div className="flex flex-1 flex-col">
      <div className="border-b border-neutral-700 bg-neutral-800 px-4 py-1.5 text-sm">
        {fileData.displayPath}
      </div>
      <div className="flex-1">
        <Editor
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
