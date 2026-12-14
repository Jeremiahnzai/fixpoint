import * as D from "@radix-ui/react-dialog";
import type { ReactNode } from "react";
import { Button } from "../../components/ui/Button";

interface ConfirmDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  children: ReactNode;
  /** States the action, e.g. "Send 3 files to the Recycle Bin". */
  confirmLabel: string;
  onConfirm: () => void;
}

/** A small centred question before anything leaves the user's disk. Cancel is the default focus. */
export function ConfirmDialog({ open, onOpenChange, title, children, confirmLabel, onConfirm }: ConfirmDialogProps) {
  return (
    <D.Root open={open} onOpenChange={onOpenChange}>
      <D.Portal>
        <D.Overlay className="fixed inset-0 z-40 animate-[fp-fade_200ms_var(--ease)_backwards] bg-[var(--scrim)] backdrop-blur-[2px]" />
        <D.Content className="fixed top-1/2 animate-[fp-rise_200ms_var(--ease)_backwards] left-1/2 z-50 flex w-[min(28rem,calc(100vw-2rem))] -translate-x-1/2 -translate-y-1/2 flex-col gap-4 rounded-lg border border-border-strong bg-surface-1 p-5 shadow-2 focus:outline-none">
          <D.Title className="text-base font-semibold text-text">{title}</D.Title>
          <D.Description asChild>
            <div className="flex flex-col gap-2 text-sm text-text-muted">{children}</div>
          </D.Description>
          <div className="flex justify-end gap-2">
            <D.Close asChild>
              <Button variant="ghost">
                Cancel
              </Button>
            </D.Close>
            <Button
              variant="primary"
              onClick={() => {
                onOpenChange(false);
                onConfirm();
              }}
            >
              {confirmLabel}
            </Button>
          </div>
        </D.Content>
      </D.Portal>
    </D.Root>
  );
}
