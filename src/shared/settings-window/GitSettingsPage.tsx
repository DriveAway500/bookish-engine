import { useEffect, useRef, useState } from "react";
import type { FormEvent } from "react";
import { Check, Pencil, Plus, RefreshCw, Trash2, X } from "lucide-react";
import { gitApi } from "@/backend";
import type { GitRemoteConfig } from "@/backend/types";
import { useProjectStore, useUiConfigStore } from "@/state";

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function hasEmbeddedCredentials(url: string): boolean {
  const parsed = url.match(/^([a-z][a-z0-9+.-]*):\/\/([^/?#]*)/i);
  const authority = parsed?.[2];
  if (authority?.includes("@")) {
    const userInfo = authority.slice(0, authority.lastIndexOf("@"));
    const isUsernameOnlySsh = parsed?.[1].toLowerCase().startsWith("ssh") && !userInfo.includes(":");
    if (!isUsernameOnlySsh) return true;
  }
  if (/#.+/.test(url)) return true;
  const query = url.split("?")[1]?.split("#")[0] ?? "";
  return query.split("&").some((part) => /(?:^|[_-])(token|password|passwd|secret|credential|auth)(?:[_-]|$)/i.test(part.split("=")[0]));
}

export function GitSettingsPage() {
  const projectPath = useProjectStore((state) => state.info?.path ?? null);
  const authorName = useUiConfigStore((state) => state.settings.authorName);
  const authorEmail = useUiConfigStore((state) => state.settings.authorEmail);
  const [remoteConfig, setRemoteConfig] = useState<GitRemoteConfig | null>(null);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [editing, setEditing] = useState<string | null>(null);
  const [editUrl, setEditUrl] = useState("");
  const requestId = useRef(0);
  const mutationLock = useRef(false);

  const loadConfig = async (path: string) => {
    const request = ++requestId.current;
    setLoading(true);
    setError(null);
    try {
      const config = await gitApi.remoteConfig();
      // Ignore stale responses after a project switch or a newer refresh request.
      if (request === requestId.current && useProjectStore.getState().info?.path === path) {
        setRemoteConfig(config);
      }
    } catch (loadError) {
      if (request === requestId.current && useProjectStore.getState().info?.path === path) {
        setError(errorMessage(loadError));
        setRemoteConfig(null);
      }
    } finally {
      if (request === requestId.current && useProjectStore.getState().info?.path === path) setLoading(false);
    }
  };

  useEffect(() => {
    requestId.current += 1;
    setRemoteConfig(null);
    setError(null);
    setEditing(null);
    if (!projectPath) {
      setLoading(false);
      setBusy(false);
      return () => { requestId.current += 1; };
    }
    void loadConfig(projectPath);
    return () => {
      requestId.current += 1;
    };
  }, [projectPath]);

  const mutate = async (operation: () => Promise<void>) => {
    if (!projectPath || mutationLock.current) return;
    // Serialize remote mutations to avoid overlapping Git configuration writes.
    mutationLock.current = true;
    setBusy(true);
    setError(null);
    try {
      await operation();
      if (useProjectStore.getState().info?.path === projectPath) await loadConfig(projectPath);
    } catch (mutationError) {
      if (useProjectStore.getState().info?.path === projectPath) setError(errorMessage(mutationError));
    } finally {
      mutationLock.current = false;
      setBusy(false);
    }
  };

  const addRemote = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!name.trim() || !url.trim()) {
      setError("Enter both a remote name and URL.");
      return;
    }
    if (name !== name.trim() || url !== url.trim()) {
      setError("Remote names and URLs cannot begin or end with whitespace.");
      return;
    }
    if (remoteConfig?.remotes.some((remote) => remote.name === name)) {
      setError(`A remote named “${name}” already exists.`);
      return;
    }
    if (hasEmbeddedCredentials(url)) {
      setError("Remove embedded credentials from the URL and configure Git authentication separately.");
      return;
    }
    await mutate(async () => {
      await gitApi.addRemote(name, url);
      setName("");
      setUrl("");
    });
  };

  const saveRemoteUrl = async (remoteName: string) => {
    if (!editUrl.trim()) {
      setError("Remote URL cannot be empty.");
      return;
    }
    if (editUrl !== editUrl.trim()) {
      setError("Remote URLs cannot begin or end with whitespace.");
      return;
    }
    if (hasEmbeddedCredentials(editUrl)) {
      setError("Remove embedded credentials from the URL and configure Git authentication separately.");
      return;
    }
    await mutate(async () => {
      await gitApi.setRemoteUrl(remoteName, editUrl);
      setEditing(null);
      setEditUrl("");
    });
  };

  const removeRemote = async (remoteName: string) => {
    if (!window.confirm(`Remove the “${remoteName}” remote from this repository?`)) return;
    await mutate(() => gitApi.removeRemote(remoteName));
  };

  const updateIdentity = (nextName: string, nextEmail: string) => {
    useProjectStore.getState().updateAuthorIdentity(nextName, nextEmail);
  };

  return (
    <main className="scroll-y min-w-0 flex-1 px-7 py-6 max-[560px]:px-4 max-[560px]:py-4" aria-label="Git settings">
      <header className="mb-7">
        <h1 className="font-serif text-[23px] font-medium leading-tight text-fg">Git</h1>
        <p className="mt-1 text-xs text-muted">Configure your commit identity and repository remotes.</p>
      </header>

      <section className="mb-8" aria-labelledby="git-identity-heading">
        <h2 id="git-identity-heading" className="mb-1 border-b border-border pb-2 text-[10.5px] font-semibold uppercase tracking-[0.11em] text-muted">Default commit identity</h2>
        <p className="mb-3 mt-2 text-[11.5px] leading-relaxed text-muted">Used as your global default identity for new commits. These values are stored in MosaicPlus preferences, not in this repository.</p>
        <div className="grid grid-cols-2 gap-3 max-[560px]:grid-cols-1">
          <label className="flex min-w-0 flex-col gap-1.5 text-[11px] font-medium text-fg">
            Name
            <input value={authorName} onChange={(event) => updateIdentity(event.currentTarget.value, authorEmail)} className="h-8 min-w-0 rounded-input border border-border bg-field px-2.5 text-xs text-fg outline-none focus:border-accent" autoComplete="name" />
          </label>
          <label className="flex min-w-0 flex-col gap-1.5 text-[11px] font-medium text-fg">
            Email
            <input type="email" value={authorEmail} onChange={(event) => updateIdentity(authorName, event.currentTarget.value)} className="h-8 min-w-0 rounded-input border border-border bg-field px-2.5 text-xs text-fg outline-none focus:border-accent" autoComplete="email" />
          </label>
        </div>
      </section>

      <section aria-labelledby="git-remotes-heading">
        <div className="mb-1 flex items-center justify-between gap-3 border-b border-border pb-2">
          <h2 id="git-remotes-heading" className="text-[10.5px] font-semibold uppercase tracking-[0.11em] text-muted">Repository remotes</h2>
          {projectPath && (
            <button type="button" title="Refresh remotes" aria-label="Refresh remotes" disabled={loading || busy} onClick={() => void loadConfig(projectPath)} className="flex h-7 w-7 items-center justify-center rounded-input text-muted hover:bg-hover hover:text-fg disabled:opacity-50">
              <RefreshCw size={13} className={loading ? "animate-spin" : ""} />
            </button>
          )}
        </div>
        {!projectPath ? (
          <p className="py-4 text-xs leading-relaxed text-muted">Open a project to configure its repository remotes.</p>
        ) : loading && !remoteConfig ? (
          <p className="py-4 text-xs text-muted" role="status">Loading repository remotes…</p>
        ) : (
          <>
            {remoteConfig?.default_is_valid === false && (
              <p className="my-3 border-l-2 border-amber-500 px-3 py-2 text-xs text-fg" role="alert">
                The configured default remote “{remoteConfig.explicit_default}” no longer exists. Choose a valid remote below.
              </p>
            )}
            {remoteConfig?.remotes.length ? (
              <div className="divide-y divide-border">
                {remoteConfig.remotes.map((remote) => (
                  <div key={remote.name} className="py-3">
                    <div className="flex min-w-0 items-start gap-3">
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
                          <span className="text-xs font-semibold text-fg">{remote.name}</span>
                          {remote.name === remoteConfig.effective_default && <span className="text-[10px] text-accent">Default for push and pull</span>}
                          {remote.contains_credentials && <span className="text-[10px] text-amber-700 dark:text-amber-300">URL sanitized</span>}
                        </div>
                        {editing === remote.name ? (
                          <>
                            {remote.contains_credentials && <p className="mt-1 text-[10.5px] text-amber-700 dark:text-amber-300">Saving will replace the original URL, which contains embedded credentials, with the URL entered here.</p>}
                            <div className="mt-2 flex gap-2">
                              <input value={editUrl} onChange={(event) => setEditUrl(event.currentTarget.value)} aria-label={`New URL for ${remote.name}`} className="h-8 min-w-0 flex-1 rounded-input border border-border bg-field px-2.5 text-xs text-fg outline-none focus:border-accent" autoFocus />
                              <button type="button" aria-label="Save remote URL" title="Save URL" disabled={busy} onClick={() => void saveRemoteUrl(remote.name)} className="flex h-8 w-8 shrink-0 items-center justify-center rounded-input text-accent hover:bg-hover disabled:opacity-50"><Check size={14} /></button>
                              <button type="button" aria-label="Cancel editing remote URL" title="Cancel" onClick={() => setEditing(null)} className="flex h-8 w-8 shrink-0 items-center justify-center rounded-input text-muted hover:bg-hover"><X size={14} /></button>
                            </div>
                          </>
                        ) : (
                          <p className="mt-1 break-all font-mono text-[11px] text-muted">{remote.url}</p>
                        )}
                      </div>
                      <div className="flex shrink-0 items-center gap-1">
                        <button type="button" title="Edit remote URL" aria-label={`Edit ${remote.name} URL`} disabled={busy} onClick={() => { setEditing(remote.name); setEditUrl(""); setError(null); }} className="flex h-7 w-7 items-center justify-center rounded-input text-muted hover:bg-hover hover:text-fg disabled:opacity-50"><Pencil size={13} /></button>
                        <button type="button" title="Remove remote" aria-label={`Remove ${remote.name}`} disabled={busy} onClick={() => void removeRemote(remote.name)} className="flex h-7 w-7 items-center justify-center rounded-input text-muted hover:bg-hover hover:text-red-600 disabled:opacity-50"><Trash2 size={13} /></button>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            ) : (
              <p className="py-4 text-xs text-muted">No remotes are configured for this repository.</p>
            )}

            <label className="mt-3 flex max-w-sm flex-col gap-1.5 text-[11px] font-medium text-fg">
              Default remote for push and pull
              <select value={remoteConfig?.effective_default ?? ""} disabled={busy || !remoteConfig?.remotes.length} onChange={(event) => { const selectedRemote = event.currentTarget.value; void mutate(() => gitApi.setDefaultRemote(selectedRemote)); }} className="h-8 rounded-input border border-border bg-field px-2.5 text-xs text-fg outline-none focus:border-accent disabled:opacity-50">
                {!remoteConfig?.effective_default && <option value="">No default remote</option>}
                {remoteConfig?.remotes.map((remote) => <option key={remote.name} value={remote.name}>{remote.name}{remote.name === "origin" && !remoteConfig.explicit_default ? " (fallback)" : ""}</option>)}
              </select>
            </label>

            <form onSubmit={(event) => void addRemote(event)} className="mt-5 border-t border-border pt-4">
              <h3 className="mb-2 text-xs font-medium text-fg">Add remote</h3>
              <div className="grid grid-cols-[minmax(90px,0.65fr)_minmax(0,1.8fr)_auto] gap-2 max-[560px]:grid-cols-1">
                <input value={name} onChange={(event) => setName(event.currentTarget.value)} placeholder="Name" aria-label="New remote name" disabled={busy} className="h-8 min-w-0 rounded-input border border-border bg-field px-2.5 text-xs text-fg outline-none focus:border-accent" />
                <input value={url} onChange={(event) => setUrl(event.currentTarget.value)} placeholder="URL or local path" aria-label="New remote URL" disabled={busy} className="h-8 min-w-0 rounded-input border border-border bg-field px-2.5 text-xs text-fg outline-none focus:border-accent" />
                <button type="submit" disabled={busy} className="inline-flex h-8 items-center justify-center gap-1.5 rounded-input bg-accent px-3 text-xs font-medium text-white hover:opacity-90 disabled:opacity-50"><Plus size={13} />Add</button>
              </div>
              <p className="mt-1.5 text-[10.5px] text-faint">HTTPS, SSH/SCP-style URLs, and local repository paths are supported. Credentials in URLs are not accepted.</p>
            </form>
          </>
        )}
        {error && <p className="mt-3 border-l-2 border-red-500 px-3 py-2 text-xs text-fg" role="alert">{error}</p>}
        {busy && <p className="mt-2 text-[11px] text-muted" role="status">Saving Git settings…</p>}
      </section>
    </main>
  );
}
