# Ilyas Chat (Rust)

A lightweight temporary two-person chat app built with Rust, Axum, Tokio, and a static HTML/CSS/JavaScript frontend.

## Features

- Five-digit numeric room codes.
- Exactly two people per room: the creator and one invited participant.
- Fast, non-overlapping message polling (about once per second).
- Up to 200 retained messages per room, a 2,000-character message limit, and a cap of 200 active rooms.
- Per-IP limits on room creation and join attempts, per-member message rate limiting, and bounded rate-limit storage.
- Message sender identity is taken from the server-issued member token, not from message text submitted by the browser.
- Either participant can close the room for everyone. Closing removes the room, member records, and messages from server memory.
- Rooms automatically expire after one hour without activity.
- All room and message data are held in process memory only. Nothing is written to a database or disk.
- Responsive blue/white glass-style interface.

## Run locally

    cargo run

Open http://localhost:3000.

The server uses the PORT environment variable when supplied (default: 3000).

## Deploy on Render

- Runtime: Rust
- Build command: cargo build --release
- Start command: cargo run --release
- Use one running instance. The app stores room state in process memory, so a restart, redeploy, or instance replacement clears every active room. Multiple instances do not share room state.

## Security and privacy

This is a temporary chat prototype, not a zero-knowledge or end-to-end encrypted messenger. Messages are held in plaintext in the server process while a room is active, so the server operator could read them. HTTPS protects traffic in transit, but does not change that server-side visibility.

Five-digit codes are convenient but have limited entropy. Join-attempt rate limiting reduces casual guessing; a room code should not be treated as a password or used for sensitive conversations. Do not share passwords, financial information, or confidential material.

A room is deleted immediately when either participant uses the Close chat button. If nobody closes it, the inactivity cleaner removes it after one hour. A process restart also clears all active rooms.
