import { BookOpen, History, ShieldCheck } from "lucide-react";
import { Card } from "../../components/ui/Card";
import { CapabilityNote } from "../../components/ui/CapabilityNote";
import { EmptyState } from "../../components/ui/EmptyState";

export default function RepairsPage() {
  return (
    <div className="flex flex-col gap-4">
      <CapabilityNote>
        FixPoint only repairs something after you agree. It creates a restore point before anything riskier than a
        simple setting change, and afterwards it re-checks whether the problem is really gone.
      </CapabilityNote>
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <Card title="Recommended">
          <EmptyState icon={ShieldCheck} message="Recommended repairs come from scan findings. Nothing to repair yet." />
        </Card>
        <Card title="Guided">
          <EmptyState icon={BookOpen} message="Step-by-step guides for things FixPoint can't safely do for you." />
        </Card>
        <Card title="History">
          <EmptyState icon={History} message="Repairs from this session will be listed here with their outcome." />
        </Card>
      </div>
    </div>
  );
}
