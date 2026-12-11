use actix_web::{get, post, web, App, HttpResponse, HttpServer, Responder};
use serde_json::json;
use std::{fs, fs::OpenOptions, io::{Read, Write}, hint::black_box, path::Path, sync::OnceLock, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

static START: OnceLock<Instant> = OnceLock::new();
const DISK_TEST_BYTES: usize = 16 * 1024 * 1024;
const NET_DOWNLOAD_BYTES: u64 = 5_000_000;
const NET_UPLOAD_BYTES: usize = 2 * 1024 * 1024;

fn read_trim(path: &str) -> Option<String> { fs::read_to_string(path).ok().map(|s| s.trim().to_string()) }
fn parse_limit(s: &str) -> Option<u64> { if s == "max" { None } else { s.parse().ok() } }

fn memory_info() -> serde_json::Value {
    let current = read_trim("/sys/fs/cgroup/memory.current").and_then(|v| v.parse::<u64>().ok());
    let limit = read_trim("/sys/fs/cgroup/memory.max").and_then(|v| parse_limit(&v));
    let (used, max, source) = if current.is_some() {
        (current, limit, "cgroup v2")
    } else {
        let used = read_trim("/sys/fs/cgroup/memory/memory.usage_in_bytes").and_then(|v| v.parse().ok());
        let max = read_trim("/sys/fs/cgroup/memory/memory.limit_in_bytes").and_then(|v| v.parse().ok());
        (used, max.filter(|v: &u64| *v < (1_u64 << 60)), "cgroup v1")
    };
    let rss_kb = fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()));
    json!({
        "container_used_mb": used.map(|v| v as f64 / 1048576.0),
        "container_limit_mb": max.map(|v| v as f64 / 1048576.0),
        "container_available_mb": match (used, max) { (Some(u), Some(m)) => Some(m.saturating_sub(u) as f64 / 1048576.0), _ => None },
        "container_usage_percent": match (used, max) { (Some(u), Some(m)) if m > 0 => Some(u as f64 / m as f64 * 100.0), _ => None },
        "process_rss_mb": rss_kb.map(|v| v as f64 / 1024.0),
        "source": source
    })
}

fn cpu_quota_cores() -> Option<f64> {
    if let Some(v) = read_trim("/sys/fs/cgroup/cpu.max") {
        let mut p = v.split_whitespace();
        let quota = p.next()?.parse::<f64>().ok()?;
        let period = p.next()?.parse::<f64>().ok()?;
        if quota > 0.0 && period > 0.0 { return Some(quota / period); }
        return None;
    }
    let q = read_trim("/sys/fs/cgroup/cpu/cpu.cfs_quota_us")?.parse::<f64>().ok()?;
    let p = read_trim("/sys/fs/cgroup/cpu/cpu.cfs_period_us")?.parse::<f64>().ok()?;
    if q > 0.0 && p > 0.0 { Some(q / p) } else { None }
}

fn cpu_usage_usec() -> Option<u64> {
    let s = read_trim("/sys/fs/cgroup/cpu.stat")?;
    s.lines().find_map(|line| {
        let mut p = line.split_whitespace();
        if p.next()? == "usage_usec" { p.next()?.parse().ok() } else { None }
    }).or_else(|| {
        let ns = read_trim("/sys/fs/cgroup/cpuacct/cpuacct.usage")?.parse::<u64>().ok()?;
        Some(ns / 1000)
    })
}

async fn cpu_usage_percent() -> Option<f64> {
    let quota = cpu_quota_cores()?;
    let before = cpu_usage_usec()?;
    actix_web::rt::time::sleep(Duration::from_millis(500)).await;
    let after = cpu_usage_usec()?;
    let used_cpu_seconds = after.saturating_sub(before) as f64 / 1_000_000.0;
    Some((used_cpu_seconds / (0.5 * quota) * 100.0).clamp(0.0, 100.0))
}

#[get("/")]
async fn home() -> impl Responder {
    HttpResponse::Ok().content_type("text/html; charset=utf-8").body(r##"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Render Rust Bench v2</title>
<style>
*{box-sizing:border-box}body{margin:0;padding:22px;background:#edf3ff;color:#172554;font-family:system-ui,Arial}.wrap{max-width:950px;margin:auto}h1{color:#2563eb;margin-bottom:4px}.muted{color:#64748b}.grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:14px}.card{background:#fff;border-radius:18px;padding:20px;margin:14px 0;box-shadow:0 8px 28px #1e3a8a10;min-width:0}.metric{font-size:27px;font-weight:700;color:#2563eb;overflow-wrap:anywhere}.label{color:#475569}.btn{width:100%;padding:14px;border:0;border-radius:11px;background:#2563eb;color:white;font-size:16px;font-weight:600;margin-top:10px}.btn:disabled{opacity:.55}.out{white-space:pre-wrap;overflow-wrap:anywhere;background:#f8fafc;border-radius:10px;padding:12px;min-height:45px;color:#334155}.tag{display:inline-block;background:#dbeafe;color:#1d4ed8;border-radius:20px;padding:5px 10px;font-size:12px}@media(max-width:520px){body{padding:14px}.grid{grid-template-columns:1fr 1fr}.card{padding:15px}.metric{font-size:22px}}
</style></head><body><main class="wrap"><h1>⚡ Render Rust Bench v2</h1><div class="muted">Container-aware server benchmark and diagnostics</div><p><span class="tag">Capped tests</span> <span class="tag">No persistent test files</span></p>
<div class="grid"><section class="card"><div class="label">CPU quota</div><div class="metric" id="cpuq">--</div></section><section class="card"><div class="label">Container RAM</div><div class="metric" id="ram">--</div></section><section class="card"><div class="label">Process RSS</div><div class="metric" id="rss">--</div></section><section class="card"><div class="label">App uptime</div><div class="metric" id="uptime">--</div></section></div>
<section class="card"><h2>Live system status</h2><div id="status" class="out">Loading...</div><button class="btn" onclick="refreshStatus()">Refresh status</button></section>
<section class="card"><h2>CPU benchmark</h2><div class="muted">Fixed workload, single request at a time.</div><button class="btn" onclick="runTest('cpu','/api/benchmark/cpu',this)">Start CPU test</button><pre id="cpuout" class="out">Not started</pre></section>
<section class="card"><h2>RAM read / write benchmark</h2><div class="muted">Temporary in-process memory buffer, up to 32 MB.</div><button class="btn" onclick="runTest('ramtest','/api/benchmark/ram',this)">Start RAM test</button><pre id="ramtestout" class="out">Not started</pre></section>
<section class="card"><h2>Disk read / write benchmark</h2><div class="muted">Writes and reads a temporary 16 MB file, then deletes it.</div><button class="btn" onclick="runTest('disk','/api/benchmark/disk',this)">Start disk test</button><pre id="diskout" class="out">Not started</pre></section>
<section class="card"><h2>Network speed benchmark</h2><div class="muted">Tests Render server outbound download and upload to Cloudflare. Requires outbound internet access.</div><button class="btn" onclick="runTest('network','/api/benchmark/network',this)">Start network test</button><pre id="networkout" class="out">Not started</pre></section>
<section class="card"><h2>HTTP latency / RPS</h2><div class="muted">20 sequential requests to this service.</div><button class="btn" onclick="httpTest(this)">Start HTTP test</button><pre id="httpout" class="out">Not started</pre></section>
<section class="card"><h2>Health endpoint</h2><pre id="health" class="out">/api/health</pre></section>
</main><script>
async function refreshStatus(){try{const t=performance.now(),r=await fetch('/api/status',{cache:'no-store'}),d=await r.json();document.getElementById('cpuq').textContent=d.cpu_quota_cores==null?'Unavailable':d.cpu_quota_cores.toFixed(2)+' cores';const m=d.memory||{};document.getElementById('ram').textContent=m.container_limit_mb==null?(m.container_used_mb==null?'Unavailable':'Used '+m.container_used_mb.toFixed(1)+' MB'):((m.container_used_mb==null?'?':m.container_used_mb.toFixed(1))+' / '+m.container_limit_mb.toFixed(1)+' MB');document.getElementById('rss').textContent=m.process_rss_mb==null?'Unavailable':m.process_rss_mb.toFixed(1)+' MB';document.getElementById('uptime').textContent=d.app_uptime_seconds+' sec';document.getElementById('status').textContent=JSON.stringify(d,null,2)+'\nDashboard request: '+(performance.now()-t).toFixed(1)+' ms';}catch(e){document.getElementById('status').textContent='Error: '+e}}
async function runTest(id,url,b){b.disabled=true;const out=document.getElementById(id+'out');out.textContent='Running test...';try{const r=await fetch(url,{method:'POST'}),d=await r.json();out.textContent=JSON.stringify(d,null,2);if(!r.ok)out.textContent='HTTP '+r.status+'\n'+out.textContent;}catch(e){out.textContent='Test failed: '+e}finally{b.disabled=false;refreshStatus()}}
async function httpTest(b){b.disabled=true;const out=document.getElementById('httpout');out.textContent='Testing 20 requests...';try{let a=[];for(let i=0;i<20;i++){let s=performance.now();let r=await fetch('/api/health',{cache:'no-store'});if(!r.ok)throw Error('HTTP '+r.status);await r.text();a.push(performance.now()-s)}let avg=a.reduce((x,y)=>x+y,0)/a.length;out.textContent='Requests: 20\nAverage: '+avg.toFixed(2)+' ms\nFastest: '+Math.min(...a).toFixed(2)+' ms\nSlowest: '+Math.max(...a).toFixed(2)+' ms\nSequential RPS: '+(1000/avg).toFixed(2);}catch(e){out.textContent='Error: '+e}finally{b.disabled=false}}
refreshStatus();setInterval(refreshStatus,10000);
</script></body></html>"##)
}

#[get("/api/health")]
async fn health() -> impl Responder { HttpResponse::Ok().json(json!({"status":"ok","timestamp":now()})) }

#[get("/api/status")]
async fn status() -> impl Responder {
    let uptime = START.get_or_init(Instant::now).elapsed().as_secs();
    let cpu_usage = cpu_usage_percent().await;
    HttpResponse::Ok().json(json!({
        "app_uptime_seconds": uptime,
        "cpu_quota_cores": cpu_quota_cores(),
        "cpu_usage_percent_of_quota": cpu_usage,
        "memory": memory_info(),
        "timestamp": now(),
        "notes": "CPU and memory values use cgroup limits when available. Missing values mean the container limit could not be read."
    }))
}

#[post("/api/benchmark/cpu")]
async fn cpu_benchmark() -> impl Responder {
    let start = Instant::now();
    let iterations: u64 = 5_000_000;
    let mut value = 0.0_f64;
    for i in 1..=iterations { value += black_box((i as f64).sqrt()); }
    let elapsed = start.elapsed().as_secs_f64();
    HttpResponse::Ok().json(json!({"test":"cpu","iterations":iterations,"time_ms":elapsed*1000.0,"iterations_per_second":iterations as f64/elapsed,"checksum":value,"cpu_quota_cores":cpu_quota_cores()}))
}

#[post("/api/benchmark/ram")]
async fn ram_benchmark() -> impl Responder {
    const SIZE: usize = 32 * 1024 * 1024;
    let start_write = Instant::now();
    let mut data = vec![0u8; SIZE];
    for (i, byte) in data.iter_mut().enumerate() { *byte = (i % 251) as u8; }
    black_box(&data);
    let write_secs = start_write.elapsed().as_secs_f64();
    let start_read = Instant::now();
    let checksum: u64 = data.iter().map(|v| *v as u64).sum();
    black_box(checksum);
    let read_secs = start_read.elapsed().as_secs_f64();
    HttpResponse::Ok().json(json!({"test":"ram","buffer_mb":32,"write_time_ms":write_secs*1000.0,"write_mb_per_sec":32.0/write_secs,"read_time_ms":read_secs*1000.0,"read_mb_per_sec":32.0/read_secs,"checksum":checksum,"note":"Process memory benchmark, not a hardware memory bandwidth certification."}))
}

#[post("/api/benchmark/disk")]
async fn disk_benchmark() -> impl Responder {
    let path = std::env::temp_dir().join(format!("render-rust-bench-{}-{}.tmp", std::process::id(), now()));
    let data = vec![0x5Au8; DISK_TEST_BYTES];
    let write_start = Instant::now();
    let write_result = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&path)?;
        file.write_all(&data)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_result { let _ = fs::remove_file(&path); return HttpResponse::InternalServerError().json(json!({"error":"disk write failed","details":e.to_string()})); }
    let write_secs = write_start.elapsed().as_secs_f64();
    let read_start = Instant::now();
    let mut read_data = Vec::with_capacity(DISK_TEST_BYTES);
    let read_result = fs::File::open(&path).and_then(|mut f| f.read_to_end(&mut read_data));
    let read_secs = read_start.elapsed().as_secs_f64();
    let _ = fs::remove_file(&path);
    if let Err(e) = read_result { return HttpResponse::InternalServerError().json(json!({"error":"disk read failed","details":e.to_string()})); }
    let mb = DISK_TEST_BYTES as f64 / 1048576.0;
    HttpResponse::Ok().json(json!({"test":"disk","file_size_mb":mb,"write_time_ms":write_secs*1000.0,"write_mb_per_sec":mb/write_secs,"read_time_ms":read_secs*1000.0,"read_mb_per_sec":mb/read_secs,"bytes_read":read_data.len(),"note":"Temporary file is deleted after the test. Results depend on the container filesystem and cache."}))
}

#[post("/api/benchmark/network")]
async fn network_benchmark() -> impl Responder {
    let client = match reqwest::Client::builder().timeout(Duration::from_secs(25)).build() {
        Ok(c) => c, Err(e) => return HttpResponse::InternalServerError().json(json!({"error":e.to_string()}))
    };
    let download_url = format!("https://speed.cloudflare.com/__down?bytes={}", NET_DOWNLOAD_BYTES);
    let dstart = Instant::now();
    let download = match client.get(download_url).send().await {
        Ok(r) if r.status().is_success() => match r.bytes().await { Ok(b) => b.len(), Err(e) => return HttpResponse::BadGateway().json(json!({"error":"download read failed","details":e.to_string()})) },
        Ok(r) => return HttpResponse::BadGateway().json(json!({"error":"download test endpoint returned an error","status":r.status().as_u16()})),
        Err(e) => return HttpResponse::BadGateway().json(json!({"error":"download test failed","details":e.to_string()}))
    };
    let dsecs = dstart.elapsed().as_secs_f64();
    let upload_data = vec![0x41u8; NET_UPLOAD_BYTES];
    let ustart = Instant::now();
    let upload_response = match client.post("https://speed.cloudflare.com/__up").body(upload_data).send().await {
        Ok(r) => r,
        Err(e) => return HttpResponse::BadGateway().json(json!({"error":"upload test failed","details":e.to_string()}))
    };
    let usecs = ustart.elapsed().as_secs_f64();
    if !upload_response.status().is_success() { return HttpResponse::BadGateway().json(json!({"error":"upload test endpoint returned an error","status":upload_response.status().as_u16()})); }
    HttpResponse::Ok().json(json!({
        "test":"network","target":"Cloudflare speed test","download_bytes":download,
        "download_mbps":download as f64 * 8.0 / dsecs / 1_000_000.0,
        "download_time_seconds":dsecs,"upload_bytes":NET_UPLOAD_BYTES,
        "upload_mbps":NET_UPLOAD_BYTES as f64 * 8.0 / usecs / 1_000_000.0,
        "upload_time_seconds":usecs,
        "note":"Measures this Render instance's internet path to Cloudflare, not the visitor's phone or home internet. External test availability and routing affect results."
    }))
}

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() }

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    START.get_or_init(Instant::now);
    let port = std::env::var("PORT").unwrap_or_else(|_| "10000".to_string()).parse::<u16>().unwrap_or(10000);
    println!("Render Rust Bench v2 listening on {port}");
    HttpServer::new(|| App::new().service(home).service(health).service(status).service(cpu_benchmark).service(ram_benchmark).service(disk_benchmark).service(network_benchmark))
        .bind(("0.0.0.0", port))?.run().await
}
