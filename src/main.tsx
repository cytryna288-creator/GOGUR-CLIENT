import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { Boxes, Gauge, Home as HomeIcon, MessagesSquare, Puzzle, Settings as SettingsIcon, Shield, SquarePlay } from "lucide-react";
import { AppProvider, useApp, type Page } from "./hooks/useApp";
import { Home } from "./pages/Home";
import { Versions } from "./pages/Versions";
import { Mods } from "./pages/Mods";
import { Performance } from "./pages/Performance";
import { Discord, YouTube } from "./pages/Community";
import { Account, Avatar } from "./pages/Account";
import { SettingsPage } from "./pages/Settings";
import { Admin } from "./pages/Admin";
import { api } from "./services/api";
import { t } from "./services/i18n";
import icon from "./assets/icon.png";
import "./styles/index.css";

const nav: [Page, string, typeof HomeIcon][] = [
  ["home", "Start", HomeIcon], ["versions", "Wersje", Boxes], ["mods", "Mody", Puzzle], ["performance", "Wydajność", Gauge],
  ["youtube", "YouTube", SquarePlay], ["discord", "Discord", MessagesSquare], ["settings", "Ustawienia", SettingsIcon], ["admin", "Administrator", Shield],
];
const pages: Record<Page, () => React.JSX.Element> = {
  home: Home, versions: Versions, mods: Mods, performance: Performance, youtube: YouTube,
  discord: Discord, account: Account, settings: SettingsPage, admin: Admin,
};

function Shell() {
  const { page, go, account, settings, toast } = useApp();
  const [adminAvailable, setAdminAvailable] = useState(false);
  const Current = pages[page];

  useEffect(() => {
    api.adminStatus().then((s) => setAdminAvailable(s.available));
    if (settings.checkUpdates) {
      api.checkUpdate().then((u) => u.available && toast(`${t("Dostępna wersja")}: ${u.available} — ${t("Ustawienia")}`)).catch(() => {});
    }
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <div className="flex h-full">
      <nav className="flex w-52 shrink-0 flex-col gap-1 border-r border-line bg-panel p-3 backdrop-blur-xl">
        <div className="mb-4 flex items-center gap-2 px-2"><img src={icon} alt="" className="size-8" /><b className="tracking-tight">Voxel Launcher</b></div>
        {/* Hiding the entry is cosmetic: the backend enforces admin rights on every call. */}
        {nav.filter(([p]) => p !== "admin" || adminAvailable).map(([p, label, Icon]) => (
          <button key={p} onClick={() => go(p)} aria-current={page === p} className={`flex items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium transition ${page === p ? "bg-accent/15 text-accent" : "text-muted hover:bg-panel hover:text-text"}`}>
            <Icon size={18} />{t(label)}
          </button>
        ))}
        <button onClick={() => go("account")} className={`mt-auto flex items-center gap-3 rounded-xl border p-2 text-left transition hover:border-accent/60 ${page === "account" ? "border-accent/60" : "border-line"}`}>
          <Avatar skin={account.skinUrl} size={34} />
          <span className="truncate text-sm">{account.name || t("Konto")}</span>
        </button>
      </nav>
      <main className="glow flex-1 overflow-auto p-6"><div key={page} className="enter mx-auto max-w-6xl"><Current /></div></main>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(
  <StrictMode><AppProvider><Shell /></AppProvider></StrictMode>,
);
