# Render KeepAlive

A lightweight Rust dashboard and background HTTP pinger for keeping a Render Free Web Service active.

## What it does

- Responsive dark glass dashboard for Chrome and Brave (and modern mobile browsers).
- Live process uptime timer, ping counts, success rate, last response and last error.
- Server-side background GET requests to `TARGET_URL` at a configurable interval.
- Small Axum + Tokio service; no database, no frontend framework, no client-side dependency.
- `/health` endpoint for an external uptime monitor.

## Deploy as a separate Render Web Service

Set the Render service **Root Directory** to `render-keepalive`.

- Build command: `cargo build --release`
- Start command: `./target/release/render-keepalive`

Environment variables:

| Name | Required | Default | Description |
|---|---|---|---|
| `TARGET_URL` | Yes | none | Full URL of the Render service to keep active, e.g. `https://your-app.onrender.com/health` |
| `PING_INTERVAL_SECONDS` | No | `600` | Target ping interval, clamped to 60–3600 seconds |
| `RUST_LOG` | No | `info` | Log verbosity |

After deployment, open the dashboard URL. Configure an external uptime checker (for example, UptimeRobot) to request **this monitor's** `/health` endpoint every 5 minutes. That external request keeps the monitor service receiving traffic; its own background worker then pings `TARGET_URL` every 10 minutes.

## Important limitations

- This does not override Render's policies, quotas, restarts, or availability. Free instances can still restart or become unavailable.
- A Free Web Service has a monthly instance-hour allowance. Running a second service consumes its own instance hours too.
- The monitor is not a guaranteed uptime solution. External monitoring is required to keep this monitor itself receiving inbound traffic.
- Use a public HTTP/HTTPS health endpoint that you own or are authorised to monitor. The target URL is configured by the service owner through environment variables, not by an unauthenticated public form.
- Ping success means the target returned a successful HTTP response; it does not prove every feature of the target application is healthy.
