// Site en relay van Hop. Zie SPEC.md 3.2.
//
// Relay-API (alles onder /api/z/<id>, id is 32 tekens hex):
//   PUT    /api/z/<id>/<n>     deel n (0-gebaseerd), hooguit 16 MiB plus kop
//   POST   /api/z/<id>/klaar   {"delen": n, "grootte": bytes}
//   GET    /api/z/<id>         {"klaar", "delen", "grootte", "verloopt"} of 404
//   GET    /api/z/<id>/<n>     de bytes van deel n
//   DELETE /api/z/<id>         wist de zending
//
// Opslag in R2 (bucket hop-zendingen, levenscyclusregel wist na 3 dagen):
//   z/<id>/meta                JSON {klaar, delen, grootte, gemaakt}
//   z/<id>/<n>                 versleuteld deel
//   limiet/<datum>/<hash ip>   teller van nieuwe zendingen per IP per dag (IP alleen gehasht)

interface R2ObjectBody {
  body: ReadableStream;
  size: number;
  text(): Promise<string>;
}
interface R2Objects {
  objects: { key: string; size: number }[];
  truncated: boolean;
  cursor?: string;
}
interface R2Bucket {
  get(key: string): Promise<R2ObjectBody | null>;
  head(key: string): Promise<{ size: number } | null>;
  put(key: string, value: ReadableStream | string | ArrayBuffer | null, opts?: unknown): Promise<unknown>;
  delete(keys: string | string[]): Promise<void>;
  list(opts: { prefix: string; cursor?: string; limit?: number }): Promise<R2Objects>;
}
interface Env {
  ZENDINGEN: R2Bucket;
  /** De vaste bestanden van de site (map `publiek`): pagina, downloads, versie.json, catalogus. */
  ASSETS: Fetcher;
}

const MIB = 1024 * 1024;
/** Grootste deel: 16 MiB klare tekst plus de kop en tags van de frames. */
const DEEL_MAX = 16 * MIB + 4096;
/** 1489 delen van 16 MiB is net onder de 25 GB. */
const MAX_DELEN = 1489;
const MAX_GROOTTE = 25_000_000_000;
const NIEUW_PER_IP_PER_DAG = 10;
const LEVENSDUUR_MS = 72 * 3600 * 1000;

interface Meta {
  klaar: boolean;
  delen: number;
  grootte: number;
  gemaakt: number;
}

function json(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), {
    status,
    headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" },
  });
}

function fout(status: number, tekst: string): Response {
  return json({ fout: tekst }, status);
}

async function leesMeta(env: Env, id: string): Promise<Meta | null> {
  const o = await env.ZENDINGEN.get(`z/${id}/meta`);
  if (!o) return null;
  try {
    const m = JSON.parse(await o.text()) as Meta;
    if (Date.now() > m.gemaakt + LEVENSDUUR_MS) return null;
    return m;
  } catch {
    return null;
  }
}

async function schrijfMeta(env: Env, id: string, m: Meta): Promise<void> {
  await env.ZENDINGEN.put(`z/${id}/meta`, JSON.stringify(m));
}

async function sha256hex(tekst: string): Promise<string> {
  const d = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(tekst));
  return [...new Uint8Array(d)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** Telt een nieuwe zending voor dit IP. Geeft false boven de grens. */
async function magNieuw(env: Env, ip: string): Promise<boolean> {
  const dag = new Date().toISOString().slice(0, 10);
  const sleutel = `limiet/${dag}/${await sha256hex("hop " + ip)}`;
  const o = await env.ZENDINGEN.get(sleutel);
  const n = o ? parseInt(await o.text(), 10) || 0 : 0;
  if (n >= NIEUW_PER_IP_PER_DAG) return false;
  await env.ZENDINGEN.put(sleutel, String(n + 1));
  return true;
}

async function alleSleutels(env: Env, prefix: string): Promise<{ key: string; size: number }[]> {
  const uit: { key: string; size: number }[] = [];
  let cursor: string | undefined;
  do {
    const r = await env.ZENDINGEN.list({ prefix, cursor, limit: 1000 });
    uit.push(...r.objects);
    cursor = r.truncated ? r.cursor : undefined;
  } while (cursor);
  return uit;
}

async function zetDeel(req: Request, env: Env, id: string, n: number): Promise<Response> {
  const lengte = req.headers.get("content-length");
  if (lengte === null) return fout(411, "lengte ontbreekt");
  const len = Number(lengte);
  if (!Number.isInteger(len) || len < 1) return fout(400, "ongeldige lengte");
  if (len > DEEL_MAX) return fout(413, "deel te groot");
  if (n >= MAX_DELEN) return fout(413, "zending te groot");
  let meta = await leesMeta(env, id);
  if (!meta) {
    if (n !== 0) return fout(404, "onbekende zending");
    const ip = req.headers.get("cf-connecting-ip") ?? "onbekend";
    if (!(await magNieuw(env, ip))) return fout(429, "te veel zendingen vandaag");
    meta = { klaar: false, delen: 0, grootte: 0, gemaakt: Date.now() };
    await schrijfMeta(env, id, meta);
  }
  if (meta.klaar) return fout(409, "zending is al klaar");
  if (!req.body) return fout(400, "leeg deel");
  await env.ZENDINGEN.put(`z/${id}/${n}`, req.body);
  return json({ ok: true }, 201);
}

async function klaar(req: Request, env: Env, id: string): Promise<Response> {
  const meta = await leesMeta(env, id);
  if (!meta) return fout(404, "onbekende zending");
  let invoer: { delen?: unknown; grootte?: unknown };
  try {
    invoer = await req.json();
  } catch {
    return fout(400, "ongeldige json");
  }
  const delen = Number(invoer.delen);
  const grootte = Number(invoer.grootte);
  if (!Number.isInteger(delen) || delen < 1 || !Number.isInteger(grootte) || grootte < 0) {
    return fout(400, "ongeldige waarden");
  }
  if (delen > MAX_DELEN || grootte > MAX_GROOTTE) return fout(413, "zending te groot");
  const er = await alleSleutels(env, `z/${id}/`);
  const nummers = new Set(er.map((o) => o.key.slice(`z/${id}/`.length)).filter((k) => k !== "meta"));
  for (let i = 0; i < delen; i++) {
    if (!nummers.has(String(i))) return fout(409, `deel ${i} ontbreekt`);
  }
  const echt = er.filter((o) => !o.key.endsWith("/meta")).reduce((s, o) => s + o.size, 0);
  if (echt > MAX_GROOTTE) return fout(413, "zending te groot");
  await schrijfMeta(env, id, { ...meta, klaar: true, delen, grootte });
  return json({ ok: true });
}

async function wis(env: Env, id: string): Promise<Response> {
  const er = await alleSleutels(env, `z/${id}/`);
  for (let i = 0; i < er.length; i += 1000) {
    await env.ZENDINGEN.delete(er.slice(i, i + 1000).map((o) => o.key));
  }
  return er.length ? json({ ok: true }) : fout(404, "onbekende zending");
}

async function relay(req: Request, env: Env, delen: string[]): Promise<Response> {
  const [id, deel] = delen;
  if (!/^[0-9a-f]{32}$/.test(id ?? "") || delen.length > 2) return fout(404, "niet gevonden");
  const m = req.method;
  if (deel === undefined) {
    if (m === "GET") {
      const meta = await leesMeta(env, id);
      if (!meta) return fout(404, "onbekende zending");
      return json({
        klaar: meta.klaar,
        delen: meta.delen,
        grootte: meta.grootte,
        verloopt: new Date(meta.gemaakt + LEVENSDUUR_MS).toISOString(),
      });
    }
    if (m === "DELETE") return wis(env, id);
    return fout(405, "methode niet toegestaan");
  }
  if (deel === "klaar") {
    return m === "POST" ? klaar(req, env, id) : fout(405, "methode niet toegestaan");
  }
  if (!/^(0|[1-9][0-9]{0,5})$/.test(deel)) return fout(404, "niet gevonden");
  const n = Number(deel);
  if (m === "PUT") return zetDeel(req, env, id, n);
  if (m === "GET") {
    if (!(await leesMeta(env, id))) return fout(404, "onbekende zending");
    const o = await env.ZENDINGEN.get(`z/${id}/${n}`);
    if (!o) return fout(404, "deel nog niet binnen");
    return new Response(o.body, {
      headers: {
        "content-type": "application/octet-stream",
        "content-length": String(o.size),
        "cache-control": "no-store",
      },
    });
  }
  return fout(405, "methode niet toegestaan");
}

const PAGINA = `<!doctype html>
<html lang="nl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Hop</title>
<style>
  :root { color-scheme: light dark; --bg: #f7f5f0; --tekst: #1d1b18; --zacht: #6b665e; }
  @media (prefers-color-scheme: dark) { :root { --bg: #161513; --tekst: #f2efe9; --zacht: #a39d93; } }
  html, body { margin: 0; height: 100%; background: var(--bg); color: var(--tekst);
    font: 18px/1.5 -apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif; }
  main { min-height: 100%; display: grid; place-content: center; text-align: center; padding: 0 16px; }
  h1 { font-size: clamp(2rem, 6vw, 3.4rem); margin: 0 0 .3em; letter-spacing: -.02em; }
  p { margin: 0; color: var(--zacht); }
</style>
</head>
<body>
<main>
  <h1>Hop komt eraan</h1>
  <p>Alles van je oude computer naar je nieuwe. Gratis, voor Mac en Windows.</p>
</main>
</body>
</html>`;

export default {
  async fetch(req: Request, env: Env): Promise<Response> {
    const url = new URL(req.url);
    const delen = url.pathname.split("/").filter(Boolean);
    try {
      if (delen[0] === "api" && delen[1] === "z") return await relay(req, env, delen.slice(2));
      const vast = await env.ASSETS.fetch(req);
      if (vast.status !== 404) return vast;
      if (url.pathname === "/" && (req.method === "GET" || req.method === "HEAD")) {
        return new Response(PAGINA, { headers: { "content-type": "text/html; charset=utf-8" } });
      }
      return new Response("Niet gevonden", { status: 404 });
    } catch {
      return fout(500, "er ging iets mis");
    }
  },
};
