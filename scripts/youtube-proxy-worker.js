// Cloudflare Worker that keeps the YouTube API key on the server side.
// Secrets/variables: YOUTUBE_API_KEY (secret), UPLOADS_PLAYLIST (your channel id with "UC" replaced by "UU").
// Only your own channel is served, so nobody can spend your quota on other queries.
export default {
  async fetch(request, env, ctx) {
    if (request.method !== "GET") return new Response("Method not allowed", { status: 405 });
    const cacheKey = new Request(new URL("/videos", request.url));
    const hit = await caches.default.match(cacheKey);
    if (hit) return hit;
    const url = new URL("https://www.googleapis.com/youtube/v3/playlistItems");
    url.search = new URLSearchParams({ part: "snippet,contentDetails", maxResults: "12", playlistId: env.UPLOADS_PLAYLIST });
    const upstream = await fetch(url, { headers: { "X-goog-api-key": env.YOUTUBE_API_KEY } });
    if (!upstream.ok) return new Response("Upstream error", { status: 502 });
    const response = new Response(upstream.body, {
      headers: { "content-type": "application/json", "cache-control": "public, max-age=900" },
    });
    ctx.waitUntil(caches.default.put(cacheKey, response.clone()));
    return response;
  },
};
