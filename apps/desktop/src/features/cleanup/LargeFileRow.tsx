import { memo } from "react";
import { Cloud, Disc3, File, FileArchive, FileText, FileVideo, Image, Music, Package, FolderOpen, type LucideIcon } from "lucide-react";
import type { FileKind, LargeFile, UserFolder } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { Button } from "../../components/ui/Button";
import { Tooltip } from "../../components/ui/Tooltip";
import { relativeAge, size } from "./cleanupView";
import { openFolder } from "./openFolder";

const KIND_ICON: Record<FileKind, LucideIcon> = {
  video: FileVideo,
  audio: Music,
  image: Image,
  archive: FileArchive,
  installer: Package,
  diskImage: Disc3,
  document: FileText,
  other: File,
};

export const FOLDER_LABEL: Record<UserFolder, string> = {
  downloads: "Downloads",
  desktop: "Desktop",
  videos: "Videos",
  documents: "Documents",
};

interface LargeFileRowProps {
  file: LargeFile;
  nowS: number;
  maxBytes: number;
  picked: boolean;
  onToggle: (path: string) => void;
}

export const LargeFileRow = memo(function LargeFileRow({ file: f, nowS, maxBytes, picked, onToggle }: LargeFileRowProps) {
  const Icon = KIND_ICON[f.kind];
  const where = [FOLDER_LABEL[f.root], ...f.folder.split(/[\\/]/).filter(Boolean)].join(" › ");
  const modified = f.modifiedUnixS != null ? `Modified ${relativeAge((nowS - f.modifiedUnixS) / 86_400)}` : "Modified date unknown";
  return (
    <li
      className={cx(
        "flex items-center gap-3 rounded-md border px-3 py-2.5 transition-colors",
        picked ? "border-[color-mix(in_oklch,var(--accent)_45%,transparent)] bg-accent-soft" : "border-transparent hover:bg-surface-2",
      )}
    >
      <input
        type="checkbox"
        checked={picked}
        onChange={() => onToggle(f.path)}
        aria-label={`Select ${f.name}`}
        className="size-4 shrink-0 accent-[var(--accent)]"
      />
      <span aria-hidden className="fp-icon-tile size-9">
        <Icon strokeWidth={1.75} className="size-4 text-accent" />
      </span>
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="flex min-w-0 items-center gap-2">
          <span className="truncate text-sm font-medium text-text" title={f.path}>
            {f.name}
          </span>
          {f.inOneDrive && (
            <Tooltip content="Synced by OneDrive: sending it to the Recycle Bin also removes it from OneDrive.">
              <span tabIndex={0} className="inline-flex shrink-0 items-center gap-1 rounded-full border border-border px-1.5 text-[11px] text-text-muted">
                <Cloud aria-hidden className="size-3" />
                OneDrive
              </span>
            </Tooltip>
          )}
        </span>
        <span className="truncate text-xs text-text-muted">
          {where} · {modified}
        </span>
      </div>
      <div className="hidden w-32 shrink-0 flex-col gap-1 sm:flex">
        <span className="text-right text-xs font-medium text-text tabular-nums">{f.bytes != null ? size(f.bytes) : "—"}</span>
        <span className="fp-bar h-1.5" aria-hidden>
          {f.bytes != null && maxBytes > 0 && (
            <span className="fp-bar-fill fp-bar-size" style={{ transform: `scaleX(${Math.max(0.02, Math.min(1, f.bytes / maxBytes))})` }} />
          )}
        </span>
      </div>
      <Button variant="ghost" size="sm" icon={FolderOpen} onClick={() => void openFolder(f.path)} aria-label={`Open the folder holding ${f.name}`}>
        <span className="hidden md:inline">Open folder</span>
      </Button>
    </li>
  );
});
