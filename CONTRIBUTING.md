# Contributing to Cookie Master Bot

The headless/bot sibling of [cookie-master](https://github.com/snowfox-rubait/cookie-master):
the extension downloads an age-encrypted bundle file instead of POSTing to a
local listener, and `cookie-jar` imports/decrypts it on a server. No TUI, no
HTTP listener.

> **Never share real cookies, age private keys/identities, auth tokens, passwords, or encrypted bundles** — not in issues, PRs, screenshots, or chat. Anyone with your cookies has your sessions. Use dummy data (`example.com`, throwaway keys) for reports and demos.

## Layout

- `cookie-jar/` — Rust CLI (`init`/`import`/`list`/`use`/`materialize`/`export`/`delete`/`rename`/`pubkey`)
- `cookie-grabber/` — Chrome/Chromium extension (Manifest V3, plain JS, no build step)
- `cookie-grabber-firefox/` — Firefox/Zen extension (Manifest V2, plain JS, no build step)
- `MANUAL.md` — verified extension install / permanent-install guide
- `.github/workflows/release.yml` — tag-triggered (`v*`) release builds
- `.github/workflows/ci.yml` — `cargo test` on push/PR

## Dev setup

Requires Rust 1.75+ (SQLite is bundled).

```bash
git clone https://github.com/snowfox-rubait/cookie-master-bot
cd cookie-master-bot/cookie-jar
cargo build
cargo test
```

For end-to-end testing, `cookie-jar init` a throwaway jar, put its public key
in the extension (Settings tab or `HARDCODED_JAR_PUBLIC_KEY` in `popup.js`),
download a bundle for a dummy site, and `cookie-jar import` it. Never test
with a production jar identity or real session cookies in fixtures/logs.

## Before submitting a PR

- `cargo test` passes in `cookie-jar/` (CI runs this). Bundle-validation
  changes need tests — see the existing tests in `cookie-jar/src/cli.rs`.
- Run `cargo fmt` and `cargo clippy` on code you touched; don't reformat
  unrelated files in the same PR (the tree is not fully fmt-clean yet).
- Extension changes: test in a real browser, state browser/version, and keep
  `MANUAL.md` in sync if install steps change.
- Larger changes: open an issue first.

## Security disclosure

See [SECURITY.md](SECURITY.md). Do not file exploitable details — or any real
credentials/bundles — in a public issue.
