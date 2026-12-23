# Security and privacy

Duskytunes is two Rust programs: a daemon (`duskytunesd`) that owns playback, account state,
filesystem access and network integrations, and a native window (`duskytunes-ui`) that draws it and
talks to the daemon over a Unix socket in a `0700` directory. The daemon uses the operating system's
WebKitGTK for the Google sign-in window and for hidden, isolated JavaScript runtimes. No interface
is rendered by a web view.

## Keep the system WebView current

Duskytunes does **not** bundle its own WebKit engine. On Arch/CachyOS/Dusky, WebKitGTK is supplied and
patched by the system package manager. Keep the machine fully updated with `pacman -Syu`.

At the time of the v2.4.1 hardening pass (September 2026), WebKitGTK **2.52.6** is the stable
security baseline. WebKitGTK advisory WSA-2026-0005 lists vulnerabilities affecting releases before
2.52.6. `./scripts/diagnostics.sh` reports the installed WebKitGTK version without exposing private
paths or account information.

## WebView / IPC design

- The remote Google login page and the hidden cipher/PoToken JavaScript runtimes have no way to call
  the daemon's methods: those are served only on its Unix socket.
- Portable playlist files accept YouTube Music track metadata only. Local-file identifiers contain
  filesystem paths for native local playback, so they are deliberately refused by portable
  export/import rather than leaking machine paths into a shareable JSON file.
- Settings, external URLs, Listen Together endpoints and media parameters are validated in the
  daemon. A client is never treated as an authorization boundary.
- Authenticated proxy URLs are rejected, and an invalid legacy proxy setting is discarded before
  the networking stack starts, so proxy credentials are not returned to clients.
- Internet Radio playback accepts only an opaque station id. The daemon resolves the
  cached/Radio Browser station record and rejects literal localhost/private/link-local stream
  addresses rather than accepting a client-supplied URL.
- Radio Browser discovery accepts only official `*.api.radio-browser.info` mirrors and bounds
  each directory response before parsing it.
- Persisted radio-station records are re-normalized through the same URL policy when a queue is
  restored, so records written by an older release cannot bypass current stream validation.
- The Google sign-in WebView can navigate only to HTTPS Google/YouTube hosts.
- External links are opened by passing a validated HTTP(S) URL directly to the OS opener. They are
  never interpolated into a shell command.
- Local track ids contain a native path for offline playback, but Rust verifies that exact path is
  present in the native-scanned `local_tracks` database before it can be handed to mpv. A forged
  `LOCAL:` id therefore cannot open an arbitrary file.
- Account cookies, delegated YouTube identity values, visitor data, queue internals and stream URLs
  are deliberately excluded from the settings IPC API.
- The optional Listen Together relay bounds WebSocket frame/message sizes, room count, queue length,
  pending suggestions and each client's outbound queue. It binds to localhost by default; use a TLS
  reverse proxy when deliberately exposing it as a public `wss://` endpoint.

## Local secrets and files

Session state is stored in the application-data directory. On Unix, Duskytunes sets its app data
and cache directories to mode `0700` and its SQLite state database to `0600`.

Do **not** attach the application-data directory, SQLite database, browser session data, or raw
application logs to public bug reports. They may contain account/session material or local media
paths.

For support, prefer:

```sh
./scripts/diagnostics.sh
```

The diagnostics script intentionally excludes account details, cookies, tokens, local media paths,
hostnames and configured network endpoints.

## Dependency monitoring

GitHub Dependabot monitors Rust and GitHub Actions dependencies weekly. The
`Security audit` workflow also runs RustSec (`cargo audit`) on main and on a weekly schedule.

## Reporting a vulnerability

If you discover a bug that exposes credentials or session data, do not post the secret publicly.
Revoke or sign out the affected session first, then report the issue with sanitized reproduction
steps through GitHub's private vulnerability-reporting channel when available.
