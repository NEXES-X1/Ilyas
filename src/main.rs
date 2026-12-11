use std::io::{Read, Write};
use std::net::TcpListener;

fn main() -> std::io::Result<()> {
    let port = std::env::var("PORT").unwrap_or_else(|_| "10000".to_string());
    let listener = TcpListener::bind(format!("0.0.0.0:{port}"))?;
    println!("Ilyas Rust web server listening on port {port}");

    for incoming in listener.incoming() {
        let mut stream = match incoming {
            Ok(stream) => stream,
            Err(error) => {
                eprintln!("Connection error: {error}");
                continue;
            }
        };

        let mut request = [0_u8; 2048];
        let _ = stream.read(&mut request);

        let body = r###"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  <meta name="theme-color" content="#0b1220">
  <title>Ilyas | Rust Web</title>
  <style>
    *{box-sizing:border-box}body{margin:0;min-height:100vh;display:grid;place-items:center;padding:24px;font-family:Inter,ui-sans-serif,system-ui;background:radial-gradient(circle at 15% 15%,#183d75 0,transparent 38%),linear-gradient(145deg,#07101f,#101d33);color:#eef5ff}
    main{width:min(680px,100%);padding:clamp(28px,6vw,56px);border:1px solid #ffffff24;border-radius:28px;background:#ffffff0c;backdrop-filter:blur(18px);box-shadow:0 28px 90px #0007}
    .pill{display:inline-flex;align-items:center;gap:9px;padding:8px 13px;border-radius:99px;background:#1b9c6a22;color:#83efbd;font-size:13px;border:1px solid #83efbd44}
    .dot{width:8px;height:8px;border-radius:50%;background:#4be29b;box-shadow:0 0 14px #4be29b}
    h1{font-size:clamp(38px,8vw,64px);letter-spacing:-.055em;line-height:1.02;margin:25px 0 14px}
    p{color:#b7c7df;line-height:1.7;font-size:16px}.meta{display:flex;gap:12px;flex-wrap:wrap;margin-top:30px}
    .meta span{padding:10px 13px;border-radius:12px;background:#ffffff0c;border:1px solid #ffffff16;color:#d7e5f8;font-size:13px}
    footer{margin-top:36px;color:#8295b2;font-size:12px}
  </style>
</head>
<body><main>
  <div class="pill"><i class="dot"></i> SYSTEM ONLINE</div>
  <h1>Built with Rust.<br>Ready for the web.</h1>
  <p>Your Render service is serving this page from a native Rust HTTP server. This is a lightweight starter app with no external crate dependencies.</p>
  <div class="meta"><span>⚙ Rust</span><span>☁ Render</span><span>🔒 HTTPS at edge</span></div>
  <footer>ILYAS WEB · Powered by Rust</footer>
</main></body></html>"###;

        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\n\r\n{}",
            body.len(),
            body
        );
        stream.write_all(response.as_bytes())?;
        stream.flush()?;
    }
    Ok(())
}
