import { PlayButton } from "../components/PlayButton";
import { InstanceSelect } from "../components/ui";
import { VideoGrid } from "../components/VideoGrid";
import { useApp } from "../hooks/useApp";
import { useFeed } from "../hooks/useFeed";
import { t } from "../services/i18n";

export function Home() {
  const { account, config, instances, selected, status, settings, update } = useApp();
  const { feed } = useFeed();
  const last = [...instances].filter((i) => i.lastPlayed).sort((a, b) => b.lastPlayed! - a.lastPlayed!)[0];
  const news = (kind: string) => config.news.filter((n) => (n.kind === "update") === (kind === "update")).slice(0, 4);
  return (
    <div className="space-y-5">
      <section className="card glow p-8">
        <h1 className="text-3xl font-bold">{config.homeTitle || `${t("Witaj")}${account.name ? `, ${account.name}` : ""}!`}</h1>
        {config.homeText && <p className="mt-2 max-w-2xl whitespace-pre-wrap text-muted">{config.homeText}</p>}
        <div className="mt-6 flex flex-wrap items-center gap-4">
          <PlayButton />
          {selected && status.state === "idle" && <InstanceSelect value={selected.id} instances={instances} onChange={(id) => update({ selectedInstance: id })} />}
        </div>
      </section>
      <div className="grid grid-cols-2 gap-4">
        <div className="card">
          <span className="label">{t("Ostatnio uruchamiana")}</span>
          {last ? <p><b>{last.mcVersion}</b> · {last.name} <span className="text-sm text-muted">({new Date(last.lastPlayed! * 1000).toLocaleString(settings.language)})</span></p> : <p className="text-muted">{t("jeszcze nic")}</p>}
        </div>
        <div className="card">
          <span className="label">{t("Status")}</span>
          <p className="flex items-center gap-2"><i className="size-2 rounded-full bg-accent" />{t(status.state === "running" ? "Gra działa" : status.state === "preparing" ? "Uruchamianie" : "Gotowy do gry")}</p>
        </div>
      </div>
      <div className="grid grid-cols-2 gap-4">
        {([["news", "Aktualności"], ["update", "Aktualizacje"]] as const).map(([kind, title]) => (
          <section key={kind} className="card">
            <h2 className="mb-3 font-semibold">{t(title)}</h2>
            {news(kind).length === 0 && <p className="text-sm text-muted">{t("Brak wpisów.")}</p>}
            {news(kind).map((n, i) => (
              <article key={i} className="mb-3 last:mb-0">
                <h3 className="text-sm font-semibold">{n.title} <span className="font-normal text-muted">{n.date}</span></h3>
                <p className="whitespace-pre-wrap text-sm text-muted">{n.body}</p>
              </article>
            ))}
          </section>
        ))}
      </div>
      {feed && feed.videos.length > 0 && (
        <section>
          <h2 className="mb-3 font-semibold">{t("Najnowsze filmy")}</h2>
          <VideoGrid videos={feed.videos.slice(0, 4)} />
        </section>
      )}
    </div>
  );
}
