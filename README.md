# Temp Chat (Rust)

Temporary 2-user chat. Create room gives a 6-digit code; the second user joins with it.
Text and images (max ~2 MB) are supported. Nothing is saved to disk. Delete chat removes
the room and all its messages for both users.

## Run locally
cargo run
Open http://localhost:10000

## Render settings
- Runtime: Rust
- Build command: cargo build --release
- Start command: ./target/release/temp-chat
- Plan: Free (service sleeps when idle)
