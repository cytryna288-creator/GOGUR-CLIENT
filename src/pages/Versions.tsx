import { FolderOpen, Pencil, Play, Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { InstanceEditor } from "../components/InstanceEditor";
import { PageTitle } from "../components/ui";
import { useApp } from "../hooks/useApp";
import { api, type Instance } from "../services/api";
import { t } from "../services/i18n";

const blank: Instance = { id: "", name: "", mcVersion: "", loader: "vanilla", loaderVersion: "", gameDir: "", ramMb: null, jvmArgs: "", javaPath: "", lastPlayed: null };

export function Versions() {
  const { instances, selected, settings, status, update, reload, run, go } = useApp();
  const [editing, setEditing] = useState<Instance | null>(null);

  const remove = async (i: Instance) => {
    if (!(await ask(`${t("Usunąć instalację")} „${i.name}”?`, { kind: "warning" }))) return;
    const files = !i.gameDir && (await ask(t("Usunąć też pliki (światy, mody, ustawienia)?"), { kind: "warning" }));
    await run(() => api.deleteInstance(i.id, files));
    await reload();
  };

  return (
    <>
      <PageTitle title={t("Wersje")}>
        <label className="flex items-center gap-2 text-sm text-muted">
          <input type="checkbox" checked={settings.showSnapshots} onChange={(e) => update({ showSnapshots: e.target.checked })} />{t("Pokaż wersje testowe (snapshoty)")}
        </label>
        <button className="btn btn-primary" onClick={() => setEditing(blank)}><Plus size={16} />{t("Nowa instalacja")}</button>
      </PageTitle>
      {instances.length === 0 && <p className="card text-muted">{t("Nie masz jeszcze żadnej instalacji.")}</p>}
      <div className="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-4">
        {instances.map((i) => (
          <article key={i.id} onClick={() => update({ selectedInstance: i.id })} className={`card enter transition hover:-translate-y-0.5 ${selected?.id === i.id ? "border-accent/70" : ""}`}>
            <h2 className="truncate font-semibold">{i.name}</h2>
            <p className="text-sm text-muted">{i.mcVersion} · <span className="capitalize">{i.loader}</span> {i.loaderVersion}</p>
            <p className="text-sm text-muted">RAM: {((i.ramMb ?? settings.ramMb) / 1024).toFixed(1)} GB</p>
            <div className="mt-4 flex gap-2" onClick={(e) => e.stopPropagation()}>
              <button className="btn btn-primary" disabled={status.state !== "idle"} onClick={async () => { await update({ selectedInstance: i.id }); go("home"); await run(() => api.play(i.id, false)); }}><Play size={15} />{t("GRAJ")}</button>
              <button className="btn" aria-label={t("Edytuj")} title={t("Edytuj")} onClick={() => setEditing(i)}><Pencil size={15} /></button>
              <button className="btn" aria-label={t("Folder")} title={t("Folder")} onClick={() => run(() => api.openFolder(i.id))}><FolderOpen size={15} /></button>
              <button className="btn btn-danger ml-auto" aria-label={t("Usuń")} title={t("Usuń")} onClick={() => remove(i)}><Trash2 size={15} /></button>
            </div>
          </article>
        ))}
      </div>
      {editing && <InstanceEditor initial={editing} onClose={() => setEditing(null)} />}
    </>
  );
}
