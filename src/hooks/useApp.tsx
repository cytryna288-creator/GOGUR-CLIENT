import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type Account, type GameStatus, type Instance, type LauncherConfig, type Settings } from "../services/api";
import { setLang } from "../services/i18n";

export type Page = "home" | "versions" | "mods" | "performance" | "youtube" | "discord" | "account" | "settings" | "admin";

type App = {
  settings: Settings; instances: Instance[]; account: Account; config: LauncherConfig; status: GameStatus;
  selected: Instance | undefined; page: Page;
  go: (p: Page) => void;
  update: (patch: Partial<Settings>) => Promise<void>;
  setSettings: (s: Settings) => void;
  reload: () => Promise<void>;
  setConfig: (c: LauncherConfig) => void;
  /** Run an action and show any backend error to the user. Returns false on failure. */
  run: (action: () => Promise<unknown>, success?: string) => Promise<boolean>;
  toast: (text: string, error?: boolean) => void;
};

const Ctx = createContext<App | null>(null);
export const useApp = () => useContext(Ctx)!;

export function AppProvider({ children }: { children: ReactNode }) {
  const [data, setData] = useState<{ settings: Settings; instances: Instance[]; account: Account; config: LauncherConfig } | null>(null);
  const [status, setStatus] = useState<GameStatus>({ state: "idle", instanceId: "", stage: "", done: 0, total: 0, error: null });
  const [page, go] = useState<Page>("home");
  const [message, setMessage] = useState<{ text: string; error: boolean } | null>(null);
  const [fatal, setFatal] = useState("");

  const toast = useCallback((text: string, error = false) => setMessage({ text, error }), []);
  useEffect(() => {
    if (!message) return;
    const id = setTimeout(() => setMessage(null), message.error ? 9000 : 3500);
    return () => clearTimeout(id);
  }, [message]);

  const reload = useCallback(async () => {
    const [settings, instances, account, config] = await Promise.all([api.getSettings(), api.listInstances(), api.account(), api.config()]);
    setData({ settings, instances, account, config });
  }, []);

  useEffect(() => {
    reload().catch((e) => setFatal(String(e)));
    // Hosted news and links; the cached copy stays in use when offline.
    api.refreshConfig().then((config) => setData((d) => d && { ...d, config })).catch(() => {});
    const unlisten = listen<GameStatus>("game-status", (e) => {
      setStatus(e.payload);
      if (e.payload.error) toast(e.payload.error, true);
      if (e.payload.state !== "preparing") reload().catch(() => {});
    });
    api.gameStatus().then(setStatus).catch(() => {});
    return () => { unlisten.then((f) => f()); };
  }, [reload, toast]);

  if (!data) return <div className="grid h-full place-items-center p-10 text-muted">{fatal || "…"}</div>;

  setLang(data.settings.language);
  document.documentElement.dataset.theme = data.settings.theme;

  const run: App["run"] = async (action, success) => {
    try {
      await action();
      if (success) toast(success);
      return true;
    } catch (e) {
      toast(String(e), true);
      return false;
    }
  };
  const value: App = {
    ...data, status, page, go, reload, run, toast,
    selected: data.instances.find((i) => i.id === data.settings.selectedInstance) ?? data.instances[0],
    setSettings: (settings) => setData((d) => d && { ...d, settings }),
    setConfig: (config) => setData((d) => d && { ...d, config }),
    update: async (patch) => {
      const settings = { ...data.settings, ...patch };
      if (await run(() => api.saveSettings(settings))) setData((d) => d && { ...d, settings });
    },
  };
  return (
    <Ctx.Provider value={value}>
      {children}
      {message && (
        <div role="alert" onClick={() => setMessage(null)} className={`enter fixed bottom-5 right-5 z-50 max-w-md whitespace-pre-wrap rounded-xl border bg-bg px-4 py-3 text-sm shadow-2xl ${message.error ? "border-red-500/60" : "border-accent/60"}`}>
          {message.text}
        </div>
      )}
    </Ctx.Provider>
  );
}
