import { Suspense, useEffect } from "react";
import { PageSkeleton } from "../components/ui/Skeleton";
import { ErrorBoundary } from "./ErrorBoundary";
import { RestartBanner } from "./RestartBanner";
import { findRoute } from "./routes";
import { useRouter } from "./router";
import { Sidebar } from "./Sidebar";
import { TopBar } from "./TopBar";

export function Shell() {
  const path = useRouter((s) => s.path);
  const route = findRoute(path);
  const Page = route.page;

  useEffect(() => {
    document.title = `${route.title} · FixPoint`;
  }, [route.title]);

  return (
    <div className="flex h-full bg-bg">
      <a
        href="#main"
        onClick={(e) => {
          e.preventDefault();
          document.getElementById("main")?.focus();
        }}
        className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-sm focus:bg-surface-2 focus:px-3 focus:py-2"
      >
        Skip to content
      </a>
      <Sidebar activePath={route.path} />
      <div className="flex min-w-0 flex-1 flex-col">
        <TopBar title={route.title} />
        <main id="main" tabIndex={-1} className="flex-1 overflow-y-auto focus:outline-none">
          <div className="mx-auto w-full max-w-[1280px] px-6 py-6">
            <RestartBanner />
            <ErrorBoundary key={route.path}>
              <Suspense fallback={<PageSkeleton />}>
                <Page />
              </Suspense>
            </ErrorBoundary>
          </div>
        </main>
      </div>
    </div>
  );
}
