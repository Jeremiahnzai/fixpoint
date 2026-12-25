import { useEffect, useRef, useState } from "react";
import { AlertTriangle, Info, X } from "lucide-react";
import { cx } from "../lib/cx";
import { TOAST_MS, useToasts, type Toast } from "./stores/toasts";

/**
 * Where toasts appear: bottom right, newest last. The region is always there, so screen readers
 * announce each toast as it's added (politely: they never interrupt).
 */
export function Toaster() {
  const toasts = useToasts((s) => s.toasts);
  return (
    <section aria-label="Notifications" className="fp-toaster">
      <div role="status" aria-live="polite">
        {toasts.length > 0 && (
          <ol className="flex flex-col gap-2">
            {toasts.map((t) => (
              <ToastItem key={t.id} toast={t} />
            ))}
          </ol>
        )}
      </div>
    </section>
  );
}

function ToastItem({ toast }: { toast: Toast }) {
  const dismiss = useToasts((s) => s.dismiss);
  const [held, setHeld] = useState(false);
  const left = useRef(TOAST_MS);

  // Counts down only while not pointed at or focused, so there's time to read it.
  useEffect(() => {
    if (held) return;
    const started = Date.now();
    const id = window.setTimeout(() => dismiss(toast.id), left.current);
    return () => {
      window.clearTimeout(id);
      left.current = Math.max(1_500, left.current - (Date.now() - started));
    };
  }, [held, dismiss, toast.id]);

  const Icon = toast.tone === "warn" ? AlertTriangle : Info;
  return (
    <li
      className={cx("fp-toast", toast.tone === "warn" && "fp-toast-warn")}
      onPointerEnter={() => setHeld(true)}
      onPointerLeave={() => setHeld(false)}
      onFocus={() => setHeld(true)}
      onBlur={() => setHeld(false)}
    >
      <Icon aria-hidden className="fp-toast-icon mt-0.5 size-4 shrink-0" />
      <div className="min-w-0 flex-1">
        <p className="text-sm font-medium text-text">{toast.title}</p>
        {toast.body && <p className="mt-0.5 text-xs text-text-muted">{toast.body}</p>}
      </div>
      <button
        type="button"
        aria-label="Dismiss"
        onClick={() => dismiss(toast.id)}
        className="fp-btn -m-1 inline-flex size-6 shrink-0 items-center justify-center rounded-sm text-text-muted hover:text-text"
      >
        <X aria-hidden className="size-3.5" />
      </button>
    </li>
  );
}
