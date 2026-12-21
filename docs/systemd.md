# Running cookie-jar under systemd

This page shows one way to run a bot that reads cookies from `cookie-jar` as a hardened systemd service. The example unit is [`examples/systemd/dlbot.service`](../examples/systemd/dlbot.service).

**Everything here is an example to adapt.** The service user `dlbot`, the bot binary `/usr/local/bin/dlbot`, `/var/lib/cookie-jar`, `/run/dlbot` and `/etc/credstore/cookie-jar.identity` are placeholders. Change them consistently in the commands and in the unit.

## What the unit sets up

| Concern | How the example handles it |
|---|---|
| Service user | A dedicated system user (`dlbot`) with no login shell. The bot and its `cookie-jar` calls run as that user. |
| cookie-jar data | `StateDirectory=cookie-jar` creates `/var/lib/cookie-jar` (owned by the service user, mode `0700`), and `COOKIE_JAR_HOME` points `cookie-jar` at it. |
| Age identity | `LoadCredential=` reads a root-only `0600` file and gives the service a private copy. `COOKIE_JAR_IDENTITY_FILE=%d/cookie-jar-identity` points `cookie-jar` at that copy. The identity never sits in the unit or the environment. |
| Materialized cookies | `RuntimeDirectory=dlbot` creates `/run/dlbot` (mode `0700`) and removes it when the service stops. `UMask=0077` keeps any other file the bot writes private. |
| Sandboxing | `NoNewPrivileges`, `ProtectSystem=strict`, `ProtectHome`, `PrivateTmp`, `PrivateDevices`, kernel and cgroup protections, no capabilities, and only `AF_UNIX`/`AF_INET`/`AF_INET6` sockets. |

`systemd-analyze verify` accepts the unit, and `systemd-analyze security` rates it `3.0 OK`. Because of `ProtectSystem=strict`, the service can only write to its state and runtime directories. If your bot writes downloads somewhere else, add that path with `ReadWritePaths=`.

## One-time setup

Run these as root. The examples use `sudo`.

1. Create the service user:

   ```bash
   useradd --system --home-dir /var/lib/cookie-jar --shell /usr/sbin/nologin dlbot
   install -d -o dlbot -g dlbot -m 0700 /var/lib/cookie-jar
   ```

2. Initialize the jar as that user and write the bot identity. `init` asks for a master password and writes the identity file with mode `0600`:

   ```bash
   sudo -u dlbot env COOKIE_JAR_HOME=/var/lib/cookie-jar \
     cookie-jar init --identity-file /var/lib/cookie-jar/identity.tmp
   ```

   Note the public key it prints, and put it in the extension settings.

3. Move the identity into the root-only credential store, where `LoadCredential=` reads it:

   ```bash
   install -d -m 0700 /etc/credstore
   install -o root -g root -m 0600 /var/lib/cookie-jar/identity.tmp /etc/credstore/cookie-jar.identity
   shred -u /var/lib/cookie-jar/identity.tmp   # or rm -f where shred is not meaningful
   ```

4. Install and start the unit:

   ```bash
   install -m 0644 examples/systemd/dlbot.service /etc/systemd/system/dlbot.service
   systemctl daemon-reload
   systemctl enable --now dlbot.service
   ```

Import bundles as the service user. `import` only needs the public key in `config.json`, not the identity:

```bash
sudo -u dlbot env COOKIE_JAR_HOME=/var/lib/cookie-jar cookie-jar import /path/to/bundle.json
```

### Older systemd (before 250) or no credentials

The `%d` specifier needs systemd 250 or later. On older systems, keep the identity as a `0600` file owned by the service user, and point `cookie-jar` at it directly instead of using `LoadCredential=`:

```bash
install -o dlbot -g dlbot -m 0600 /var/lib/cookie-jar/identity.tmp /var/lib/cookie-jar/identity
rm -f /var/lib/cookie-jar/identity.tmp
```

```ini
# replaces the LoadCredential= and COOKIE_JAR_IDENTITY_FILE= lines
Environment=COOKIE_JAR_IDENTITY_FILE=/var/lib/cookie-jar/identity
```

This is weaker. The file is readable by the service user at all times, not only by this service, and it lives next to the database, so a copy of `/var/lib/cookie-jar` includes the key.

## Using cookies from the bot

Prefer `cookie-jar use`, which streams cookies to stdout and writes no file:

```bash
cookie-jar use --site example.com --profile Default | yt-dlp --cookies - "https://example.com/..."
```

If a tool needs a file path, materialize into the private runtime directory and remove the file when the job ends:

```bash
#!/bin/sh
set -eu
cookies="$RUNTIME_DIRECTORY/example.com.txt"   # /run/dlbot, set by RuntimeDirectory=
trap 'rm -f "$cookies"' EXIT
cookie-jar materialize --site example.com --profile Default --out "$cookies"
yt-dlp --cookies "$cookies" "https://example.com/..."
```

Child processes inherit `COOKIE_JAR_IDENTITY_FILE` (a path, not the key). Do not pass `COOKIE_JAR_IDENTITY` or `COOKIE_JAR_PASSWORD` to a service: they would put the secret in the process environment.
