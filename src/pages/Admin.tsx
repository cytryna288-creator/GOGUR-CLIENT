import { Plus, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { Field, PageTitle } from "../components/ui";
import { useApp } from "../hooks/useApp";
import { api, type LauncherConfig, type NewsItem } from "../services/api";

export function Admin() {
  const { config, setConfig, run } = useApp();
  const [status, setStatus] = useState({ available: false, loggedIn: false });
  const [draft, setDraft] = useState<LauncherConfig>(config);
  const [key, setKey] = useState("");
  const refresh = () => api.adminStatus().then(setStatus);
  useEffect(() => { refresh(); }, []);
  useEffect(() => setDraft(config), [config]);

  if (!status.loggedIn) {
    return (
      <div className="max-w-xl">
        <PageTitle title="Administrator" />
        <section className="card space-y-3">
          {status.available ? (
            <>
              <p className="text-sm text-muted">Wskaż swój prywatny plik klucza. Bez niego nie da się zmienić treści launchera.</p>
              <button className="btn btn-primary" onClick={async () => { const file = await open({ multiple: false }); if (file) { await run(() => api.adminLogin(file)); refresh(); } }}>Wybierz plik klucza</button>
            </>
          ) : (
            <p className="text-sm text-muted">Ta kompilacja nie ma klucza administratora. Wygeneruj go poleceniem <code className="select-text">npm run admin:keygen</code> i zbuduj launcher ze zmienną VOXEL_ADMIN_PUBKEY (patrz README).</p>
          )}
        </section>
      </div>
    );
  }

  const text = (label: string, field: "homeTitle" | "youtubeUrl" | "youtubeProxyUrl" | "discordUrl", placeholder = "") => (
    <Field label={label}><input className="field" placeholder={placeholder} value={draft[field]} onChange={(e) => setDraft({ ...draft, [field]: e.target.value })} /></Field>
  );
  const area = (label: string, field: "homeText" | "discordText") => (
    <Field label={label}><textarea className="field" rows={3} value={draft[field]} onChange={(e) => setDraft({ ...draft, [field]: e.target.value })} /></Field>
  );
  const setNews = (i: number, patch: Partial<NewsItem>) => setDraft({ ...draft, news: draft.news.map((n, j) => (j === i ? { ...n, ...patch } : n)) });

  return (
    <div className="max-w-3xl space-y-4">
      <PageTitle title="Administrator">
        <button className="btn" onClick={async () => { await run(api.adminLogout); refresh(); }}>Wyloguj administratora</button>
        <button className="btn btn-primary" onClick={async () => {
          const path = await save({ defaultPath: "launcher-config.json" });
          if (path) await run(async () => { await api.adminPublish(draft, path); setConfig(await api.config()); }, "Zapisano. Wgraj plik pod adres VOXEL_CONFIG_URL.");
        }}>Podpisz i eksportuj</button>
      </PageTitle>
      <section className="card space-y-3">
        {text("Tytuł strony głównej", "homeTitle")}
        {area("Treść strony głównej", "homeText")}
        {text("Kanał YouTube", "youtubeUrl", "https://youtube.com/@twojkanal")}
        {text("Proxy YouTube (opcjonalnie)", "youtubeProxyUrl", "https://…workers.dev")}
        {text("Zaproszenie Discord", "discordUrl", "https://discord.gg/…")}
        {area("Opis społeczności", "discordText")}
      </section>
      <section className="card space-y-3">
        <div className="flex items-center justify-between">
          <h2 className="font-semibold">Aktualności</h2>
          <button className="btn" onClick={() => setDraft({ ...draft, news: [{ title: "", body: "", date: new Date().toISOString().slice(0, 10), kind: "news" }, ...draft.news] })}><Plus size={15} />Dodaj</button>
        </div>
        {draft.news.map((n, i) => (
          <div key={i} className="space-y-2 rounded-xl border border-line p-3">
            <div className="flex gap-2">
              <input className="field" placeholder="Tytuł" value={n.title} onChange={(e) => setNews(i, { title: e.target.value })} />
              <input className="field w-36" type="date" value={n.date} onChange={(e) => setNews(i, { date: e.target.value })} />
              <select className="field w-40" value={n.kind} onChange={(e) => setNews(i, { kind: e.target.value })}><option value="news">Aktualność</option><option value="update">Aktualizacja</option></select>
              <button className="btn btn-danger" aria-label="Usuń wpis" onClick={() => setDraft({ ...draft, news: draft.news.filter((_, j) => j !== i) })}><Trash2 size={15} /></button>
            </div>
            <textarea className="field" rows={2} placeholder="Treść" value={n.body} onChange={(e) => setNews(i, { body: e.target.value })} />
          </div>
        ))}
      </section>
      <section className="card space-y-2">
        <h2 className="font-semibold">Klucz YouTube Data API (tylko na tym komputerze)</h2>
        <p className="text-sm text-muted">Trafia do magazynu kluczy systemu, nigdy do publikowanego pliku. Użytkownicy dostają filmy przez proxy lub kanał RSS.</p>
        <div className="flex gap-2">
          <input className="field" type="password" value={key} onChange={(e) => setKey(e.target.value)} />
          <button className="btn" onClick={async () => { if (await run(() => api.adminSetYoutubeKey(key), key ? "Klucz zapisany" : "Klucz usunięty")) setKey(""); }}>Zapisz</button>
        </div>
      </section>
    </div>
  );
}
