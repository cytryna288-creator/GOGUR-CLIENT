import { Play, Square, X } from "lucide-react";
import { useState } from "react";
import { useApp } from "../hooks/useApp";
import { api } from "../services/api";
import { t } from "../services/i18n";
import { Bar } from "./ui";

const stages: Record<string, string> = {
  account: "Logowanie", version: "Sprawdzanie wersji", java: "Pobieranie Javy", libraries: "Biblioteki",
  assets: "Zasoby gry", loader: "Instalacja loadera", starting: "Uruchamianie",
};

export function PlayButton() {
  const { selected, status, account, settings, run, go } = useApp();
  const [offline, setOffline] = useState(false);

  if (status.state === "preparing") {
    return (
      <div className="w-96 space-y-2">
        <div className="flex justify-between text-sm">
          <span>{t(stages[status.stage] ?? "Uruchamianie")}</span>
          <span className="tabular-nums text-muted">{status.total ? `${status.done}/${status.total}` : ""}</span>
        </div>
        <Bar value={status.total ? (status.done / status.total) * 100 : 5} />
        <button className="btn" onClick={() => run(api.stopGame)}><X size={16} />{t("Anuluj")}</button>
      </div>
    );
  }
  if (status.state === "running") {
    return <button className="btn btn-danger px-8 py-3" onClick={() => run(api.stopGame)}><Square size={18} />{t("Zatrzymaj")}</button>;
  }
  if (!selected) return <button className="btn btn-primary px-8 py-3" onClick={() => go("versions")}>{t("Utwórz pierwszą instalację")}</button>;
  const canOffline = account.offlineAllowed && settings.offlineName !== "";
  return (
    <div className="flex items-center gap-4">
      <button className="btn btn-primary px-12 py-3.5 text-lg font-bold tracking-widest" onClick={() => run(() => api.play(selected.id, offline && canOffline))}>
        <Play size={22} fill="currentColor" />{t("GRAJ")}
      </button>
      {canOffline && (
        <label className="flex items-center gap-2 text-sm text-muted">
          <input type="checkbox" checked={offline} onChange={(e) => setOffline(e.target.checked)} />{t("Graj offline")}
        </label>
      )}
    </div>
  );
}
