const GD = "https://www.boomlings.com/database/";
const PAGES = new Set(["getGJLevels21.php", "downloadGJLevel22.php", "getGJSongInfo.php", "getGJDailyLevel.php"]);
const KEY = Deno.env.get("RELAY_KEY") ?? "";

Deno.serve(async (req) => {
  if (!KEY || req.headers.get("X-Relay-Key") !== KEY) return new Response("forbidden", { status: 403 });
  if (req.method !== "POST") return new Response("not allowed", { status: 405 });
  const page = new URL(req.url).searchParams.get("page") ?? "";
  if (!PAGES.has(page)) return new Response("not allowed", { status: 403 });
  const body = (await req.text()).slice(0, 2000);
  const r = await fetch(GD + page, {
    method: "POST",
    headers: { "Content-Type": "application/x-www-form-urlencoded", "User-Agent": "" },
    body,
  });
  return new Response(await r.text(), { status: r.status, headers: { "Content-Type": "text/plain" } });
});
