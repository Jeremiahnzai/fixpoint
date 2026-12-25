import { Suspense, useEffect } from "react";
import { PageSkeleton } from "../components/ui/Skeleton";
import { useAmbientMotion } from "./ambient";
import { ErrorBoundary } from "./ErrorBoundary";
import { RestartBanner } from "./RestartBanner";
import { findRoute } from "./routes";
import { useRouter } from "./router";
import { Sidebar } from "./Sidebar";
import { Toaster } from "./Toaster";
import { TopBar } from "./TopBar";

export function Shell() {
  const path = useRouter((s) => s.path);
  const route = findRoute(path);
  const Page = route.page;
  useAmbientMotion();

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
        className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-sm focus:bg-surface-2 focus:shadow-2 focus:px-3 focus:py-2"
      >
        Skip to content
      </a>
      <Sidebar activePath={route.path} />
      {/* One scroll area; the top bar stays pinned over it with a blurred, translucent background. */}
      <div className="relative min-w-0 flex-1 overflow-y-auto">
        <div aria-hidden className="fp-atmosphere" />
        <TopBar title={route.title} />
        <main id="main" tabIndex={-1} className="relative focus:outline-none">
          <div className="mx-auto w-full max-w-[1280px] px-6 pt-6 pb-10">
            <RestartBanner />
            <ErrorBoundary key={route.path}>
              <Suspense fallback={<PageSkeleton />}>
                <div className="fp-page-in">
                  <Page />
                </div>
              </Suspense>
            </ErrorBoundary>
          </div>
        </main>
      </div>
      <Toaster />
    </div>
  );
}
