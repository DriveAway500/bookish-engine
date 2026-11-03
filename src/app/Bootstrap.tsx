import { useEffect, useState } from "react";
import { useBookStore, useProjectStore, useUiConfigStore } from "@/state";
import { MosaicLogo } from "@/shared/ui/misc";
import { AppLayout } from "./AppLayout";
import { ProjectPicker } from "@/shared/layout/ProjectPicker";

type Phase = "booting" | "ready";

/**
 * 1–2 Providers/EventsBridge are mounted above. Here: restore the last project (3–5),
 * otherwise show the picker (6); once a project is open render the app (7).
 */
export function Bootstrap() {
  const info = useProjectStore((s) => s.info);
  const [phase, setPhase] = useState<Phase>("booting");
  const [failed, setFailed] = useState<string | undefined>();

  useEffect(() => {
    let alive = true;
    (async () => {
      const last = useUiConfigStore.getState().lastProjectPath;
      if (last) {
        try {
          await useProjectStore.getState().open(last);
          // selectedFolder is persisted by the structure store; StructureDomain restores its canvas.
        } catch (e) {
          useUiConfigStore.getState().setLastProject(null);
          if (alive) setFailed(`Could not reopen the last project: ${e instanceof Error ? e.message : "unknown error"}`);
        }
      }
      if (alive) setPhase("ready");
    })();
    return () => { alive = false; };
  }, []);

  useEffect(() => { if (info) void useBookStore.getState().load(); }, [info?.path]); // eslint-disable-line react-hooks/exhaustive-deps

  if (phase === "booting") return <div className="flex h-full items-center justify-center bg-bg"><MosaicLogo size={40} /></div>;
  return info ? <AppLayout /> : <ProjectPicker failed={failed} />;
}
