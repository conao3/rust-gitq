import { useQuery } from "@tanstack/react-query";
import { repositoryQuery } from "./graphql";
import { QueryState } from "./components/QueryState";
import type { Branch } from "./components/BranchSelect";
import {
  createRouter,
  createRootRoute,
  createRoute,
  createHashHistory,
  Outlet,
  useNavigate,
  useLocation,
} from "@tanstack/react-router";
import { DirBrowser } from "./components/DirBrowser";
import { Header, type ViewMode } from "./components/Header";
import { FileTree } from "./components/FileTree";
import { FileViewer } from "./components/FileViewer";
import { CommitHistory } from "./components/CommitHistory";
import { BranchCompare } from "./components/BranchCompare";

const rootRoute = createRootRoute({
  component: () => <Outlet />,
});

type IndexSearch = { path?: string };

const indexRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/",
  validateSearch: (search: Record<string, unknown>): IndexSearch => ({
    path: typeof search.path === "string" ? search.path : undefined,
  }),
});

type RepoSearch = { repo: string; ref?: string };

const repoRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/repo",
  validateSearch: (search: Record<string, unknown>): RepoSearch => ({
    repo: typeof search.repo === "string" ? search.repo : "",
    ref: typeof search.ref === "string" ? search.ref : undefined,
  }),
});

type BrowseSearch = { file?: string };

const browseRoute = createRoute({
  getParentRoute: () => repoRoute,
  path: "/browse",
  validateSearch: (search: Record<string, unknown>): BrowseSearch => ({
    file: typeof search.file === "string" ? search.file : undefined,
  }),
});

const historyRoute = createRoute({
  getParentRoute: () => repoRoute,
  path: "/history",
});

type CompareSearch = { base?: string; head?: string };

const compareRoute = createRoute({
  getParentRoute: () => repoRoute,
  path: "/compare",
  validateSearch: (search: Record<string, unknown>): CompareSearch => ({
    base: typeof search.base === "string" ? search.base : undefined,
    head: typeof search.head === "string" ? search.head : undefined,
  }),
});

function IndexPage() {
  const { path } = indexRoute.useSearch();
  const navigate = useNavigate();

  return (
    <DirBrowser
      initialPath={path ?? null}
      onOpenRepo={(repoPath) => {
        void navigate({
          to: "/repo/browse",
          search: { repo: repoPath, ref: undefined, file: undefined },
        });
      }}
    />
  );
}

type RepositoryInfo = {
  currentBranch: string;
  hasWorkingTree: boolean;
  branches: Branch[];
};

function useRepository(repo: string) {
  return useQuery({
    queryKey: ["repository", repo],
    queryFn: () =>
      repositoryQuery<RepositoryInfo>(
        repo,
        `query Repository($repo: String!) {
          repository(path: $repo) {
            currentBranch
            hasWorkingTree
            branches { name reference isHead remote }
          }
        }`,
      ),
    enabled: !!repo,
  });
}

function RepoLayout() {
  const { repo, ref } = repoRoute.useSearch();
  const navigate = useNavigate();
  const location = useLocation();
  const { data, error } = useRepository(repo);
  const goBack = () => {
    const browserPath = repo.split("/").slice(0, -1).join("/") || "/";
    void navigate({
      to: "/",
      search: { path: repo ? browserPath : undefined },
    });
  };

  const viewMode: ViewMode = location.pathname.endsWith("/history")
    ? "history"
    : location.pathname.endsWith("/compare")
      ? "compare"
      : "browse";

  if (!repo || error || !data) {
    return (
      <div className="flex h-screen flex-col bg-neutral-900 text-neutral-200">
        <button type="button" className="self-start px-4 py-2" onClick={goBack}>
          &larr; Back
        </button>
        <QueryState
          error={error ?? (!repo ? new Error("No repository selected") : null)}
        >
          Opening repository…
        </QueryState>
      </div>
    );
  }

  return (
    <div className="flex h-screen flex-col bg-neutral-900 text-neutral-200">
      <Header
        key={repo}
        repoPath={repo}
        branches={data.branches}
        currentBranch={data.currentBranch}
        hasWorkingTree={data.hasWorkingTree}
        currentRef={ref ?? null}
        viewMode={viewMode}
        onBranchChange={(newRef) => {
          if (viewMode === "compare") {
            const search = location.search as { base?: string; head?: string };
            void navigate({
              to: "/repo/compare",
              search: {
                repo,
                ref: newRef,
                base: search.base,
                head: search.head,
              },
            });
          } else if (viewMode === "history") {
            void navigate({
              to: "/repo/history",
              search: { repo, ref: newRef },
            });
          } else {
            void navigate({
              to: "/repo/browse",
              search: { repo, ref: newRef },
            });
          }
        }}
        onChangeRepo={goBack}
        onViewModeChange={(mode) => {
          if (mode === "compare") {
            void navigate({
              to: "/repo/compare",
              search: {
                repo,
                ref,
                base: ref === "__working__" ? "HEAD" : (ref ?? "HEAD"),
                head: data.hasWorkingTree ? "__working__" : undefined,
              },
            });
          } else if (mode === "history") {
            void navigate({
              to: "/repo/history",
              search: { repo, ref: ref === "__working__" ? undefined : ref },
            });
          } else {
            void navigate({
              to: "/repo/browse",
              search: { repo, ref, file: undefined },
            });
          }
        }}
      />
      <Outlet />
    </div>
  );
}

function BrowsePage() {
  const { repo, ref } = repoRoute.useSearch();
  const { file } = browseRoute.useSearch();
  const navigate = useNavigate();

  return (
    <div className="flex min-h-0 flex-1">
      <FileTree
        key={JSON.stringify([repo, ref])}
        repo={repo}
        currentRef={ref ?? null}
        selectedFile={file ?? null}
        onSelectFile={(path) => {
          void navigate({
            to: "/repo/browse",
            search: { repo, ref, file: path },
          });
        }}
      />
      <FileViewer
        repo={repo}
        filePath={file ?? null}
        currentRef={ref ?? null}
      />
    </div>
  );
}

function HistoryPage() {
  const { repo, ref } = repoRoute.useSearch();
  const historyRef = ref === "__working__" ? null : (ref ?? null);
  return (
    <CommitHistory
      key={JSON.stringify([repo, historyRef])}
      repo={repo}
      currentRef={historyRef}
    />
  );
}

function ComparePage() {
  const { repo, ref } = repoRoute.useSearch();
  const { base, head } = compareRoute.useSearch();
  const navigate = useNavigate();
  const { data } = useRepository(repo);
  const effectiveBase =
    base ?? (ref === "__working__" ? "HEAD" : (ref ?? "HEAD"));

  return (
    <BranchCompare
      key={JSON.stringify([repo, effectiveBase, head])}
      repo={repo}
      branches={data?.branches ?? []}
      hasWorkingTree={data?.hasWorkingTree ?? false}
      compareBase={effectiveBase}
      compareHead={head ?? null}
      onBaseChange={(newBase) => {
        void navigate({
          to: "/repo/compare",
          search: { repo, ref, base: newBase, head },
        });
      }}
      onHeadChange={(newHead) => {
        void navigate({
          to: "/repo/compare",
          search: { repo, ref, base, head: newHead },
        });
      }}
    />
  );
}

indexRoute.update({ component: IndexPage });
repoRoute.update({ component: RepoLayout });
browseRoute.update({ component: BrowsePage });
historyRoute.update({ component: HistoryPage });
compareRoute.update({ component: ComparePage });

const routeTree = rootRoute.addChildren([
  indexRoute,
  repoRoute.addChildren([browseRoute, historyRoute, compareRoute]),
]);

export const router = createRouter({
  routeTree,
  history: createHashHistory(),
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
