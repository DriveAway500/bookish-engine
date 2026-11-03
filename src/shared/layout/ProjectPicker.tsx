import { useState } from "react";
import { FolderOpen, GitFork, FilePlus2 } from "lucide-react";
import { useProjectPicker } from "@/hooks";
import { Button } from "@/shared/ui/button";
import { MosaicLogo, Spinner } from "@/shared/ui/misc";
import { CloneDialog } from "./CloneDialog";

/** Full-screen entry point shown while no project is open. */
export function ProjectPicker({ failed }: { failed?: string }) {
  const { openExisting, createNew, loading } = useProjectPicker();
  const [clone, setClone] = useState(false);
  return (
    <main className="flex h-full flex-col items-center justify-center gap-8 bg-bg px-6 text-center">
      <MosaicLogo size={56} />
      <div>
        <h1 className="font-serif text-[34px] font-medium">MosaicPlus</h1>
        <p className="mt-2 max-w-sm text-muted">Assemble your book as a puzzle of pieces. Open a project to begin.</p>
        {failed && <p className="mt-3 text-xs text-danger" role="alert">{failed}</p>}
      </div>
      <div className="flex gap-3">
        <Button variant="primary" size="md" disabled={loading} onClick={() => void openExisting()}>{loading ? <Spinner /> : <FolderOpen size={15} />} Open project</Button>
        <Button disabled={loading} onClick={() => void createNew()}><FilePlus2 size={15} /> Create project</Button>
        <Button disabled={loading} onClick={() => setClone(true)}><GitFork size={15} /> Clone project</Button>
      </div>
      <CloneDialog open={clone} onOpenChange={setClone} />
    </main>
  );
}
