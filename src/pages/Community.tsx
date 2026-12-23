import { MessagesSquare, RefreshCw } from "lucide-react";
import { PageTitle } from "../components/ui";
import { VideoGrid } from "../components/VideoGrid";
import { useApp } from "../hooks/useApp";
import { useFeed } from "../hooks/useFeed";
import { api } from "../services/api";
import { t } from "../services/i18n";

export function YouTube() {
  const { config } = useApp();
  const { feed, loading, load } = useFeed();
  return (
    <>
      <PageTitle title="YouTube">
        <button className="btn" disabled={loading || !config.youtubeUrl} onClick={() => load(true)}><RefreshCw size={16} className={loading ? "animate-spin" : ""} />{t("Odśwież")}</button>
      </PageTitle>
      {!config.youtubeUrl && <p className="card text-muted">{t("Administrator nie ustawił jeszcze kanału.")}</p>}
      {feed?.error && <p className="mb-4 rounded-xl border border-amber-500/50 p-3 text-sm">{feed.stale ? `${t("Pokazuję zapisaną listę")}. ` : ""}{feed.error}</p>}
      {feed && <VideoGrid videos={feed.videos} />}
    </>
  );
}

export function Discord() {
  const { config, run } = useApp();
  return (
    <section className="card glow enter mx-auto mt-6 max-w-2xl p-12 text-center">
      <div className="mx-auto mb-6 grid size-28 rotate-3 place-items-center rounded-3xl bg-[#5865f2] text-white shadow-2xl shadow-[#5865f2]/40"><MessagesSquare size={56} /></div>
      <h1 className="text-3xl font-bold">Discord</h1>
      <p className="mx-auto mt-3 max-w-md whitespace-pre-wrap text-muted">{config.discordText || t("Dołącz do społeczności")}</p>
      {config.discordUrl
        ? <button className="btn btn-primary mt-8 px-10 py-3 text-base font-bold tracking-wider" onClick={() => run(api.openDiscord)}>JOIN DISCORD</button>
        : <p className="mt-8 text-sm text-muted">{t("Administrator nie dodał jeszcze linku.")}</p>}
    </section>
  );
}
