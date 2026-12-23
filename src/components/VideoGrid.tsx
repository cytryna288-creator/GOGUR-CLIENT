import { PlayCircle } from "lucide-react";
import { useApp } from "../hooks/useApp";
import { api, type Video } from "../services/api";
import { t } from "../services/i18n";

export function VideoGrid({ videos }: { videos: Video[] }) {
  const { run, settings } = useApp();
  return (
    <div className="grid grid-cols-[repeat(auto-fill,minmax(230px,1fr))] gap-4">
      {videos.map((v) => (
        <article key={v.id} className="card enter overflow-hidden p-0 transition hover:-translate-y-0.5 hover:border-accent/50">
          <img src={v.thumbnail} alt="" loading="lazy" className="aspect-video w-full object-cover" />
          <div className="space-y-2 p-3">
            <h3 className="line-clamp-2 h-10 text-sm font-semibold">{v.title}</h3>
            <div className="flex items-center justify-between">
              <span className="text-xs text-muted">{v.published && new Date(v.published).toLocaleDateString(settings.language)}</span>
              <button className="btn px-3 py-1.5" onClick={() => run(() => api.openVideo(v.id))}><PlayCircle size={15} />{t("Oglądaj")}</button>
            </div>
          </div>
        </article>
      ))}
    </div>
  );
}
