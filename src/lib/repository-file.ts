import { useQuery } from "@tanstack/react-query";
import { repositoryQuery } from "../graphql";

type FileContent = {
  displayPath: string;
  content: string;
  size: number;
  isBinary: boolean;
};

export function useRepositoryFile(
  repo: string,
  path: string | null,
  ref: string | null,
) {
  return useQuery({
    queryKey: ["file", repo, path, ref],
    queryFn: () =>
      repositoryQuery<{ file: FileContent | null }>(
        repo,
        `query File($repo: String!, $path: String!, $ref: String) {
          repository(path: $repo) { file(path: $path, ref: $ref) { displayPath content size isBinary } }
        }`,
        { path, ref },
      ).then((data) => data.file),
    enabled: path !== null,
    refetchInterval: ref === "__working__" ? 2000 : false,
  });
}
