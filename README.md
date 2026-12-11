# TempChat (Rust)

A lightweight temporary room-chat web app built with Rust, Axum, Tokio, and a static HTML/CSS/JavaScript frontend.

## Features

- Create a temporary room and invite others with a six-character room code.
- Join without an account or registration.
- Near-real-time chat updates using lightweight polling.
- Up to 50 members per room, 500 retained messages, and 4,000 characters per message.
- Rooms are removed after one hour without activity.
- Messages and rooms exist only in server memory. They are not written to a database or disk.
- Closing a room as its creator immediately removes it and its messages.
- Responsive blue/white glass-style interface.

## Run locally

```bash
cargo run
```

Open http://localhost:3000.

The server uses the `PORT` environment variable when supplied (default: 3000).

## Deploy on Render

Create a new **Web Service** from this GitHub repository.

- Runtime: Rust
- Build command: `cargo build --release`
- Start command: `./target/release/ilyas-temp-chat`

Use one running instance. The application stores room state in process memory, so a restart, redeploy, or instance replacement clears every active room. Multiple instances do not share room state.

## Important security and privacy notes

This is a temporary chat prototype, not a zero-knowledge or end-to-end encrypted messenger. Messages are held in plaintext in the server process while a room is active, so the server operator could read them. Deploy behind HTTPS and do not use it for passwords, sensitive personal information, or confidential conversations.

The one-hour expiry is based on inactivity, not a guaranteed one-hour lifetime. Active rooms remain alive while participants continue polling or sending messages. In-memory storage means a process crash or restart clears all chats.
