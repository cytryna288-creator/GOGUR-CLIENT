import { useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { Bar, InstanceSelect, PageTitle, RamSlider } from "../components/ui";
import { useApp } from "../hooks/useApp";
import { api, type Recommendation } from "../services/api";
import { t } from "../services/i18n";

const numeric: [string, string, number, number][] = [
  ["renderDistance", "Zasięg renderowania", 2, 32], ["simulationDistance", "Zasięg symulacji", 5, 32],
  ["maxFps", "Limit FPS (260 = bez limitu)", 10, 260], ["graphicsMode", "Jakość grafiki (0 szybka, 2 bajeczna)", 0, 2],
  ["particles", "Cząsteczki (0 wszystkie, 2 minimum)", 0, 2], ["biomeBlendRadius", "Płynne przejścia biomów", 0, 7], ["mipmapLevels", "Poziomy mipmap", 0, 4],
];
const toggles: [string, string][] = [["enableVsync", "Synchronizacja pionowa"], ["entityShadows", "Cienie bytów"], ["fullscreen", "Pełny ekran"]];
const presets: [string, Record<string, string>][] = [
  ["Maks. FPS", { renderDistance: "8", simulationDistance: "5", graphicsMode: "0", particles: "2", entityShadows: "false", biomeBlendRadius: "0", enableVsync: "false", maxFps: "260" }],
  ["Zrównoważony", { renderDistance: "12", simulationDistance: "8", graphicsMode: "1", particles: "1", entityShadows: "true", biomeBlendRadius: "2", maxFps: "144" }],
  ["Jakość", { renderDistance: "20", simulationDistance: "12", graphicsMode: "1", particles: "0", entityShadows: "true", biomeBlendRadius: "5" }],
];

export function Performance() {
  const { settings, update, instances, selected, run } = useApp();
  const [mem, setMem] = useState({ totalMb: 0, usedMb: 0, recommendedMb: 4096 });
  const [profiles, setProfiles] = useState<Awaited<ReturnType<typeof api.jvmProfiles>>>([]);
  const [mods, setMods] = useState<Recommendation[]>([]);
  const [options, setOptions] = useState<Record<string, string>>({});
  const [ram, setRam] = useState(settings.ramMb);
  const [busy, setBusy] = useState("");
  const id = selected?.id;

  useEffect(() => {
    const poll = () => api.memoryInfo().then(setMem).catch(() => {});
    poll();
    const timer = setInterval(poll, 2000);
    api.jvmProfiles().then(setProfiles);
    api.recommendedMods().then(setMods);
    return () => clearInterval(timer);
  }, []);
  useEffect(() => {
    setOptions({});
    if (id) api.readOptions(id).then(setOptions).catch(() => {});
  }, [id]);
  useEffect(() => setRam(settings.ramMb), [settings.ramMb]);

  const set = (key: string, value: string) => setOptions((o) => {
    const next = { ...o };
    if (value === "") delete next[key]; else next[key] = value;
    return next;
  });

  return (
    <div className="space-y-4">
      <PageTitle title={t("Wydajność")}>
        {selected && <InstanceSelect value={selected.id} instances={instances} onChange={(v) => update({ selectedInstance: v })} />}
      </PageTitle>
      <section className="card space-y-3">
        <h2 className="font-semibold">{t("Pamięć RAM")}</h2>
        <div className="flex justify-between text-sm text-muted"><span>{t("Zajęte w systemie")}</span><span>{(mem.usedMb / 1024).toFixed(1)} / {(mem.totalMb / 1024).toFixed(1)} GB</span></div>
        <Bar value={mem.totalMb ? (mem.usedMb / mem.totalMb) * 100 : 0} />
        <RamSlider value={ram} max={mem.totalMb} onChange={setRam} />
        <div className="flex items-center gap-2">
          <button className="btn btn-primary" disabled={ram === settings.ramMb} onClick={() => update({ ramMb: ram })}>{t("Zapisz")}</button>
          <button className="btn" onClick={() => update({ ramMb: mem.recommendedMb })}>{t("Zalecane dla gry")}: {(mem.recommendedMb / 1024).toFixed(1)} GB</button>
        </div>
      </section>
      <section className="card">
        <h2 className="mb-3 font-semibold">{t("Profile JVM")}</h2>
        <div className="grid grid-cols-3 gap-3">
          {profiles.map((p) => (
            <div key={p.id} className={`rounded-xl border p-3 ${settings.jvmArgs === p.args ? "border-accent" : "border-line"}`}>
              <h3 className="font-medium">{p.name}</h3>
              <p className="mb-3 mt-1 text-sm text-muted">{p.description}</p>
              <button className="btn" disabled={settings.jvmArgs === p.args} onClick={() => update({ jvmArgs: p.args })}>{t(settings.jvmArgs === p.args ? "Aktywny" : "Użyj")}</button>
            </div>
          ))}
        </div>
      </section>
      {selected && (
        <section className="card">
          <div className="mb-3 flex flex-wrap items-center gap-2">
            <h2 className="mr-auto font-semibold">{t("Grafika gry")}</h2>
            <span className="text-sm text-muted">{t("Profile graficzne")}:</span>
            {presets.map(([name, values]) => <button key={name} className="btn px-3 py-1.5" onClick={() => setOptions((o) => ({ ...o, ...values }))}>{t(name)}</button>)}
          </div>
          <div className="grid grid-cols-2 gap-x-5 gap-y-3">
            {numeric.map(([key, label, min, max]) => (
              <label key={key} className="block"><span className="label">{t(label)}</span>
                <input className="field" type="number" min={min} max={max} placeholder={t("bez zmian")} value={options[key] ?? ""} onChange={(e) => set(key, e.target.value)} />
              </label>
            ))}
            {toggles.map(([key, label]) => (
              <label key={key} className="block"><span className="label">{t(label)}</span>
                <select className="field" value={options[key] ?? ""} onChange={(e) => set(key, e.target.value)}>
                  <option value="">{t("bez zmian")}</option><option value="true">{t("tak")}</option><option value="false">{t("nie")}</option>
                </select>
              </label>
            ))}
          </div>
          <div className="mt-4 flex gap-2">
            <button className="btn btn-primary" disabled={Object.keys(options).length === 0} onClick={() => run(() => api.writeOptions(selected.id, options), t("Zapisano"))}>{t("Zastosuj")}</button>
            <button className="btn" onClick={() => run(async () => { await api.restoreOptions(selected.id); setOptions(await api.readOptions(selected.id)); }, t("Zapisano"))}>{t("Przywróć poprzednie")}</button>
          </div>
        </section>
      )}
      {selected && selected.loader !== "vanilla" && (
        <section className="card">
          <h2 className="mb-3 font-semibold">{t("Polecane mody optymalizacyjne")}</h2>
          {mods.filter((m) => m.loaders.includes(selected.loader)).map((m) => (
            <div key={m.slug} className="flex items-center gap-4 border-t border-line py-3 first:border-0">
              <div className="flex-1"><b>{m.name}</b><p className="text-sm text-muted">{m.description}</p></div>
              <button className="btn" disabled={busy !== ""} onClick={async () => {
                if (!(await ask(`${t("Pobrać z Modrinth i zainstalować")} ${m.name} (${selected.name})?`))) return;
                setBusy(m.slug);
                await run(async () => { const files = await api.installRecommended(selected.id, m.slug); if (!files.length) throw "Ten mod jest już zainstalowany"; }, t("Zapisano"));
                setBusy("");
              }}>{busy === m.slug ? "…" : t("Zainstaluj")}</button>
            </div>
          ))}
        </section>
      )}
      <p className="text-sm text-muted">{t("Licznik FPS pokazuje sama gra po naciśnięciu F3. Zysk zależy od sprzętu — launcher nie obiecuje konkretnych liczb.")}</p>
    </div>
  );
}
