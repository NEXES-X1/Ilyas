use actix_web::{get, web, App, HttpResponse, HttpServer, Responder};
use serde_json::json;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use sysinfo::System;

#[get("/")]
async fn home() -> impl Responder {
    HttpResponse::Ok().content_type("text/html").body(
        r#"<!DOCTYPE html>
<html>
<head>
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Render Rust Benchmark</title>
<style>
*{box-sizing:border-box}
body{
    margin:0;
    padding:25px;
    background:#eef4ff;
    font-family:Arial;
    color:#172554;
}
.container{max-width:850px;margin:auto}
h1{color:#2563eb}
.card{
    background:white;
    padding:20px;
    margin:15px 0;
    border-radius:16px;
    box-shadow:0 5px 20px #0001;
}
.grid{display:grid;grid-template-columns:1fr 1fr;gap:12px}
.value{font-size:26px;font-weight:bold;color:#2563eb}
button{
    background:#2563eb;
    color:white;
    border:0;
    padding:14px;
    border-radius:10px;
    width:100%;
    font-size:16px;
    margin-top:10px;
}
pre{white-space:pre-wrap;overflow-wrap:anywhere}
</style>
</head>
<body>
<div class="container">
<h1>⚡ Render Rust Bench</h1>
<p>Server performance monitoring dashboard</p>

<div class="grid">
<div class="card">CPU Usage<div class="value" id="cpu">--</div></div>
<div class="card">RAM Usage<div class="value" id="ram">--</div></div>
<div class="card">Uptime<div class="value" id="uptime">--</div></div>
<div class="card">Response<div class="value" id="response">--</div></div>
</div>

<div class="card">
<h3>CPU Benchmark</h3>
<button onclick="benchmark()">Start CPU Test</button>
<p id="result">Waiting...</p>
</div>

<div class="card">
<h3>HTTP Benchmark</h3>
<button onclick="httpTest()">Start HTTP Test</button>
<pre id="httpresult">Waiting...</pre>
</div>

<div class="card">
<h3>Server Information</h3>
<pre id="info">Loading...</pre>
</div>
</div>

<script>
async function refresh(){
 try{
  let start=performance.now();
  let r=await fetch('/api/status');
  let d=await r.json();
  document.getElementById('response').textContent=
    (performance.now()-start).toFixed(1)+' ms';
  document.getElementById('cpu').textContent=
    d.cpu.toFixed(1)+'%';
  document.getElementById('ram').textContent=
    d.ram_used+' MB';
  document.getElementById('uptime').textContent=
    d.uptime+' sec';
  document.getElementById('info').textContent=
    JSON.stringify(d,null,2);
 }catch(e){}
}
async function benchmark(){
 let el=document.getElementById('result');
 el.textContent='Running CPU test...';
 try{
  let r=await fetch('/api/benchmark');
  let d=await r.json();
  el.textContent=
   'Iterations: '+d.iterations+
   '\\nTime: '+d.time_ms+' ms'+
   '\\nOperations/sec: '+d.ops_per_sec;
 }catch(e){el.textContent=e.toString()}
}
async function httpTest(){
 let el=document.getElementById('httpresult');
 el.textContent='Testing...';
 let times=[];
 for(let i=0;i<20;i++){
  let s=performance.now();
  await fetch('/api/health');
  times.push(performance.now()-s);
 }
 let avg=times.reduce((a,b)=>a+b,0)/times.length;
 el.textContent='Requests: 20\\nAverage: '+avg.toFixed(2)+
 ' ms\\nFastest: '+Math.min(...times).toFixed(2)+
 ' ms\\nSlowest: '+Math.max(...times).toFixed(2)+' ms';
}
refresh();
setInterval(refresh,5000);
</script>
</body>
</html>"#
    )
}

#[get("/api/health")]
async fn health() -> impl Responder {
    HttpResponse::Ok().json(json!({
        "status":"ok",
        "timestamp": now()
    }))
}

#[get("/api/status")]
async fn status() -> impl Responder {
    let mut sys = System::new_all();
    sys.refresh_all();

    let cpu = sys.global_cpu_info().cpu_usage();
    let ram = sys.used_memory() / 1024 / 1024;

    HttpResponse::Ok().json(json!({
        "cpu": cpu,
        "ram_used": ram,
        "total_ram_mb": sys.total_memory() / 1024 / 1024,
        "uptime": System::uptime(),
        "timestamp": now(),
        "cpus": sys.cpus().len()
    }))
}

#[get("/api/benchmark")]
async fn benchmark() -> impl Responder {
    let start = Instant::now();
    let iterations: u64 = 2_000_000;

    let mut result = 0.0_f64;

    for i in 1..=iterations {
        result += (i as f64).sqrt();
    }

    let elapsed = start.elapsed().as_secs_f64();
    let ops = iterations as f64 / elapsed;

    HttpResponse::Ok().json(json!({
        "iterations": iterations,
        "time_ms": elapsed * 1000.0,
        "ops_per_sec": ops as u64,
        "checksum": result
    }))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let port = std::env::var("PORT")
        .unwrap_or_else(|_| "10000".to_string())
        .parse::<u16>()
        .unwrap_or(10000);

    println!("Rust Benchmark Server running on {}", port);

    HttpServer::new(|| {
        App::new()
            .service(home)
            .service(health)
            .service(status)
            .service(benchmark)
    })
    .bind(("0.0.0.0", port))?
    .run()
    .await
        }
