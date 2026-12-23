import { useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { Updates } from "../components/Updates";
import { Field, PageTitle, PathField, RamSlider } from "../components/ui";
import { useApp } from "../hooks/useApp";
import { api } from "../services/api";
import { t } from "../services/i18n";

export function SettingsPage() {
  const { settings, setSettings, update, run, toast } = useApp();
  const [draft, setDraft] = useState(settings);
  const [info, setInfo] = useState<{ version: string; dataDir: string; os: string; arch: string } | null>(null);
  const [total, setTotal] = useState(8192);
  useEffect(() => { api.appInfo().then(setInfo); api.memoryInfo().then((m) => setTotal(m.totalMb)); }, []);
  useEffect(() => setDraft(settings), [settings]);

  return (
    <div className="max-w-2xl space-y-4">
      <PageTitle title={t("Ustawienia")} />
      <section className="card space-y-4">
        <div className="grid grid-cols-2 gap-3">
          <Field label={t("Język")}>
            <select className="field" value={settings.language} onChange={(e) => update({ language: e.target.value as "pl" | "en" })}>
              <option value="pl">Polski</option><option value="en">English</option>
            </select>
          </Field>
          <Field label={t("Motyw")}>
            <select className="field" value={settings.theme} onChange={(e) => update({ theme: e.target.value })}>
              <option value="emerald">Emerald</option><option value="violet">Violet</option><option value="ocean">Ocean</option><option value="light">Light</option>
            </select>
          </Field>
        </div>
        <Field label="RAM"><RamSlider value={draft.ramMb} max={total} onChange={(ramMb) => setDraft({ ...draft, ramMb })} /></Field>
        <Field label={t("Argumenty JVM")}><input className="field" value={draft.jvmArgs} onChange={(e) => setDraft({ ...draft, jvmArgs: e.target.value })} /></Field>
        <PathField directory label={t("Katalog Minecraft (puste = domyślny)")} value={draft.gameDir} onChange={(gameDir) => setDraft({ ...draft, gameDir })} />
        <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={draft.checkUpdates} onChange={(e) => setDraft({ ...draft, checkUpdates: e.target.checked })} />{t("Sprawdzaj aktualizacje przy starcie")}</label>
        <button className="btn btn-primary" onClick={() => update({ ramMb: draft.ramMb, jvmArgs: draft.jvmArgs, gameDir: draft.gameDir, checkUpdates: draft.checkUpdates })}>{t("Zapisz")}</button>
      </section>
      <section className="card"><h2 className="mb-3 font-semibold">{t("Aktualizacje")}</h2><Updates /></section>
      <section className="card flex gap-2">
        <button className="btn" onClick={() => run(async () => toast(`${t("Zwolniono")}: ${((await api.clearCache()) / 1048576).toFixed(1)} MB`))}>{t("Wyczyść cache")}</button>
        <button className="btn btn-danger" onClick={async () => { if (await ask(t("Przywrócić ustawienia domyślne?"), { kind: "warning" })) await run(async () => setSettings(await api.resetSettings())); }}>{t("Resetuj ustawienia")}</button>
      </section>
      <section className="card text-sm">
        <h2 className="mb-2 font-semibold">{t("O launcherze")}</h2>
        <p>Voxel Launcher — {t("Wersja aplikacji")}: <b>{info?.version}</b> ({info?.os}/{info?.arch})</p>
        <p className="select-text break-all text-muted">{t("Dane")}: {info?.dataDir}</p>
        <p className="mt-2 text-muted">NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.</p>
      </section>
    </div>
  );
}
