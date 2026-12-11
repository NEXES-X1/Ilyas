# NexMsg deployment

NexMsg is an early-stage end-to-end encrypted text messenger prototype. Its full application source is stored as ordered Base64 parts in `nexmsg-source.b64.*` and reconstructed during Render/Netlify builds. The branch is isolated as `nexmsg` so the repository's existing files and `main` branch are preserved.

## Services

- `nexmsg-api`: Rust/Axum API on Render.
- `nexmsg-db`: a dedicated Render PostgreSQL database.
- `nexmsg-frontend`: static frontend published separately.

The backend obtains `DATABASE_URL` through a Render Blueprint database reference. No database password or API secret is committed to GitHub. Frontend `config.js` contains only the public API origin.

## Security status

This is not an independently audited secure messenger. It does not implement a reviewed PAKE, forward secrecy, a ratchet, authenticated first-contact key distribution, encrypted file transfer, account recovery or device key sync. Metadata remains visible to the service. Do not use this version for highly sensitive communications.
