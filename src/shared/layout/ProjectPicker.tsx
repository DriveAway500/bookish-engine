import { useEffect, useState } from "react";
import { toast } from "sonner";
import { FolderOpen, GitFork, FilePlus2, X } from "lucide-react";
import { useProjectPicker } from "@/hooks";
import { useProjectStore } from "@/state";
import { Button } from "@/shared/ui/button";
import { MosaicLogo, Spinner } from "@/shared/ui/misc";
import { CloneDialog } from "./CloneDialog";

/** Full-screen entry point shown while no project is open. */
export function ProjectPicker({ failed }: { failed?: string }) {
  const { openExisting, openPath, createNew, loading } = useProjectPicker();
  const recents = useProjectStore((s) => s.recents);
  const refreshRecents = useProjectStore((s) => s.refreshRecentProjects);
  const removeRecent = useProjectStore((s) => s.removeRecentProject);
  const [clone, setClone] = useState(false);

  useEffect(() => { void refreshRecents().catch(() => undefined); }, [refreshRecents]);

  return (
    <main className="flex h-full flex-col items-center justify-center gap-8 overflow-y-auto bg-bg px-6 py-10 text-center">
      <MosaicLogo size={56} />
      <div>
        <h1 className="font-serif text-[34px] font-medium">MosaicPlus</h1>
        <p className="mt-2 max-w-sm text-muted">Assemble your book as a puzzle of pieces. Open a project to begin.</p>
        {failed && <p className="mt-3 text-xs text-danger" role="alert">{failed}</p>}
      </div>
      <div className="flex flex-wrap justify-center gap-3">
        <Button variant="primary" size="md" disabled={loading} onClick={() => void openExisting()}>{loading ? <Spinner /> : <FolderOpen size={15} />} Open project</Button>
        <Button disabled={loading} onClick={() => void createNew()}><FilePlus2 size={15} /> Create project</Button>
        <Button disabled={loading} onClick={() => setClone(true)}><GitFork size={15} /> Clone project</Button>
      </div>
      {recents.length > 0 && (
        <section className="w-full max-w-lg text-left" aria-label="Recent projects">
          <h2 className="mb-2 text-xs font-semibold uppercase tracking-wider text-muted">Recent projects</h2>
          <ul className="divide-y divide-border rounded-card border border-border bg-card">
            {recents.slice(0, 8).map((project) => (
              <li key={project.path} className="flex items-center gap-2 px-3 py-2">
                <button
                  disabled={loading || !project.exists}
                  onClick={() => void openPath(project.path)}
                  className="min-w-0 flex-1 text-left disabled:cursor-not-allowed disabled:opacity-45"
                  title={project.path}
                >
                  <span className="block truncate text-[13px] font-medium">{project.name}</span>
                  <span className="block truncate text-[11px] text-muted">{project.path}{!project.exists ? " · folder not found" : ""}</span>
                </button>
                <button
                  onClick={() => void removeRecent(project.path).catch((error) => toast.error("Could not remove recent project", { description: error instanceof Error ? error.message : String(error) }))}
                  className="rounded p-1.5 text-muted hover:bg-hover hover:text-fg"
                  aria-label={`Remove ${project.name} from recent projects`}
                  title="Remove from recent projects"
                ><X size={13} /></button>
              </li>
            ))}
          </ul>
        </section>
      )}
      <CloneDialog open={clone} onOpenChange={setClone} />
    </main>
  );
}
