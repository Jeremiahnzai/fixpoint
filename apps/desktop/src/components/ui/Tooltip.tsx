import type { ReactElement, ReactNode } from "react";
import * as T from "@radix-ui/react-tooltip";

interface TooltipProps {
  content: ReactNode;
  children: ReactElement;
  side?: "top" | "right" | "bottom" | "left";
}

/** Accessible tooltip (Radix). Self-contained so components work without an app-level provider. */
export function Tooltip({ content, children, side = "top" }: TooltipProps) {
  return (
    <T.Provider delayDuration={300}>
      <T.Root>
        <T.Trigger asChild>{children}</T.Trigger>
        <T.Portal>
          <T.Content
            side={side}
            sideOffset={6}
            collisionPadding={8}
            className="z-50 max-w-xs rounded-sm border border-border bg-surface-2 px-2.5 py-1.5 text-xs text-text shadow-1"
          >
            {content}
          </T.Content>
        </T.Portal>
      </T.Root>
    </T.Provider>
  );
}
