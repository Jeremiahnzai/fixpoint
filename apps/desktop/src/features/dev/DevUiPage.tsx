import type { ReactNode } from "react";
import { CapabilityNote } from "../../components/ui/CapabilityNote";
import { ControlsGallery, FeedbackGallery } from "./ControlsGallery";
import { DataGallery } from "./DataGallery";

/** Dev-only component gallery. Everything here is MOCK DATA and is labelled as such. */
export default function DevUiPage() {
  return (
    <div className="flex flex-col gap-8">
      <CapabilityNote>
        UI gallery · every value on this page is mock data · this route only exists in development builds.
      </CapabilityNote>
      <ControlsGallery />
      <DataGallery />
      <FeedbackGallery />
    </div>
  );
}

export function GallerySection({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-3">
      <h2 className="text-xs font-semibold tracking-wide text-text-faint uppercase">{title}</h2>
      {children}
    </section>
  );
}
