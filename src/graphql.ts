import { invoke } from "@tauri-apps/api/core";

export async function graphql<T>(
  query: string,
  variables?: Record<string, unknown>,
): Promise<T> {
  const raw = await invoke<string>("graphql", {
    query,
    variables: variables ? JSON.stringify(variables) : null,
  }).catch((error: unknown) => {
    if (error instanceof Error) throw error;
    throw new Error(
      typeof error === "string" ? error : "Could not reach the Git backend",
    );
  });
  const response = JSON.parse(raw);
  if (response.errors?.length) {
    throw new Error(
      response.errors
        .map((error: { message: string }) => error.message)
        .join("; "),
    );
  }
  if (response.data == null) {
    throw new Error("The Git backend returned no data");
  }
  return response.data as T;
}

export async function repositoryQuery<T>(
  repo: string,
  query: string,
  variables?: Record<string, unknown>,
): Promise<T> {
  const result = await graphql<{ repository: T }>(query, {
    ...variables,
    repo,
  });
  return result.repository;
}
