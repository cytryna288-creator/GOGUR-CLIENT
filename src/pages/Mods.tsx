import { AlertTriangle, FolderOpen, Plus, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { InstanceSelect, PageTitle } from "../components/ui";
import { useApp } from "../hooks/useApp";
import { api, type ModFile } from "../services/api";
import { t } from "../services/i18n";

export function Mods() {
  const { instances, selected, update, run, go } = useApp();
  const [mods, setMods] = useState<ModFile[]>([]);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState("all");
  const id = selected?.id;

  const load = useCallback(async () => {
    if (id) await run(async () => setMods(await api.listMods(id)));
    // `run` changes identity on every render; reload only when the installation changes.
  }, [id]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { setMods([]); load(); }, [load]);

  const act = async (action: () => Promise<unknown>) => { await run(action); await load(); };
  const importFiles = (paths: string[]) => id && paths.length > 0 && act(() => api.importMods(id, paths));

  // Drag and drop .jar files onto the window.
  useEffect(() => {
    const unlisten = getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === "drop") importFiles(e.payload.paths);
    });
    return () => { unlisten.then((f) => f()); };
  }, [id]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!selected) return <button className="btn btn-primary" onClick={() => go("versions")}>{t("Utwórz pierwszą instalację")}</button>;

  const shown = mods.filter((m) =>
    `${m.meta.name} ${m.fileName}`.toLowerCase().includes(query.toLowerCase()) &&
    (filter === "all" || (filter === "on" && m.enabled) || (filter === "off" && !m.enabled) || (filter === "bad" && m.issues.length > 0)));

  return (
    <>
      <PageTitle title={t("Mody")}>
        <InstanceSelect value={selected.id} instances={instances} onChange={(v) => update({ selectedInstance: v })} />
        <button className="btn" onClick={() => run(() => api.openFolder(selected.id, "mods"))}><FolderOpen size={16} />mods</button>
        <button className="btn btn-primary" onClick={async () => { const files = await open({ multiple: true, filters: [{ name: "Mod", extensions: ["jar"] }] }); if (files) importFiles(files); }}><Plus size={16} />{t("Importuj .jar")}</button>
      </PageTitle>
      <div className="mb-4 flex gap-2">
        <input className="field" placeholder={t("Szukaj moda…")} value={query} onChange={(e) => setQuery(e.target.value)} />
        <select className="field w-48" value={filter} onChange={(e) => setFilter(e.target.value)}>
          <option value="all">{t("Wszystkie")}</option><option value="on">{t("Włączone")}</option><option value="off">{t("Wyłączone")}</option><option value="bad">{t("Z problemami")}</option>
        </select>
      </div>
      {shown.length === 0 && <p className="card text-muted">{t("Brak modów.")}</p>}
      <ul className="space-y-2">
        {shown.map((m) => (
          <li key={m.fileName} className="card flex items-center gap-4 py-3">
            <input type="checkbox" className="size-4 accent-(--accent)" title={t("Włącz lub wyłącz")} aria-label={t("Włącz lub wyłącz")} checked={m.enabled} onChange={(e) => act(() => api.setModEnabled(selected.id, m.fileName, e.target.checked))} />
            <div className={`min-w-0 flex-1 ${m.enabled ? "" : "opacity-50"}`}>
              <p className="truncate font-semibold">{m.meta.name} <span className="text-sm font-normal text-muted">{m.meta.version} {m.meta.loaders.join(" / ")}</span></p>
              <p className="truncate text-xs text-muted">{m.fileName} · {(m.size / 1048576).toFixed(2)} MB</p>
              {m.issues.map((i, n) => (
                <p key={n} className={`flex items-center gap-1 text-xs ${i.level === "error" ? "text-red-400" : "text-amber-400"}`}><AlertTriangle size={12} />{i.message}</p>
              ))}
            </div>
            {instances.length > 1 && (
              <select aria-label={t("Kopiuj do…")} className="field w-36" value="" onChange={(e) => e.target.value && act(() => api.copyMod(selected.id, e.target.value, m.fileName))}>
                <option value="">{t("Kopiuj do…")}</option>
                {instances.filter((i) => i.id !== selected.id).map((i) => <option key={i.id} value={i.id}>{i.name}</option>)}
              </select>
            )}
            <button className="btn btn-danger" aria-label={t("Usuń")} title={t("Usuń")} onClick={async () => { if (await ask(`${t("Usunąć plik")} ${m.fileName}?`, { kind: "warning" })) act(() => api.removeMod(selected.id, m.fileName)); }}><Trash2 size={15} /></button>
          </li>
        ))}
      </ul>
    </>
  );
}
