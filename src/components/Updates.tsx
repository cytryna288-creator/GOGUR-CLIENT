import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { useApp } from "../hooks/useApp";
import { api, type UpdateInfo } from "../services/api";
import { t } from "../services/i18n";
import { Bar } from "./ui";

export function Updates() {
  const { run } = useApp();
  const [info, setInfo] = useState<UpdateInfo | null>(null);
  const [progress, setProgress] = useState<[number, number] | null>(null);
  useEffect(() => {
    const unlisten = listen<[number, number]>("update-progress", (e) => setProgress(e.payload));
    return () => { unlisten.then((f) => f()); };
  }, []);

  return (
    <div className="space-y-3">
      <button className="btn" onClick={() => run(async () => setInfo(await api.checkUpdate()))}>{t("Sprawdź aktualizacje")}</button>
      {info && !info.configured && <p className="text-sm text-muted">{t("Aktualizacje nie są skonfigurowane w tej kompilacji.")}</p>}
      {info?.configured && !info.available && <p className="text-sm">{t("Masz najnowszą wersję")} ({info.current}).</p>}
      {info?.available && (
        <div className="space-y-2">
          <p>{t("Dostępna wersja")}: <b>{info.available}</b></p>
          <p className="whitespace-pre-wrap text-sm text-muted">{info.notes}</p>
          {progress ? (
            <>
              <Bar value={progress[1] ? (progress[0] / progress[1]) * 100 : 5} />
              <p className="text-sm text-muted">{(progress[0] / 1048576).toFixed(1)} MB</p>
              <button className="btn" onClick={() => run(api.cancelUpdate)}>{t("Anuluj")}</button>
            </>
          ) : (
            <button className="btn btn-primary" onClick={async () => { setProgress([0, 0]); await run(api.installUpdate); setProgress(null); }}>{t("Pobierz i zainstaluj")}</button>
          )}
        </div>
      )}
    </div>
  );
}
