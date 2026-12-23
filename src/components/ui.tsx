import type { ReactNode } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { t } from "../services/i18n";

export function PageTitle({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="mb-5 flex flex-wrap items-center justify-between gap-3">
      <h1 className="text-2xl font-bold tracking-tight">{title}</h1>
      <div className="flex flex-wrap items-center gap-2">{children}</div>
    </div>
  );
}

export function Field({ label, children }: { label: string; children: ReactNode }) {
  return <label className="block"><span className="label">{label}</span>{children}</label>;
}

export function PathField({ label, value, directory, onChange }: { label: string; value: string; directory: boolean; onChange: (v: string) => void }) {
  return (
    <Field label={label}>
      <div className="flex gap-2">
        <input className="field" value={value} onChange={(e) => onChange(e.target.value)} />
        <button type="button" className="btn" onClick={async () => { const p = await open({ directory, multiple: false }); if (p) onChange(p); }}>{t("Wybierz")}</button>
      </div>
    </Field>
  );
}

export function Bar({ value }: { value: number }) {
  return (
    <div className="h-2 overflow-hidden rounded-full bg-line">
      <div className="h-full rounded-full bg-accent transition-all duration-300" style={{ width: `${Math.min(100, Math.max(0, value))}%` }} />
    </div>
  );
}

export function RamSlider({ value, max, onChange }: { value: number; max: number; onChange: (v: number) => void }) {
  return (
    <div className="flex items-center gap-3">
      <input type="range" aria-label="RAM" className="w-full accent-(--accent)" min={1024} max={Math.max(2048, max)} step={512} value={value} onChange={(e) => onChange(Number(e.target.value))} />
      <b className="w-20 text-right text-sm tabular-nums">{(value / 1024).toFixed(1)} GB</b>
    </div>
  );
}

export function InstanceSelect({ value, instances, onChange }: { value: string; instances: { id: string; name: string; mcVersion: string; loader: string }[]; onChange: (id: string) => void }) {
  return (
    <select aria-label={t("Instalacja")} className="field w-64" value={value} onChange={(e) => onChange(e.target.value)}>
      {instances.map((i) => <option key={i.id} value={i.id}>{i.name} · {i.mcVersion} {i.loader}</option>)}
    </select>
  );
}
