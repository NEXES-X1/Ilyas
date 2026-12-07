use axum::{
    extract::State,
    response::{
        sse::{Event, Sse},
        Html, IntoResponse, Json,
    },
    routing::{get, post},
    Router,
};
use futures_util::StreamExt;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{HashSet, VecDeque},
    convert::Infallible,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::mpsc;
use url::Url;

const APP_HTML: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="robots" content="noindex,nofollow">
<meta name="color-scheme" content="dark">
<meta name="theme-color" content="#000000">
<title>ALGORITHM · Download Finder (Rust)</title>
<style>
:root{--bg:#000;--panel:#0a0a0a;--raise:#141414;--line:#242424;--txt:#ededed;--mut:#8c8c8c;--ok:#3ddc84;--warn:#ffc857;--bad:#ff5d6c;--mono:ui-monospace,"Cascadia Code",Menlo,Consolas,monospace;--font:"Segoe UI Variable Text","Segoe UI",system-ui,-apple-system,Roboto,"Helvetica Neue",Arial,sans-serif}
*{box-sizing:border-box}html,body{margin:0;background:var(--bg)}
body{font:15px/1.55 var(--font);color:var(--txt);min-height:100vh}
[hidden]{display:none!important}
button,input,select{font:inherit;color:inherit}
a{color:#fff}
.top{position:sticky;top:0;z-index:20;display:flex;align-items:center;gap:12px;padding:12px 18px;background:rgba(0,0,0,.92);border-bottom:1px solid var(--line)}
.brand{display:flex;align-items:center;gap:10px;font:700 17px var(--mono);letter-spacing:.07em}.brand em{font-style:normal;color:var(--mut);font-weight:500}
.grow{flex:1}
.pill{display:inline-flex;align-items:center;gap:7px;padding:3px 11px;border-radius:99px;font-size:12.5px;border:1px solid var(--line);color:var(--mut);background:var(--panel)}
.pill i{width:7px;height:7px;border-radius:50%;background:#555}
.pill.run{color:var(--warn);border-color:#5a4513}.pill.run i{background:var(--warn)}
.pill.ok{color:var(--ok);border-color:#1f4d34}.pill.ok i{background:var(--ok)}
.pill.bad{color:var(--bad);border-color:#5a1d25}.pill.bad i{background:var(--bad)}
.btn{display:inline-flex;align-items:center;gap:8px;border:1px solid var(--line);background:var(--raise);padding:9px 16px;border-radius:11px;cursor:pointer;font-weight:500;font-size:14px;text-decoration:none;color:var(--txt)}
.btn:hover{border-color:#666}
.btn.pri{background:#fff;color:#000;border-color:#fff;font-weight:600}
.btn.stop{background:var(--bad);border-color:var(--bad);color:#fff}
.btn.sm{padding:5px 10px;font-size:13px;border-radius:8px}
.wrap{width:min(1040px,100%);margin:0 auto;padding:22px 16px 60px}
.card{background:var(--panel);border:1px solid var(--line);border-radius:16px;padding:18px}
.hero h1{margin:0 0 4px;font-size:26px}.hero p{margin:0 0 16px;color:var(--mut)}
label.f{display:flex;flex-direction:column;gap:5px;font-size:13px;color:var(--mut);margin-bottom:12px}
input[type=text],input[type=url],input[type=password],input[type=number],select{width:100%;background:#000;border:1px solid var(--line);border-radius:11px;padding:11px 13px;outline:0}
input.big{font-size:16px;padding:13px 15px}
.row{display:flex;gap:10px;align-items:center;flex-wrap:wrap}
.seg{display:inline-flex;border:1px solid var(--line);border-radius:11px;overflow:hidden;background:#000}
.seg button{border:0;background:none;padding:9px 14px;cursor:pointer;color:var(--mut);font-size:14px;border-right:1px solid var(--line)}
.seg button:last-child{border-right:0}.seg button.on{background:#fff;color:#000;font-weight:600}
.g3{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:0 14px}
label.ck{display:flex;gap:9px;align-items:center;font-size:14px;margin:0 0 9px;cursor:pointer}
details.adv{margin:4px 0 14px}details.adv>summary{cursor:pointer;color:var(--mut);font-size:13.5px;padding:4px 0}
.note{border-left:3px solid #fff;background:var(--raise);padding:10px 14px;border-radius:0 10px 10px 0;font-size:13.5px;color:var(--mut);margin:12px 0}
.note.warn{border-color:var(--warn)}.note.bad{border-color:var(--bad);color:var(--txt)}
.chips{display:flex;gap:7px;flex-wrap:wrap}
.chip{display:inline-flex;gap:6px;align-items:center;border:1px solid var(--line);background:#000;border-radius:99px;padding:2px 10px;font-size:12.5px;color:var(--mut)}
.chip b{color:var(--txt)}.chip.ok{color:var(--ok);border-color:#1f4d34}.chip.w{color:#000;background:#fff;border-color:#fff;font-weight:600}
.cols{display:grid;grid-template-columns:minmax(0,1.15fr) minmax(0,1fr);gap:14px;margin-top:14px}
.panel h3{margin:0 0 8px;font-size:12.5px;letter-spacing:.09em;text-transform:uppercase;color:var(--mut)}
.log{height:320px;overflow:auto;font:12.5px/1.55 var(--mono);background:#000;border:1px solid var(--line);border-radius:12px;padding:10px 12px}
.log div{padding:1px 0;word-break:break-word;color:#b9b9b9}.log .t{color:#555;margin-right:8px}.log .ok{color:#fff;font-weight:700}.log .warn{color:var(--warn)}.log .err{color:var(--bad)}.log .ai{color:#d8d8d8}
.tree{height:320px;overflow:auto;background:#000;border:1px solid var(--line);border-radius:12px;padding:10px 12px;font-size:13px}
.tree ul{list-style:none;margin:0;padding-left:16px;border-left:1px dashed #333}.tree>ul{padding-left:0;border-left:0}
.res{margin-top:16px;border-color:#fff}
.res .btnname{font-size:clamp(20px,4vw,28px);font-weight:700;margin:4px 0 10px;word-break:break-word}
.url{font:13px/1.5 var(--mono);background:#000;border:1px solid var(--line);border-radius:11px;padding:11px 13px;word-break:break-all;margin:10px 0}
.toast{position:fixed;left:50%;transform:translateX(-50%);bottom:20px;background:var(--raise);border:1px solid #444;padding:9px 15px;border-radius:11px;font-size:14px;z-index:90}
@media (max-width:820px){.cols{grid-template-columns:1fr}.log,.tree{height:240px}}
</style>
</head>
<body>
<header class="top">
  <div class="brand">ALGORITHM <em>rust + render</em></div>
  <span class="grow"></span>
  <span class="pill" id="st"><i></i><span id="stt">Ready</span></span>
  <button class="btn sm" id="bkey">Gemini Key</button>
</header>
<main class="wrap">
  <section class="card hero">
    <h1>Find the real download button</h1>
    <p>Rust backend on Render walks through download/mirror pages and checks real file responses.</p>
    <label class="f">Website address<input class="big" type="url" id="url" placeholder="https://example.com/software" autocomplete="off"></label>
    <label class="f">What do you want? (optional)<input type="text" id="goal" maxlength="200" placeholder="e.g. Windows installer, zip, pdf, apk"></label>
    <div class="row" style="margin-bottom:12px">
      <span class="seg" id="eng">
        <button data-e="own" class="on">Own algorithm</button>
        <button data-e="ai">Gemini AI</button>
        <button data-e="both">Both</button>
      </span>
      <span class="chip" id="engnote">No key needed</span>
    </div>
    <details class="adv"><summary>Advanced options</summary>
      <div class="g3" style="margin-top:10px">
        <label class="f">Max layers<input type="number" id="depth" min="1" max="5" value="3"></label>
        <label class="f">Max pages<input type="number" id="pages" min="2" max="40" value="15"></label>
        <label class="f">Time limit (s)<input type="number" id="time" min="10" max="180" value="60"></label>
        <label class="f">Gemini model<select id="model"><option value="gemini-2.5-flash-lite">Gemini 2.5 Flash-Lite</option><option value="gemini-2.5-flash">Gemini 2.5 Flash</option></select></label>
      </div>
      <label class="ck"><input type="checkbox" id="cross" checked> Follow links to other domains (CDN / mirrors)</label>
      <label class="ck"><input type="checkbox" id="mine" checked> Mine scripts for hidden links/redirects</label>
    </details>
    <div class="row">
      <button class="btn pri" id="go">Find download</button>
      <button class="btn stop" id="stop" hidden>Stop</button>
    </div>
    <div id="msg"></div>
  </section>

  <section id="run" hidden>
    <div class="card" style="margin-top:16px">
      <div class="chips" id="chips"></div>
      <div class="cols">
        <div class="panel"><h3>Live log</h3><div class="log" id="log"></div></div>
        <div class="panel"><h3>Pages explored</h3><div class="tree" id="tree"></div></div>
      </div>
    </div>
  </section>

  <section id="res"></section>
</main>

<div id="keybox" hidden style="position:fixed;inset:0;background:rgba(0,0,0,.75);display:grid;place-items:center;padding:14px;z-index:70">
  <div class="card" style="width:min(460px,100%)">
    <h3 style="margin:0 0 10px">Gemini API Key (session/browser)</h3>
    <p style="color:var(--mut);font-size:13.5px;margin:0 0 12px">Saved in your browser localStorage. Or set <code>GEMINI_API_KEY</code> in Render Environment Variables.</p>
    <input type="password" id="kin" placeholder="AIza...">
    <div class="row" style="justify-content:flex-end;margin-top:14px">
      <button class="btn sm" id="kclear">Clear</button>
      <button class="btn sm" id="kclose">Close</button>
      <button class="btn pri sm" id="ksave">Save</button>
    </div>
  </div>
</div>

<script>
'use strict';
const $ = s => document.querySelector(s);
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const fsz = b => b == null ? '' : b >= 1073741824 ? (b/1073741824).toFixed(2)+' GB' : b >= 1048576 ? (b/1048576).toFixed(2)+' MB' : b >= 1024 ? (b/1024).toFixed(1)+' KB' : b+' B';
let ENG = 'own', KEY = localStorage.getItem('alg_gemini_key') || '', HAS_ENV_KEY = false, ctrl = null, NODES = [];

function toast(m){const d=document.createElement('div');d.className='toast';d.textContent=m;document.body.append(d);setTimeout(()=>d.remove(),2600)}
function setEng(e){
  ENG = e;
  document.querySelectorAll('#eng button').forEach(b=>b.classList.toggle('on', b.dataset.e===e));
  const n = $('#engnote');
  if (e === 'own') { n.textContent = 'No key needed'; }
  else if (KEY || HAS_ENV_KEY) { n.textContent = 'Gemini ready'; }
  else { n.textContent = 'No key set: using own algorithm'; }
}
function setSt(cls, txt){ $('#st').className = 'pill ' + cls; $('#stt').textContent = txt; }
function logLine(d){
  const l = $('#log'), el = document.createElement('div');
  el.className = d.lvl || 'info';
  el.innerHTML = `<span class="t">${esc(d.t ?? 0)}s</span>${esc(d.msg)}`;
  l.append(el); l.scrollTop = l.scrollHeight;
}
function drawTree(){
  $('#tree').innerHTML = '<ul>' + NODES.map(n=>`<li style="margin:6px 0"><b>[${esc(n.status)}]</b> ${esc(n.title || n.url)}<br><small style="color:#777;font-family:var(--mono);word-break:break-all">${esc(n.url)}</small></li>`).join('') + '</ul>';
}
function renderChips(st){
  $('#chips').innerHTML = [
    ['pages', st.pages ?? 0],
    ['links', st.links ?? 0],
    ['probes', st.probes ?? 0],
    ['AI calls', st.ai_calls ?? 0],
    ['sec', st.seconds ?? 0]
  ].map(([k,v])=>`<span class="chip">${esc(k)} <b>${esc(v)}</b></span>`).join('') + (st.found ? '<span class="chip w">file confirmed</span>' : '');
}
function renderRes(r){
  const b = r.best;
  if (!b) {
    $('#res').innerHTML = `<div class="card res" style="border-color:var(--bad)"><div class="btnname">No download found</div>${(r.notes||[]).map(x=>`<div class="note warn">${esc(x)}</div>`).join('')}</div>`;
    return;
  }
  const u = esc(b.final_url);
  $('#res').innerHTML = `<div class="card res">
    <div style="font-size:12px;color:var(--mut);letter-spacing:.1em">${b.verified ? 'CONFIRMED FILE' : 'BEST CANDIDATE'}</div>
    <div class="btnname">“${esc(b.button)}”</div>
    <div class="chips">
      <span class="chip ${b.verified?'ok':''}">${b.verified?'✓ verified file':'unverified'}</span>
      <span class="chip">score <b>${esc(b.score)}</b></span>
      ${b.filename ? `<span class="chip">file <b>${esc(b.filename)}</b></span>` : ''}
      ${b.size ? `<span class="chip">size <b>${esc(fsz(b.size))}</b></span>` : ''}
      ${b.mime ? `<span class="chip">type <b>${esc(b.mime)}</b></span>` : ''}
    </div>
    <div class="url">${u}</div>
    <div class="row">
      <button class="btn sm" onclick="navigator.clipboard?.writeText('${u}').then(()=>toast('Copied'))">Copy link</button>
      <a class="btn sm" href="${u}" target="_blank" rel="noopener noreferrer">Open</a>
    </div>
    <ul style="margin:12px 0 0;padding-left:18px;color:var(--mut);font-size:13.5px">${(b.why||[]).map(w=>`<li>${esc(w)}</li>`).join('')}</ul>
  </div>`;
}

async function runSearch(){
  const url = $('#url').value.trim();
  if (!url) { $('#msg').innerHTML = '<div class="note bad">Enter a website address first.</div>'; return; }
  $('#msg').innerHTML = ''; $('#res').innerHTML = ''; $('#log').innerHTML = ''; $('#tree').innerHTML = ''; NODES = [];
  $('#run').hidden = false; $('#go').hidden = true; $('#stop').hidden = false; setSt('run', 'Searching');
  renderChips({pages:0,links:0,probes:0,ai_calls:0,seconds:0,found:false});

  ctrl = new AbortController();
  const payload = {
    url,
    goal: $('#goal').value.trim(),
    engine: ENG,
    depth: +$('#depth').value || 3,
    pages: +$('#pages').value || 15,
    time: +$('#time').value || 60,
    model: $('#model').value,
    cross: $('#cross').checked,
    mine: $('#mine').checked,
    key: KEY
  };

  try {
    const resp = await fetch('/api/run', {
      method: 'POST',
      headers: {'Content-Type': 'application/json'},
      body: JSON.stringify(payload),
      signal: ctrl.signal
    });
    if (!resp.ok) {
      const errTxt = await resp.text();
      throw new Error(errTxt || ('HTTP ' + resp.status));
    }
    const reader = resp.body.getReader(), dec = new TextDecoder();
    let buf = '';
    while (true) {
      const {done, value} = await reader.read(); if (done) break;
      buf += dec.decode(value, {stream:true});
      let idx;
      while ((idx = buf.indexOf('\n\n')) >= 0) {
        const blk = buf.slice(0, idx); buf = buf.slice(idx + 2);
        let ev = 'message', data = '';
        for (const line of blk.split('\n')) {
          if (line.startsWith('event:')) ev = line.slice(6).trim();
          else if (line.startsWith('data:')) data += line.slice(5).trim();
        }
        if (!data) continue;
        const d = JSON.parse(data);
        if (ev === 'log') logLine(d);
        else if (ev === 'node') {
          const i = NODES.findIndex(x=>x.id===d.id);
          if (i >= 0) NODES[i] = d; else NODES.push(d);
          drawTree();
        }
        else if (ev === 'progress') renderChips(d);
        else if (ev === 'result') { renderChips(d.stats || {}); renderRes(d); }
        else if (ev === 'error') { $('#msg').innerHTML = `<div class="note bad">${esc(d.message)}</div>`; }
      }
    }
    setSt('ok', 'Done');
  } catch (e) {
    if (e.name === 'AbortError') { logLine({t:0, lvl:'warn', msg:'Stopped by user.'}); setSt('ok', 'Stopped'); }
    else { $('#msg').innerHTML = `<div class="note bad">${esc(e.message)}</div>`; setSt('bad', 'Error'); }
  } finally {
    ctrl = null; $('#go').hidden = false; $('#stop').hidden = true;
  }
}

document.querySelectorAll('#eng button').forEach(b=>b.onclick=()=>setEng(b.dataset.e));
$('#go').onclick = runSearch;
$('#stop').onclick = () => ctrl && ctrl.abort();
$('#url').onkeydown = e => { if (e.key === 'Enter') runSearch(); };
$('#bkey').onclick = () => { $('#kin').value = KEY; $('#keybox').hidden = false; };
$('#kclose').onclick = () => $('#keybox').hidden = true;
$('#kclear').onclick = () => { KEY = ''; localStorage.removeItem('alg_gemini_key'); $('#kin').value = ''; setEng(ENG); toast('Key cleared'); };
$('#ksave').onclick = () => { KEY = $('#kin').value.trim(); localStorage.setItem('alg_gemini_key', KEY); $('#keybox').hidden = true; setEng(ENG); toast('Key saved'); };

fetch('/api/config').then(r=>r.json()).then(c=>{ HAS_ENV_KEY = !!c.server_key; setEng(ENG); }).catch(()=>setEng(ENG));
</script>
</body>
</html>
"##;

const FILE_EXTS: &[(&str, i32)] = &[
    ("exe", 60), ("msi", 62), ("dmg", 62), ("pkg", 58), ("deb", 62), ("rpm", 62),
    ("appimage", 62), ("apk", 64), ("xapk", 62), ("ipa", 60), ("zip", 58), ("rar", 58),
    ("7z", 58), ("tar", 54), ("gz", 54), ("tgz", 58), ("iso", 60), ("pdf", 46),
    ("epub", 48), ("docx", 44), ("xlsx", 42), ("mp3", 44), ("flac", 44), ("mp4", 44),
    ("mkv", 46), ("webm", 40), ("torrent", 56), ("gguf", 56),
];

#[derive(Clone)]
struct AppState {
    client: reqwest::Client,
    env_gemini_key: String,
}

#[derive(Deserialize, Clone)]
struct RunOpts {
    url: String,
    #[serde(default)]
    goal: String,
    #[serde(default = "def_own")]
    engine: String,
    #[serde(default = "def_depth")]
    depth: usize,
    #[serde(default = "def_pages")]
    pages: usize,
    #[serde(default = "def_time")]
    time: u64,
    #[serde(default = "def_model")]
    model: String,
    #[serde(default = "def_true")]
    cross: bool,
    #[serde(default = "def_true")]
    mine: bool,
    #[serde(default)]
    key: String,
}

fn def_own() -> String { "own".into() }
fn def_depth() -> usize { 3 }
fn def_pages() -> usize { 15 }
fn def_time() -> u64 { 60 }
fn def_model() -> String { "gemini-2.5-flash-lite".into() }
fn def_true() -> bool { true }

#[derive(Deserialize)]
struct ProbeReq {
    url: String,
    #[serde(default)]
    referer: String,
}

#[derive(Clone, Serialize)]
struct Candidate {
    button: String,
    url: String,
    final_url: String,
    verified: bool,
    score: i32,
    why: Vec<String>,
    filename: String,
    mime: String,
    size: Option<u64>,
}

#[derive(Clone)]
struct FrontierNode {
    url: String,
    parent: Option<usize>,
    depth: usize,
    prio: f64,
    via: String,
}

#[derive(Clone, Serialize)]
struct ExploredNode {
    id: usize,
    parent: Option<usize>,
    depth: usize,
    url: String,
    title: String,
    status: String,
    via: String,
}

#[derive(Clone)]
struct ExtractedEdge {
    url: String,
    label: String,
    ctx: String,
    from_script: bool,
    has_dl_attr: bool,
    is_adapter: bool,
}

#[tokio::main]
async fn main() {
    let env_gemini_key = std::env::var("GEMINI_API_KEY").unwrap_or_default().trim().to_string();

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(14))
        .connect_timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::limited(6))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36")
        .build()
        .expect("Failed to build HTTP client");

    let state = Arc::new(AppState {
        client,
        env_gemini_key,
    });

    let app = Router::new()
        .route("/", get(index_page))
        .route("/api/config", get(api_config))
        .route("/api/probe", post(api_probe))
        .route("/api/run", post(api_run))
        .with_state(state);

    let port: u16 = std::env::var("PORT")
        .unwrap_or_else(|_| "8080".to_string())
        .parse()
        .unwrap_or(8080);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!("Listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn index_page() -> Html<&'static str> {
    Html(APP_HTML)
}

async fn api_config(State(st): State<Arc<AppState>>) -> Json<Value> {
    Json(json!({
        "ok": true,
        "engine": "rust-axum",
        "server_key": !st.env_gemini_key.is_empty()
    }))
}

async fn api_probe(
    State(st): State<Arc<AppState>>,
    Json(req): Json<ProbeReq>,
) -> impl IntoResponse {
    let trimmed = req.url.trim();
    if trimmed.is_empty() {
        return Json(json!({ "ok": false, "error": "URL is empty" }));
    }
    match probe_url(&st.client, trimmed, if req.referer.is_empty() { None } else { Some(req.referer.as_str()) }).await {
        Ok(v) => Json(json!({ "ok": true, "verdict": v })),
        Err(e) => Json(json!({ "ok": false, "error": e })),
    }
}

async fn api_run(
    State(st): State<Arc<AppState>>,
    Json(mut opts): Json<RunOpts>,
) -> impl IntoResponse {
    if !opts.url.trim().is_empty() && !opts.url.contains("://") {
        opts.url = format!("https://{}", opts.url.trim());
    }
    opts.url = opts.url.trim().to_string();
    opts.depth = opts.depth.clamp(1, 5);
    opts.pages = opts.pages.clamp(2, 40);
    opts.time = opts.time.clamp(10, 180);

    let active_key = if !opts.key.trim().is_empty() {
        opts.key.trim().to_string()
    } else {
        st.env_gemini_key.clone()
    };

    let (tx, mut rx) = mpsc::channel::<(String, Value)>(200);
    let client = st.client.clone();

    tokio::spawn(async move {
        run_finder(client, opts, active_key, tx).await;
    });

    let stream = async_stream::stream! {
        while let Some((ev, data)) = rx.recv().await {
            let payload = serde_json::to_string(&data).unwrap_or_else(|_| "{}".to_string());
            yield Ok::<Event, Infallible>(Event::default().event(ev).data(payload));
        }
    };

    Sse::new(stream).keep_alive(axum::response::sse::KeepAlive::new().interval(Duration::from_secs(12)))
}

async fn probe_url(client: &reqwest::Client, raw_url: &str, referer: Option<&str>) -> Result<Value, String> {
    let parsed = Url::parse(raw_url).map_err(|_| "Invalid URL".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Only http/https URLs allowed".to_string());
    }

    let mut req = client.get(parsed.clone()).header("Accept", "*/*");
    if let Some(ref_u) = referer {
        if let Ok(ru) = Url::parse(ref_u) {
            req = req.header("Referer", ru.as_str());
        }
    }

    let resp = req.send().await.map_err(|e| format!("Request failed: {}", e))?;
    let status = resp.status().as_u16();
    let final_url = resp.url().to_string();
    let headers = resp.headers().clone();

    let mime = headers
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();

    let cd = headers
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();

    let size = headers
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());

    let mut body_buf = Vec::new();
    let mut byte_stream = resp.bytes_stream();
    while let Some(chunk_res) = byte_stream.next().await {
        match chunk_res {
            Ok(ch) => {
                if body_buf.len() + ch.len() > 2_000_000 {
                    let take = 2_000_000usize.saturating_sub(body_buf.len());
                    body_buf.extend_from_slice(&ch[..take]);
                    break;
                }
                body_buf.extend_from_slice(&ch);
            }
            Err(_) => break,
        }
    }

    let filename = extract_filename(&cd, &final_url);
    let is_attachment = cd.contains("attachment");
    let is_html = mime.starts_with("text/html") || mime.starts_with("application/xhtml");
    let has_file_ext = ext_weight(&filename) >= 20;

    let kind = if status >= 400 {
        "error"
    } else if is_attachment || (!is_html && (has_file_ext || !mime.starts_with("text/"))) {
        "file"
    } else {
        "html"
    };

    let body_text = String::from_utf8_lossy(&body_buf).to_string();

    Ok(json!({
        "kind": kind,
        "status": status,
        "final_url": final_url,
        "mime": mime,
        "size": size,
        "filename": filename,
        "body": body_text
    }))
}

fn extract_filename(cd: &str, final_url: &str) -> String {
    if let Some(pos) = cd.find("filename=") {
        let rest = &cd[pos + 9..];
        let name = rest.split(';').next().unwrap_or("").trim().trim_matches('"').trim_matches('\'');
        if !name.is_empty() {
            return name.to_string();
        }
    }
    Url::parse(final_url)
        .ok()
        .and_then(|u| u.path_segments()?.last().map(|s| s.to_string()))
        .unwrap_or_default()
}

fn ext_weight(name_or_url: &str) -> i32 {
    let low = name_or_url.to_lowercase();
    let clean = low.split('?').next().unwrap_or("");
    for (ext, w) in FILE_EXTS {
        if clean.ends_with(&format!(".{}", ext)) {
            return *w;
        }
    }
    0
}

async fn seed_adapters(client: &reqwest::Client, start_url: &str) -> Vec<ExtractedEdge> {
    let mut out = Vec::new();
    let Ok(u) = Url::parse(start_url) else { return out; };
    let host = u.host_str().unwrap_or("").trim_start_matches("www.").to_lowercase();
    let path = u.path();

    if host == "github.com" {
        let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        if segs.len() >= 2 {
            let owner = segs[0];
            let repo = segs[1].trim_end_matches(".git");
            let api_u = format!("https://api.github.com/repos/{}/{}/releases/latest", owner, repo);
            if let Ok(resp) = client
                .get(&api_u)
                .header("Accept", "application/vnd.github+json")
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(j) = resp.json::<Value>().await {
                        if let Some(assets) = j.get("assets").and_then(|a| a.as_array()) {
                            for a in assets.iter().take(15) {
                                if let (Some(dl), Some(nm)) = (
                                    a.get("browser_download_url").and_then(|x| x.as_str()),
                                    a.get("name").and_then(|x| x.as_str()),
                                ) {
                                    out.push(ExtractedEdge {
                                        url: dl.to_string(),
                                        label: nm.to_string(),
                                        ctx: "GitHub release asset".into(),
                                        from_script: false,
                                        has_dl_attr: true,
                                        is_adapter: true,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    } else if host == "drive.google.com" {
        let re = Regex::new(r"/file/d/([A-Za-z0-9_-]{10,})").unwrap();
        if let Some(cap) = re.captures(path) {
            let id = &cap[1];
            out.push(ExtractedEdge {
                url: format!("https://drive.google.com/uc?export=download&id={}", id),
                label: "Google Drive direct download".into(),
                ctx: "drive adapter".into(),
                from_script: false,
                has_dl_attr: true,
                is_adapter: true,
            });
        }
    } else if host == "dropbox.com" && (path.starts_with("/s/") || path.starts_with("/scl/")) {
        let mut dl_u = u.clone();
        let mut pairs: Vec<(String, String)> = dl_u.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
        pairs.retain(|(k, _)| k != "dl");
        pairs.push(("dl".into(), "1".into()));
        dl_u.query_pairs_mut().clear().extend_pairs(pairs);
        out.push(ExtractedEdge {
            url: dl_u.to_string(),
            label: "Dropbox direct download".into(),
            ctx: "dropbox adapter".into(),
            from_script: false,
            has_dl_attr: true,
            is_adapter: true,
        });
    }

    out
}

fn extract_edges(html: &str, base_url: &str, mine_scripts: bool) -> (String, Vec<ExtractedEdge>) {
    let base = match Url::parse(base_url) {
        Ok(u) => u,
        Err(_) => return (String::new(), Vec::new()),
    };

    let title_re = Regex::new(r"(?is)<title[^>]*>(.*?)</title>").unwrap();
    let title = title_re
        .captures(html)
        .map(|c| c[1].trim().to_string())
        .unwrap_or_default();

    let tag_re = Regex::new(r"(?is)<(a|button)\b([^>]*)>(.*?)</(?:a|button)>").unwrap();
    let attr_re = Regex::new(r#"(?is)\b(href|data-href|data-url|data-download|download)\s*=\s*(?:"([^"]*)"|'([^']*)')?"#).unwrap();
    let strip_tags_re = Regex::new(r"(?is)<[^>]+>").unwrap();

    let mut edges = Vec::new();
    let mut seen = HashSet::new();

    for cap in tag_re.captures_iter(html) {
        let attrs_str = &cap[2];
        let raw_inner = &cap[3];
        let label = strip_tags_re.replace_all(raw_inner, " ").split_whitespace().collect::<Vec<_>>().join(" ");

        let mut candidate_href: Option<String> = None;
        let mut has_dl_attr = false;

        for ac in attr_re.captures_iter(attrs_str) {
            let aname = ac[1].to_lowercase();
            if aname == "download" {
                has_dl_attr = true;
            } else if candidate_href.is_none() {
                let val = ac.get(2).or_else(|| ac.get(3)).map(|m| m.as_str().trim()).unwrap_or("");
                if !val.is_empty() && !val.starts_with('#') && !val.to_lowercase().starts_with("javascript:") {
                    candidate_href = Some(val.to_string());
                }
            }
        }

        if let Some(h) = candidate_href {
            if let Ok(abs) = base.join(&h) {
                if matches!(abs.scheme(), "http" | "https") {
                    let s = abs.to_string();
                    if seen.insert(s.clone()) {
                        edges.push(ExtractedEdge {
                            url: s,
                            label: if label.is_empty() { "Link".into() } else { label.chars().take(120).collect() },
                            ctx: String::new(),
                            from_script: false,
                            has_dl_attr,
                            is_adapter: false,
                        });
                    }
                }
            }
        }
    }

    if mine_scripts {
        let url_re = Regex::new(r#"https?://[^\s"'<>\\)\]}]{6,500}"#).unwrap();
        for m in url_re.find_iter(html) {
            let raw = m.as_str().trim_end_matches(&[',', ';', '\'', '"', ')'][..]);
            if let Ok(abs) = Url::parse(raw) {
                let s = abs.to_string();
                let low = s.to_lowercase();
                if low.ends_with(".js") || low.ends_with(".css") || low.contains("googletagmanager") || low.contains("fonts.googleapis") {
                    continue;
                }
                if ext_weight(&s) >= 20 || low.contains("download") || low.contains("release") {
                    if seen.insert(s.clone()) {
                        edges.push(ExtractedEdge {
                            url: s.clone(),
                            label: s.split('/').last().unwrap_or("Script link").chars().take(100).collect(),
                            ctx: "found in script".into(),
                            from_script: true,
                            has_dl_attr: false,
                            is_adapter: false,
                        });
                    }
                }
            }
        }
    }

    (title, edges)
}

fn score_edge(e: &ExtractedEdge, goal_tokens: &[String]) -> (i32, i32, Vec<String>) {
    let mut pf: i32 = 0;
    let mut pn: i32 = 0;
    let mut why = Vec::new();

    let low_url = e.url.to_lowercase();
    let low_lab = e.label.to_lowercase();

    let ew = ext_weight(&low_url);
    if ew >= 20 {
        pf += ew;
        pn += 8;
        why.push("file extension in URL".into());
    }
    if e.has_dl_attr {
        pf += 40;
        why.push("has download attribute".into());
    }
    if e.is_adapter {
        pf += 45;
        pn += 30;
        why.push("matched known host adapter".into());
    }
    if low_url.contains("/download") || low_url.contains("/dl/") || low_url.contains("/releases/download/") {
        pf += 22;
        pn += 24;
        why.push("download path in URL".into());
    }
    if low_lab.contains("download") || low_lab.contains("பதிவிறக்க") || low_lab.contains("get ") || low_lab.contains("mirror") {
        pf += 18;
        pn += 30;
        why.push("download/mirror button text".into());
    }
    if low_url.contains("login") || low_url.contains("signup") || low_url.contains("register") || low_url.contains("pricing") {
        pf -= 35;
        pn -= 35;
    }

    let mut matched = 0;
    for t in goal_tokens {
        if low_lab.contains(t) || low_url.contains(t) {
            matched += 1;
        }
    }
    if matched > 0 {
        pf += (matched * 10).min(30);
        pn += (matched * 10).min(30);
        why.push(format!("matches {} goal keyword(s)", matched));
    }

    (pf, pn, why)
}

async fn ask_gemini(client: &reqwest::Client, key: &str, model: &str, goal: &str, page_url: &str, edges: &[ExtractedEdge]) -> Option<usize> {
    if key.is_empty() || edges.is_empty() {
        return None;
    }
    let m = if model.trim().is_empty() { "gemini-2.5-flash-lite" } else { model.trim() };
    let list: String = edges
        .iter()
        .take(25)
        .enumerate()
        .map(|(i, e)| format!("{}: \"{}\" -> {}", i, e.label, e.url))
        .collect::<Vec<_>>()
        .join("\n");

    let prompt = format!(
        "Page: {}\nGoal: {}\nCandidates:\n{}\nPick the single best candidate index for download or next step. Reply with ONLY JSON: {{\"best_index\": 0}}",
        page_url,
        if goal.is_empty() { "file download" } else { goal },
        list
    );

    let endpoint = format!("https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent", m);
    let resp = client
        .post(&endpoint)
        .header("x-goog-api-key", key)
        .json(&json!({
            "contents": [{"parts": [{"text": prompt}]}],
            "generationConfig": {"temperature": 0.1, "maxOutputTokens": 60}
        }))
        .send()
        .await
        .ok()?;

    if !resp.status().is_success() {
        return None;
    }
    let j: Value = resp.json().await.ok()?;
    let txt = j["candidates"][0]["content"]["parts"][0]["text"].as_str()?;
    let idx_re = Regex::new(r"\b(\d+)\b").ok()?;
    let idx: usize = idx_re.captures(txt)?[1].parse().ok()?;
    if idx < edges.len() { Some(idx) } else { None }
}

async fn run_finder(
    client: reqwest::Client,
    opts: RunOpts,
    gemini_key: String,
    tx: mpsc::Sender<(String, Value)>,
) {
    let t0 = Instant::now();
    let elapsed_s = || t0.elapsed().as_secs_f64().round() as u64;
    let send_log = |lvl: &str, msg: String| {
        let _ = tx.try_send(("log".into(), json!({"t": elapsed_s(), "lvl": lvl, "msg": msg})));
    };

    if let Err(e) = Url::parse(&opts.url) {
        let _ = tx.send(("error".into(), json!({"message": format!("Invalid URL: {}", e)}))).await;
        return;
    }

    let goal_tokens: Vec<String> = opts
        .goal
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.len() > 1)
        .map(|s| s.to_string())
        .collect();

    let use_ai = opts.engine != "own" && !gemini_key.is_empty();
    if opts.engine != "own" && gemini_key.is_empty() {
        send_log("warn", "No Gemini key found; running own Rust algorithm.".into());
    }

    send_log("info", format!("Starting Rust finder on {}", opts.url));

    let mut visited: HashSet<String> = HashSet::new();
    let mut frontier: VecDeque<FrontierNode> = VecDeque::new();
    let mut explored: Vec<ExploredNode> = Vec::new();
    let mut candidates: Vec<Candidate> = Vec::new();

    let mut links_seen: usize = 0;
    let mut probes_done: usize = 0;
    let mut ai_calls: usize = 0;
    let mut notes: Vec<String> = Vec::new();

    let seeds = seed_adapters(&client, &opts.url).await;
    if !seeds.is_empty() {
        send_log("ok", format!("Adapter found {} direct candidate(s).", seeds.len()));
        for s in seeds {
            probes_done += 1;
            if let Ok(v) = probe_url(&client, &s.url, Some(&opts.url)).await {
                let kind = v["kind"].as_str().unwrap_or("html");
                let verified = kind == "file";
                candidates.push(Candidate {
                    button: s.label,
                    url: s.url.clone(),
                    final_url: v["final_url"].as_str().unwrap_or(&s.url).to_string(),
                    verified,
                    score: if verified { 95 } else { 70 },
                    why: vec!["Host adapter match".into()],
                    filename: v["filename"].as_str().unwrap_or("").to_string(),
                    mime: v["mime"].as_str().unwrap_or("").to_string(),
                    size: v["size"].as_u64(),
                });
            }
        }
    }

    frontier.push_back(FrontierNode {
        url: opts.url.clone(),
        parent: None,
        depth: 0,
        prio: 100.0,
        via: "start".into(),
    });

    let start_host = Url::parse(&opts.url).ok().and_then(|u| u.host_str().map(|h| h.to_lowercase())).unwrap_or_default();

    while let Some(node) = frontier.pop_front() {
        if t0.elapsed().as_secs() >= opts.time {
            send_log("warn", "Time limit reached.".into());
            break;
        }
        if explored.len() >= opts.pages {
            send_log("warn", "Page limit reached.".into());
            break;
        }
        if !visited.insert(node.url.clone()) {
            continue;
        }

        let nid = explored.len();
        send_log("info", format!("Layer {} -> {}", node.depth, node.url));

        let v = match probe_url(&client, &node.url, None).await {
            Ok(val) => val,
            Err(err) => {
                explored.push(ExploredNode {
                    id: nid,
                    parent: node.parent,
                    depth: node.depth,
                    url: node.url.clone(),
                    title: String::new(),
                    status: "error".into(),
                    via: node.via,
                });
                send_log("err", format!("Failed opening {}: {}", node.url, err));
                continue;
            }
        };

        let kind = v["kind"].as_str().unwrap_or("html");
        let final_url = v["final_url"].as_str().unwrap_or(&node.url).to_string();
        let filename = v["filename"].as_str().unwrap_or("").to_string();

        if kind == "file" {
            explored.push(ExploredNode {
                id: nid,
                parent: node.parent,
                depth: node.depth,
                url: final_url.clone(),
                title: filename.clone(),
                status: "file".into(),
                via: node.via.clone(),
            });
            let _ = tx.send(("node".into(), json!(explored.last().unwrap()))).await;
            candidates.push(Candidate {
                button: node.via,
                url: node.url,
                final_url,
                verified: true,
                score: 92,
                why: vec!["Confirmed direct file response".into()],
                filename,
                mime: v["mime"].as_str().unwrap_or("").to_string(),
                size: v["size"].as_u64(),
            });
            send_log("ok", "Confirmed file reached!".into());
            break;
        }

        let html = v["body"].as_str().unwrap_or("");
        let (title, mut edges) = extract_edges(html, &final_url, opts.mine);
        links_seen += edges.len();

        explored.push(ExploredNode {
            id: nid,
            parent: node.parent,
            depth: node.depth,
            url: final_url.clone(),
            title: title.clone(),
            status: "ok".into(),
            via: node.via,
        });
        let _ = tx.send(("node".into(), json!(explored.last().unwrap()))).await;

        let mut scored: Vec<(i32, i32, Vec<String>, ExtractedEdge)> = edges
            .drain(..)
            .map(|e| {
                let (pf, pn, why) = score_edge(&e, &goal_tokens);
                (pf, pn, why, e)
            })
            .collect();

        scored.sort_by(|a, b| (b.1 + b.0 / 2).cmp(&(a.1 + a.0 / 2)));

        if use_ai && !scored.is_empty() {
            let top_edges: Vec<ExtractedEdge> = scored.iter().take(20).map(|x| x.3.clone()).collect();
            ai_calls += 1;
            if let Some(chosen) = ask_gemini(&client, &gemini_key, &opts.model, &opts.goal, &final_url, &top_edges).await {
                if chosen < scored.len() {
                    scored[chosen].0 += 25;
                    scored[chosen].1 += 25;
                    scored[chosen].2.push("Selected by Gemini".into());
                }
            }
        }

        for (pf, _, why, e) in scored.iter().take(4) {
            if *pf >= 45 && probes_done < 12 {
                probes_done += 1;
                if let Ok(pv) = probe_url(&client, &e.url, Some(&final_url)).await {
                    if pv["kind"].as_str() == Some("file") {
                        candidates.push(Candidate {
                            button: e.label.clone(),
                            url: e.url.clone(),
                            final_url: pv["final_url"].as_str().unwrap_or(&e.url).to_string(),
                            verified: true,
                            score: (*pf).min(100),
                            why: why.clone(),
                            filename: pv["filename"].as_str().unwrap_or("").to_string(),
                            mime: pv["mime"].as_str().unwrap_or("").to_string(),
                            size: pv["size"].as_u64(),
                        });
                        send_log("ok", format!("Verified file: {}", e.label));
                    }
                }
            }
        }

        if node.depth < opts.depth {
            let mut added = 0;
            for (_, pn, why, e) in scored.into_iter().take(6) {
                if pn < 10 && !e.is_adapter {
                    continue;
                }
                if !opts.cross {
                    let eh = Url::parse(&e.url).ok().and_then(|u| u.host_str().map(|h| h.to_lowercase())).unwrap_or_default();
                    if eh != start_host {
                        continue;
                    }
                }
                if !visited.contains(&e.url) {
                    let lbl = e.label.clone();
                    frontier.push_back(FrontierNode {
                        url: e.url,
                        parent: Some(nid),
                        depth: node.depth + 1,
                        prio: pn as f64,
                        via: lbl,
                    });
                    added += 1;
                    let _ = why;
                }
                if added >= 4 {
                    break;
                }
            }
        }

        let _ = tx.send((
            "progress".into(),
            json!({
                "pages": explored.len(),
                "links": links_seen,
                "probes": probes_done,
                "ai_calls": ai_calls,
                "seconds": elapsed_s(),
                "found": candidates.iter().any(|c| c.verified)
            }),
        ))
        .await;
    }

    candidates.sort_by(|a, b| b.verified.cmp(&a.verified).then(b.score.cmp(&a.score)));
    let best = candidates.first().cloned();
    if best.is_none() {
        notes.push("No download link or confirmed file was found within limits.".into());
        notes.push("Some sites load buttons via JavaScript or block automated requests.".into());
    }

    let _ = tx
        .send((
            "result".into(),
            json!({
                "best": best,
                "notes": notes,
                "stats": {
                    "pages": explored.len(),
                    "links": links_seen,
                    "probes": probes_done,
                    "ai_calls": ai_calls,
                    "seconds": elapsed_s(),
                    "found": candidates.iter().any(|c| c.verified)
                }
            }),
        ))
        .await;
}
