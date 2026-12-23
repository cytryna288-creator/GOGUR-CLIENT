import { LogOut, UserRound } from "lucide-react";
import { useState } from "react";
import { PageTitle, Field } from "../components/ui";
import { useApp } from "../hooks/useApp";
import { api, type DeviceCode } from "../services/api";
import { t } from "../services/i18n";

/** The face is the 8×8 area at (8,8) of the skin, plus the hat layer at (40,8). */
export function Avatar({ skin, size }: { skin: string; size: number }) {
  if (!skin) return <div className="grid place-items-center rounded-xl bg-panel" style={{ width: size, height: size }}><UserRound size={size * 0.6} /></div>;
  const layer = (x: number) => ({ backgroundImage: `url(${skin})`, backgroundSize: `${size * 8}px auto`, backgroundPosition: `-${x * size}px -${size}px`, imageRendering: "pixelated" as const });
  return (
    <div className="relative shrink-0 overflow-hidden rounded-xl" style={{ width: size, height: size }}>
      <div className="absolute inset-0" style={layer(1)} /><div className="absolute inset-0" style={layer(5)} />
    </div>
  );
}

export function Account() {
  const { account, settings, update, reload, run } = useApp();
  const [code, setCode] = useState<DeviceCode | null>(null);
  const [name, setName] = useState(settings.offlineName);

  const login = async () => {
    await run(async () => {
      setCode(await api.loginStart());
      await api.loginWait();
    });
    setCode(null);
    await reload();
  };

  return (
    <div className="max-w-2xl space-y-4">
      <PageTitle title={t("Konto")} />
      <section className="card">
        {account.loggedIn ? (
          <div className="flex items-center gap-5">
            <Avatar skin={account.skinUrl} size={72} />
            <div className="mr-auto"><h2 className="text-xl font-bold">{account.name}</h2><p className="text-xs text-muted">{account.uuid}</p></div>
            <button className="btn btn-danger" onClick={async () => { await run(api.logout); await reload(); }}><LogOut size={16} />{t("Wyloguj")}</button>
          </div>
        ) : code ? (
          <div className="text-center">
            <p className="text-muted">{t("Wpisz ten kod na stronie Microsoft:")}</p>
            <p className="my-3 select-text font-mono text-4xl font-bold tracking-widest">{code.user_code}</p>
            <p className="mb-4 select-text text-sm">{code.verification_uri}</p>
            <button className="btn" onClick={() => run(api.loginCancel)}>{t("Anuluj")}</button>
          </div>
        ) : (
          <>
            <button className="btn btn-primary" disabled={!account.loginAvailable} onClick={login}>{t("Zaloguj przez Microsoft")}</button>
            {!account.loginAvailable && <p className="mt-3 text-sm text-muted">{t("Ta kompilacja nie ma skonfigurowanego logowania Microsoft (patrz README).")}</p>}
          </>
        )}
      </section>
      <section className="card">
        <h2 className="font-semibold">{t("Tryb offline")}</h2>
        <p className="mb-3 text-sm text-muted">{t(account.offlineAllowed ? "Działa w grze pojedynczej i na serwerach offline." : "Dostępny dopiero po zalogowaniu kontem, które posiada grę.")}</p>
        <Field label={t("Nazwa gracza offline")}>
          <div className="flex gap-2">
            <input className="field" maxLength={16} disabled={!account.offlineAllowed} value={name} onChange={(e) => setName(e.target.value.replace(/[^A-Za-z0-9_]/g, ""))} />
            <button className="btn" disabled={!account.offlineAllowed || (name !== "" && name.length < 3)} onClick={() => update({ offlineName: name })}>{t("Zapisz")}</button>
          </div>
        </Field>
      </section>
    </div>
  );
}
