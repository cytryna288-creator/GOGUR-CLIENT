import { useCallback, useEffect, useState } from "react";
import { api, type Feed } from "../services/api";
import { useApp } from "./useApp";

/** Latest videos, refreshed every 15 minutes while the page is visible. */
export function useFeed() {
  const { config, toast } = useApp();
  const [feed, setFeed] = useState<Feed | null>(null);
  const [loading, setLoading] = useState(false);
  const load = useCallback(async (force: boolean) => {
    setLoading(true);
    try {
      setFeed(await api.youtubeFeed(force));
    } catch (e) {
      setFeed({ videos: [], source: "none", stale: false, error: String(e) });
      if (force) toast(String(e), true);
    } finally {
      setLoading(false);
    }
  }, [toast]);
  useEffect(() => {
    load(false);
    const id = setInterval(() => load(false), 15 * 60 * 1000);
    return () => clearInterval(id);
  }, [load, config.youtubeUrl, config.revision]);
  return { feed, loading, load };
}
