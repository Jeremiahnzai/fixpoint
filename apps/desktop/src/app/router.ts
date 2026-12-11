import { create } from "zustand";

/** Hash routing: works identically in the browser preview and under Tauri's custom protocol. */
export function pathFromHash(hash: string): string {
  const p = hash.replace(/^#/, "");
  return p.startsWith("/") ? p : "/";
}

export const useRouter = create<{ path: string }>(() => ({
  path: typeof window === "undefined" ? "/" : pathFromHash(window.location.hash),
}));

if (typeof window !== "undefined") {
  window.addEventListener("hashchange", () => useRouter.setState({ path: pathFromHash(window.location.hash) }));
}

export const hrefFor = (path: string): string => `#${path}`;
