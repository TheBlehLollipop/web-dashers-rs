const GD = "https://www.boomlings.com/database/";
const PAGES = {
  "getGJLevels21.php": 300,
  "downloadGJLevel22.php": 86400,
  "getGJSongInfo.php": 604800,
  "getGJDailyLevel.php": 1800,
};
const SONG_HOSTS = [/(^|\.)ngfiles\.com$/, /(^|\.)newgrounds\.com$/, /^geometrydashfiles\.b-cdn\.net$/];
const SONG_TTL = 2592000;

const cors = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
  "Access-Control-Allow-Headers": "Content-Type",
};

const reply = (body, status, extra = {}) => new Response(body, { status, headers: { ...cors, ...extra } });

async function sha(text) {
  const d = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return [...new Uint8Array(d)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

function ttlFor(page, body) {
  if (/levelID=-\d|type=2[123]/.test(body)) return Math.min(PAGES[page], 1800);
  return PAGES[page];
}

async function viaCache(ctx, key, ttl, fetcher) {
  const cache = caches.default;
  const hit = await cache.match(key);
  if (hit) {
    const r = new Response(hit.body, hit);
    r.headers.set("X-Proxy-Cache", "HIT");
    return r;
  }
  const res = await fetcher();
  if (!res.ok) return reply(await res.text(), res.status, { "X-Proxy-Cache": "MISS" });
  const buf = await res.arrayBuffer();
  const text = res.headers.get("Content-Type")?.startsWith("text") || !res.headers.get("Content-Type") ? new TextDecoder().decode(buf) : null;
  const good = text === null || (text !== "-1" && text.trim() !== "" && !/^error code/i.test(text));
  const headers = { ...cors, "Content-Type": res.headers.get("Content-Type") || "text/plain", "Cache-Control": `public, max-age=${ttl}` };
  if (good) ctx.waitUntil(cache.put(key, new Response(buf.slice(0), { headers })));
  return new Response(buf, { status: 200, headers: { ...headers, "X-Proxy-Cache": "MISS" } });
}

export default {
  async fetch(request, env, ctx) {
    if (request.method === "OPTIONS") return reply(null, 204);
    const target = new URL(request.url).searchParams.get("url");
    if (!target) return reply("missing url", 400);
    let u;
    try { u = new URL(target); } catch (e) { return reply("bad url", 400); }

    if (target.startsWith(GD)) {
      const page = target.slice(GD.length);
      if (!(page in PAGES) || request.method !== "POST") return reply("not allowed", 403);
      const body = (await request.text()).slice(0, 2000);
      const keyBody = body.replace(/(^|&)secret=[^&]*/, "");
      const key = new Request(`https://cache.local/gd/${page}/${await sha(keyBody)}`);
      const direct = () => fetch(GD + page, {
        method: "POST",
        headers: { "Content-Type": "application/x-www-form-urlencoded", "User-Agent": "" },
        body,
      });
      const relayed = async () => {
        if (!env.RELAY_URL || !env.RELAY_KEY) return direct();
        try {
          const r = await fetch(`${env.RELAY_URL}?page=${encodeURIComponent(page)}`, {
            method: "POST",
            headers: { "Content-Type": "application/x-www-form-urlencoded", "X-Relay-Key": env.RELAY_KEY },
            body,
          });
          if (r.ok) return r;
        } catch (e) {}
        return direct();
      };
      return viaCache(ctx, key, ttlFor(page, body), relayed);
    }

    if (u.protocol === "https:" && SONG_HOSTS.some((h) => h.test(u.hostname)) && request.method === "GET") {
      const key = new Request(`https://cache.local/song/${await sha(target)}`);
      return viaCache(ctx, key, SONG_TTL, () => fetch(target));
    }

    return reply("not allowed", 403);
  },
};
