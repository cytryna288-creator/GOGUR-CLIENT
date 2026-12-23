import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { useApp } from "../hooks/useApp";
import { api, type Instance, type Loader } from "../services/api";
import { t } from "../services/i18n";
import { Field, PathField } from "./ui";

export function InstanceEditor({ initial, onClose }: { initial: Instance; onClose: () => void }) {
  const { run, reload, update, toast } = useApp();
  const [inst, set] = useState(initial);
  const [versions, setVersions] = useState<string[]>(initial.mcVersion ? [initial.mcVersion] : []);
  const [loaderList, setLoaderList] = useState<string[]>([]);
  const patch = (p: Partial<Instance>) => set((i) => ({ ...i, ...p }));

  useEffect(() => {
    api.gameVersions().then((list) => {
      const ids = list.map((v) => v.id);
      if (initial.mcVersion && !ids.includes(initial.mcVersion)) ids.unshift(initial.mcVersion);
      setVersions(ids);
      set((i) => (i.mcVersion ? i : { ...i, mcVersion: ids[0] ?? "" }));
    }).catch((e) => toast(String(e), true));
  }, [initial.mcVersion, toast]);

  useEffect(() => {
    setLoaderList([]);
    if (inst.loader === "vanilla" || !inst.mcVersion) return;
    let current = true;
    api.loaderVersions(inst.loader, inst.mcVersion).then((list) => {
      if (!current) return;
      setLoaderList(list);
      set((i) => (list.includes(i.loaderVersion) ? i : { ...i, loaderVersion: list[0] ?? "" }));
    }).catch((e) => { if (current) { patch({ loaderVersion: "" }); toast(String(e), true); } });
    return () => { current = false; };
  }, [inst.loader, inst.mcVersion, toast]);

  const save = async () => {
    const ok = await run(async () => {
      const saved = await api.saveInstance({ ...inst, name: inst.name.trim() || `${inst.loader} ${inst.mcVersion}` });
      await reload();
      await update({ selectedInstance: saved.id });
    });
    if (ok) onClose();
  };

  // A portal: the animated page wrapper would otherwise become the containing block of `fixed`.
  return createPortal(
    <div className="fixed inset-0 z-40 grid place-items-center bg-black/60 p-6 backdrop-blur-sm">
      <form className="enter max-h-full w-full max-w-xl space-y-3 overflow-auto rounded-2xl border border-line bg-bg p-6" onSubmit={(e) => { e.preventDefault(); save(); }}>
        <h2 className="text-lg font-bold">{initial.id ? t("Edytuj") : t("Nowa instalacja")}</h2>
        <Field label={t("Nazwa")}><input autoFocus className="field" maxLength={64} value={inst.name} onChange={(e) => patch({ name: e.target.value })} /></Field>
        <div className="grid grid-cols-2 gap-3">
          <Field label={t("Wersja Minecrafta")}>
            <select className="field" value={inst.mcVersion} onChange={(e) => patch({ mcVersion: e.target.value })}>
              {versions.map((v) => <option key={v}>{v}</option>)}
            </select>
          </Field>
          <Field label={t("Loader")}>
            <select className="field" value={inst.loader} onChange={(e) => patch({ loader: e.target.value as Loader, loaderVersion: "" })}>
              {["vanilla", "fabric", "forge", "neoforge", "quilt"].map((v) => <option key={v}>{v}</option>)}
            </select>
          </Field>
        </div>
        {inst.loader !== "vanilla" && (
          <Field label={t("Wersja loadera")}>
            <select className="field" value={inst.loaderVersion} onChange={(e) => patch({ loaderVersion: e.target.value })}>
              {(loaderList.length ? loaderList : [inst.loaderVersion]).map((v) => <option key={v}>{v}</option>)}
            </select>
          </Field>
        )}
        <PathField directory label={t("Katalog gry (puste = automatyczny)")} value={inst.gameDir} onChange={(gameDir) => patch({ gameDir })} />
        <Field label={t("RAM (puste = globalny)")}>
          <input className="field" type="number" min={512} max={65536} step={512} placeholder="MB" value={inst.ramMb ?? ""} onChange={(e) => patch({ ramMb: e.target.value ? Number(e.target.value) : null })} />
        </Field>
        <Field label={t("Argumenty JVM")}><input className="field" value={inst.jvmArgs} onChange={(e) => patch({ jvmArgs: e.target.value })} /></Field>
        <PathField directory={false} label={t("Własna Java (opcjonalnie)")} value={inst.javaPath} onChange={(javaPath) => patch({ javaPath })} />
        <div className="flex justify-end gap-2 pt-2">
          <button type="button" className="btn" onClick={onClose}>{t("Anuluj")}</button>
          <button className="btn btn-primary" disabled={!inst.mcVersion || (inst.loader !== "vanilla" && !inst.loaderVersion)}>{t("Zapisz")}</button>
        </div>
      </form>
    </div>,
    document.body,
  );
}
