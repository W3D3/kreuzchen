# Development

Prerequisites: Rust stable, Node 24 and the [Tauri 2 Linux dependencies](https://v2.tauri.app/start/prerequisites/) on Linux. On NixOS (or with Nix installed), `nix develop` opens a shell with everything, including the GSettings schemas the GTK file dialogs need; or run commands as `nix develop -c <cmd>`.

```sh
npm ci
npm run tauri dev       # run the app
npm test                # frontend tests (vitest)
npm run check           # svelte-check
cargo test --workspace  # engine and backend tests
npm run tauri build     # installers under target/release/bundle/
```

Layout: `crates/engine` (YAML parsing and scoring), `src-tauri` (Tauri shell), `src` (Svelte UI).

## Responsive

The window opens at 1000×800 and cannot get smaller than 720×600 (`tauri.conf.json`). Below 720px the result table's scale column collapses, and every screen is checked down to that size. Check new screens at 720, 1000 and 1920px wide and 600px high, in light and dark.

- Screens sit in a centred column of 56rem (896px), so above ~950px only the margins grow. The editor gets 80rem because its tables need the width.
- The header shows its tab labels only when they fit (`labelsFit` in `src/lib/nav.ts`; the widths are measured). Otherwise it shows icons with tooltips. Short labels go in the header; screen titles keep the full name.
- Rows with actions (`flex flex-wrap`, text in `min-w-0 flex-1`) wrap their buttons below the text instead of squeezing it. Long questionnaire titles in secondary lines truncate with a `title` tooltip. File names and other unbroken strings get `wrap-anywhere`.
- Editor tables use one grid template for header and rows. Below 1100px the item rows wrap onto two lines, in the same order, so Tab order does not change.
- Do not change the entry grid's layout to fit a width; keyboard entry depends on it.

## CI and releases

- Every push and PR runs the test job (`.github/workflows/ci.yml`).
- Every push to `main` additionally builds Windows, macOS (universal) and Linux bundles and uploads them as workflow artifacts.
- Pushing a `v*` tag publishes a GitHub release with all installers (`.github/workflows/release.yml`).

## Updates

Installed apps check `releases/latest/download/latest.json` at start and offer to install a newer version. `tauri-action` builds the signed update bundles and uploads `latest.json` with each release. To ship an update, bump the version in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, then push a new `v*` tag.

Update bundles are signed with a minisign key. The public key is in `src-tauri/tauri.conf.json`. The private key and its password are the repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. If the private key is lost, installed apps can no longer update and need a manual reinstall with a new key. On Linux only the AppImage updates itself; `.deb` and `.rpm` installs need a reinstall.

## The `local/` folder

`local/` is gitignored. It holds copyrighted material (source PDFs and their definitions) that must never be committed or bundled. Commits, PRs, docs and code never name specific questionnaires; committed tests and examples use only the invented definitions in `examples/definitions/`.

`crates/engine/tests/local.rs` checks that every `local/definitions/*.yaml` loads, and grades the hand-scored cases in `local/cases/<definition name>/*.json`:

```json
{ "input": { "fields": {}, "answers": { "1": 0, "2": 3 } }, "expect": { "gesamt": 42 }, "verdict": "…" }
```

`verdict` is optional. The test skips itself when `local/` is absent, which is the case in CI.

## Questionnaire format

The reference example is [`examples/definitions/beispiel.yaml`](examples/definitions/beispiel.yaml). Top-level keys:

- `schema`, `id`, `version`, `title`: format version (currently `1`), a unique ID, the definition version and the display title.
- `cutoff_compare`: optional, how scores are compared with cut-offs, `">="` (default) or `">"`.
- `min_app`: optional, the oldest Kreuzchen version that can open the file, e.g. `"0.4.0"`. Set it when the file uses a newer feature: older versions then show „Update nötig“ instead of an error. Versions before 0.4.0 do not know this key. Files using the English expression names of 0.5.0 (`missing`, `X.present`, field `subject_id`) declare `min_app: "0.5.0"`. Files using `count(…)`, or derived values that read fields, items or `missing`, declare `min_app: "0.6.0"`; validation rejects them otherwise. Files with `validity` declare `min_app: "0.7.0"`. The form editor has no field for `min_app`: saving from the form raises it to the version the expressions need (never lowers it).
- `answer_sets`: named lists of answer labels, in order; the position is the answer value. `default_answers` names the set used by items that do not set `answers`.
- `shortcuts`: optional entry keys per answer set, one character per answer in order, e.g. `ja_nein: nj`. Sets without an entry use `0`, `1`, `2`, ….
- `keys`: named scoring tables. An item's `key` is a table name or an inline list mapping answer position to points (reverse-keyed items use e.g. `[3, 2, 1, 0]`).
- `fields`: patient/session inputs (`text`, `number`, `checkbox`) with an `id` usable in expressions.
- `scales`: scored groups with an `id`, `label` and optional `cutoff`. Items add their points to their `scale`.
- `derived`: computed values with an `id` and a `value` expression (e.g. `X + Y`), optionally with a `cutoff`. They are shown like scales (results table, copied text, PDF) and usable in rules like scales.
- `sections`: the questionnaire pages, each with a `title`, optional `intro` and `items`. Items have a number `n` or an `id`, `text`, and optionally `scale`, `key` and `answers`.
- `result`: the IDs shown in the result table, in order.
- `norms`: optional norm tables (e.g. T-values). `name` is the label (default `T`), `bands` the severity labels by lower bound (`{ from: 60, label: mild }`, ascending), and `tables` maps a scale or derived ID to `{ raw score: norm value }`. A raw score that is not listed takes the next lower listed one, as with a printed table that skips rows. Example: [`examples/definitions/beispiel_normen.yaml`](examples/definitions/beispiel_normen.yaml).
- `rules`: named boolean expressions (`id`, `label`, `when`) that may reference earlier rules.
- `caveats`: warnings shown when their `when` expression is true. They stand above the verdict (on screen, in the PDF and in the copied text) and appear whether or not the result is valid.
- `validity`: optional criteria that must all hold for the result to be interpretable, each with a `require` expression and an `invalid` text. When any `require` is false, the result is invalid: there is no verdict, every failed criterion's `invalid` text is shown in its place under „Nicht auswertbar“, and norm values, bands, the PDF profile and „über Cut-off“ marks are left out. Raw scores with their cut-offs, rules and missing answers are still shown, marked as not interpretable. Needs `min_app: "0.7.0"`.
- `verdict`: ordered list; the first entry whose `when` is true gives the text; the entry with `else` is the fallback.

Expression names: `X` is the score of scale or derived value `X`; `X.cutoff` is its cut-off; `X.over` is true when it reaches the cut-off per `cutoff_compare`. Field IDs, item IDs and rule IDs are usable as variables, `missing` is the number of unanswered items, and `X.missing` the unanswered items of scale `X`. A number field `F` that may stay empty is checked with `F.present`, e.g. `age.present and age > 24`: `and`/`or` stop once the left side decides. Expressions support `+` and `/`, comparisons, `and`, `or` and `not`. Derived values may have decimals (e.g. a mean `K / 9`); results show at most two, as `3,67`. Derived values see scales, fields, item IDs, `missing` and earlier derived values, but not rules (rules are evaluated after them and may use them).

`count(a, b, …)` is the number of true conditions, from 0 to the number of conditions. It takes at least one condition; each must be true or false. All conditions are evaluated. An unanswered item has the empty answer, so `k1 == "Ja"` is simply false and does not count; check `missing` or `X.missing` in a caveat when that matters. Conditions repeat what a rule says instead of naming the rule, because derived values are computed before rules. Example, the number of events ticked in at least one of two life phases:

```yaml
derived:
  - id: anzahl_ereignisse
    label: Anzahl unterschiedlicher Ereignisse
    value: count(k1 == "Ja" or e1 == "Ja", k2 == "Ja" or e2 == "Ja", k3 == "Ja" or e3 == "Ja")
    cutoff: 2
rules:
  - { id: mehrfach, label: "Mindestens zwei Ereignisse", when: anzahl_ereignisse.over }
```

Validity criteria state what must be true, unlike `when`, which says when something applies. Example, the missing-answer limits of a score sheet:

```yaml
min_app: "0.7.0"
validity:
  - { require: SBew.missing <= 0, invalid: "SBew: mehr als 0 fehlende Antworten – nicht auswertbar." }
  - { require: SKog.missing <= 2, invalid: "SKog: mehr als 2 fehlende Antworten – nicht auswertbar." }
  - { require: missing <= 6, invalid: "Mehr als 6 fehlende Antworten – die Auswertung ist nicht zulässig." }
caveats:
  - { when: age.present and age > 65, text: "Für dieses Alter nicht normiert." }
```

Inside `{ … }` flow mappings the commas of `count(…)` split the entry: quote the expression there, e.g. `{ id: n, label: N, value: 'count(a, b)' }`.

### Upgrading 0.4 data

Up to 0.4.0, folder names, keys and expression names were German. 0.5.0 uses English names only and converts old data once (`crates/engine/src/migrate.rs`, `src-tauri/src/migrate.rs`, `migrate` in `crates/registry/src/config.rs`; all marked `shortcut:` for removal once no 0.4 data is left).

| 0.4 | 0.5 |
| --- | --- |
| `fehlend`, `X.fehlend`, `X.gesetzt` | `missing`, `X.missing`, `X.present` |
| field `id: kennung`, default `anonym`; record key `kennung` | `subject_id`, `anonymous`; `subject_id` |
| app folders `definitionen/`, `auswertungen/`, `entwuerfe/` | `definitions/`, `results/`, `drafts/` |
| server `config.yaml` `praxen:` / `fragebogen:`, folder `definitionen/` | `practices:` / `questionnaires:`, `definitions/` |

- Definitions: expressions are rewritten with the engine's tokenizer, so only names change, never text in strings. The file is edited in place (comments stay) and re-parsed; if that does not give exactly the upgraded definition, it is re-serialized instead. `min_app: "0.5.0"` is added. A file that does not parse, or already uses `missing` or `subject_id` as a name, stays as it is. To upgrade files by hand: `cargo run -p kreuzchen-engine --example upgrade -- <file.yaml>…` (also validates them).
- App, first start of 0.5.0: copies the data folder (without caches) to `backup-0.4-<UTC time>/` inside it, renames the folders (merging into existing new ones without overwriting; a taken name gets `-0.4`), rewrites results and drafts (keys, and the definition hash for definitions it upgrades), then upgrades local definitions, and writes `migrated-0.5.0`. Each write is atomic and each step skips finished work, so a crash is completed by the next start. Unconvertible files are listed in a banner. Importing a 0.4 export upgrades it too.
- Bibliothek files (`registry/`) are not rewritten: their hash must keep matching the server's, or the app would show "Update verfügbar" and saved results would count as outdated. They are upgraded in memory when loaded. Once the Bibliothek publishes the English version (with `min_app: "0.5.0"`), it arrives as a normal update.
- Server start: renames `definitionen/`, and rewrites the keys in `config.yaml` (comments and key hashes kept, previous file as `config.yaml.bak`). Definition files keep their bytes, so apps see no update; files in the old format, from disk or a GitHub repo, load through the in-memory upgrade and are served unchanged, so 0.4.0 apps keep working.

## Registry server

`crates/registry` (`kreuzchen-registry`) serves questionnaire definitions to practices over HTTP: `GET /healthz`, `GET /v1/questionnaires` and `GET /v1/questionnaires/{id}` (HTTP Basic auth, read-only). `/v1/fragebogen[/{id}]` answers the same for the 0.4.0 app, until no 0.4.0 clients are left. With an admin token set, it also serves an admin page and API under `/admin` (see [Admin](#admin)).

The app never shows the word "registry". Users see the server as the **Bibliotheksserver** and its questionnaires as the **Bibliothek**. Internal names (`registry/`, `registry.json`, command names, the binary and image) stay as they are.

Layout of the data directory (`/data` in the container, `--data DIR` otherwise):

```
config.yaml          # practices: user, key_hash, allowed questionnaire ids; optional source
definitions/*.yaml   # questionnaire definitions, one file each (source type local, the default)
github/              # synced snapshot (source type github), written by the server only
```

A sample is in [`crates/registry/example/`](crates/registry/example/). Its `config.yaml` ships with a placeholder `key_hash` that the server rejects ("ungültiger key_hash") until you replace it with one from `kreuzchen-registry key`. Run it with `kreuzchen-registry serve [--data DIR] [--port N]` (defaults `/data` and `8080`, bound to `0.0.0.0`). The server exits non-zero if the config or any definition is invalid. Each request is logged to stderr as `user path status`; keys are never logged.

Add a practice (or use **Praxen → Praxis anlegen** in `/admin`, see [Admin](#admin)):

1. `kreuzchen-registry key` prints `key:` (give it to the practice, it is shown once) and `key_hash:` (argon2id).
2. Add an entry to `practices` in `config.yaml` with a unique `user`, the `key_hash` and the `questionnaires` ids the practice may fetch.
3. Put new definitions in `definitions/` if needed.
4. Restart the server; hand edits on disk are read at startup (and before each `/admin` write, which builds on them; a broken edit makes the admin write fail without changing anything). Changes made through `/admin` apply at once.

### Admin

Set `KREUZCHEN_ADMIN_TOKEN` to a long random secret (`openssl rand -base64 32`) to enable it. Unset or empty, every `/admin` route answers 404 and the server stays read-only, as before. The startup line says `admin on` or `admin off`.

`/admin` is a German page built into the binary. It asks for the token and keeps it in `sessionStorage` (gone when the tab closes). It follows the app's colours, light and dark. The **Fragebögen** tab uploads, replaces and deletes questionnaires and ticks which practices see each one. With a `type: github` source it instead shows the source (repo, branch, synced commit and age), a **Jetzt synchronisieren** button, the last sync error and the files that were not taken over; upload, replace and delete are disabled there (see [GitHub as the source](#github-as-the-source)). The **Praxen** tab adds practices, issues a new key and deletes practices. A new key is generated on the server exactly like `kreuzchen-registry key`. Only its argon2id hash goes into `config.yaml`; the plaintext key is in the response once, shown once in a dialog with a copy button, and never logged or stored.

API (`Authorization: Bearer <token>`; practice Basic credentials are rejected here, and the token is rejected on `/v1`):

| Request | Effect |
|---|---|
| `GET /admin/api/questionnaires` | `{"practices": [user…], "questionnaires": [{id, title, version, hash, practices}…]}` |
| `POST /admin/api/questionnaires` (YAML body) | Adds `definitions/<id>.yaml`. `409` if the id exists. |
| `PUT /admin/api/questionnaires/{id}` (YAML body) | Replaces the file; the previous version goes to `<file>.bak`. The id in the file must match. |
| `DELETE /admin/api/questionnaires/{id}` | Removes it from every practice in `config.yaml`, then renames the file to `<file>.bak`. |
| `PUT /admin/api/questionnaires/{id}/practices` (JSON `["user"…]`) | Sets exactly these practices as the ones that see it. |
| `POST /admin/api/practices` (JSON `{"user", "questionnaires": [id…]}`) | Adds a practice; `user` is 1–64 of `a–z 0–9 _ -`. `409` if it exists. Returns `201 {"user", "key"}`. |
| `POST /admin/api/practices/{user}/key` | New key; the old one stops working at once. Returns `{"user", "key"}`. |
| `DELETE /admin/api/practices/{user}` | Removes the practice; its key stops working at once. |
| `GET /admin/api/sync` | `{"source": "local"}`, or with GitHub `{source, repo, branch, path, sha, checked_at, error, invalid: [{file, error}…]}` (`sha`: commit of the published set; `checked_at`: Unix seconds of the last successful check). |
| `POST /admin/api/sync` | Syncs now and returns the same status. `409` with a `local` source. |

Uploads are capped at 1 MiB (`413`) and checked exactly like files at startup (engine parse and validation, safe id); on any error the response is `400` with the message and nothing is written. Each write goes to a `.tmp` file that is then renamed over the target, admin requests run one at a time, and after each write the server reloads the data directory, so practices see the change on their next list or download. Only one backup per file is kept; the next replace or delete overwrites it.

When the admin rewrites `config.yaml`, all practices, key hashes and lists are kept, but **comments and formatting in `config.yaml` are lost**. Keep notes elsewhere.

The data directory must be writable by the server (uid `65532` in the image): `sudo chown -R 65532:65532 <dir>`. A fresh named volume already is. Mounted `:ro`, the practice API works as before and admin writes fail with an error.

### GitHub as the source

Instead of managing questionnaires through `/admin`, a deployment can take them from a folder in a GitHub repo. It is one or the other: with a `type: github` source, `definitions/` is ignored, and upload, replace and delete answer `409` ("Im Git-Modus nicht verfügbar – Änderungen bitte im Repository vornehmen"). Practices, key hashes and the questionnaire-to-practice assignments stay in `config.yaml` on the server and are never read from git; assigning still works in `/admin`.

```yaml
source:
  type: github             # default: local
  repo: owner/questionnaires
  branch: main
  path: questionnaires     # folder of the YAML files in the repo; "" for the top level
  interval_minutes: 5      # optional, default 5
practices:
  - ...
```

**Keep the questionnaire repo private.** Some questionnaires are copyrighted and must not be published.

Access uses a fine-grained personal access token limited to that one repo with **Contents: read-only**, passed as `KREUZCHEN_GITHUB_TOKEN`. It is sent only as the `Authorization` header to the GitHub API and never logged or shown. A public repo works without it (60 requests per hour per IP, enough for the default interval).

The server syncs at start, every `interval_minutes`, and on "Jetzt synchronisieren" in `/admin` (`POST /admin/api/sync`). A sync asks for the branch head (`GET /repos/{owner}/{repo}/commits/{branch}`). If the sha is unchanged, it stops there. Otherwise it lists that commit's tree one folder at a time down to `path` (`GET /repos/{owner}/{repo}/git/trees/{sha}`) and downloads only the `*.yaml`/`*.yml` files directly in `path`, each as a raw blob (`GET /repos/{owner}/{repo}/git/blobs/{sha}`), over HTTPS (no git binary, no SSH). Nothing outside `path` is listed or downloaded, so large files elsewhere in the repo (such as source PDFs) cost nothing. A file whose blob is unchanged since the last sync is not downloaded again (until a restart). A file over 1 MiB is not downloaded and counts as invalid. Each file is checked like an upload. The valid set is written to a new `github/<sha>-<millis>/` directory, and then `github/current` is switched to it, so practices see either the old or the new set on their next request, never a mix, without a restart.

- An invalid file is not published: its last good version stays (a new file stays out), and `/admin` lists it with the error.
- A failed fetch (network, rate limit, wrong token, `path` missing in the repo, a file list GitHub reports as truncated) keeps the current set online and shows the error in `/admin`; the next interval tries again.
- A questionnaire removed from the repo disappears with the next sync. Its assignments in `config.yaml` stay and apply again if it comes back.
- Before the first successful sync after a fresh install, the set is empty.

There is no webhook; changes arrive within `interval_minutes` or on a manual sync. The startup line says `source github owner/repo@branch` or `source local`, and each sync logs one line.

The token is a bearer secret: serve `/admin` only over HTTPS (reverse proxy or tunnel), never plain HTTP over the internet. Consider restricting `/admin` at the proxy to your own IPs.

### Support tickets

Practices send questions, bug reports, feedback and wishes from the app (Einstellungen → Support & Feedback, or „Feedback zu diesem Fragebogen“ on a result). The server stores one JSON file per ticket in `tickets/` in the data directory (`000012.json`), written atomically, one write at a time. Tickets work with both sources. A ticket holds the practice, type, subject, message, optional reply email, optional questionnaire reference (id, title, version, hash), app version and OS, its status (`open`/`done`), an internal `admin_note`, and a thread of `replies` (`{id, author: practice|admin, created_at, message}`, oldest first, `id` counting from 1 within the ticket).

| Request | Auth | Effect |
|---|---|---|
| `POST /v1/uploads?name=<file name>` | practice | One attachment as the raw request body, for a ticket sent afterwards. `201 {"id", "name", "size", "type"}`. |
| `POST /v1/tickets` | practice | New ticket, optionally with `"attachments": [upload ids]`. `201 {"id"}`. |
| `GET /v1/tickets/{id}/attachments/{n}` | practice | Download an attachment of one of its **own** tickets; any other is `404`. |
| `GET /v1/tickets` | practice | The practice's own tickets: `id, created_at, type, subject, message, questionnaire, status, replies, attachments`. Never the `admin_note` or the reply email. |
| `POST /v1/tickets/{id}/replies` (`{"message"}`) | practice | Reply on one of its **own** tickets; any other id answers `404`. Returns the ticket as above. |
| `GET /admin/api/tickets[?status=open\|done][&questionnaire=<id>]` | admin | All tickets with every field, open first. `questionnaire=` (empty) selects the general ones. |
| `PATCH /admin/api/tickets/{id}` (`{"status"?, "admin_note"?}`) | admin | Status and internal note. |
| `POST /admin/api/tickets/{id}/replies` (`{"message"}`) | admin | Admin reply; the practice sees it in the app. Returns the full ticket. |
| `GET /admin/api/tickets/{id}/attachments/{n}` | admin | Download an attachment. |
| `GET /admin/api/notify` | admin | `{"channels": ["discord"…], "public_url"}`: which notification channels are set up, never their secrets. |
| `POST /admin/api/notify/test` | admin | Sends a test message to every channel: `{"results": [{channel, ok, error}…]}`; `409` when none is set up. |

- **A practice reply on a `done` ticket re-opens it** (status `open`), so it shows up again under open tickets. Admin replies and status changes leave the status as it is.
- Limits: subject 1–200 characters, message and each reply 1–10 000, reply email ≤ 254, request body 64 KiB. Each practice may create 10 tickets and send 10 replies per hour (two separate budgets, in memory) → `429`. Admins have no limit. Error messages name the field, never its content.
- The app keeps which admin replies the user has opened on the device only (`localStorage`, highest seen admin reply id per ticket) and marks tickets with newer ones „neue Antwort“. There is no read state on the server.
- `/admin` → **Feedback** lists the tickets with the last activity and who wrote last; the dialog shows the thread, a reply box and the internal note. `/admin#ticket-12` opens ticket 12 directly (after the login, if needed).
- Ticket files written before replies existed load unchanged (no `replies` key means an empty thread).

#### Attachments and questionnaire requests

Practices send new questionnaires through the type **Fragebogen anfragen** (`questionnaire_request`): the subject is the questionnaire's name, the message describes it (use, age group, scoring notes), and the blank form, scoring sheet or manual pages come as attachments. Attachments work on every ticket type, not on replies.

- Allowed: PDF, JPEG, PNG and HEIC/HEIF, decided by the file's first bytes (magic bytes), never by its name. Anything else answers `415`.
- Limits, the same in app and server (`crates/engine/src/attachment.rs`): **25 MB per file, 10 files and 100 MB per ticket**. A larger file answers `413` while it streams in. Each practice may start 60 uploads per hour (`429`). Only the upload route accepts a large body; every other route keeps its limit.
- Flow: the app uploads each file on its own (`POST /v1/uploads`, with progress), then sends the ticket with the upload ids. The ticket is created only when every id is a finished upload of the same practice and the limits hold. The server moves the files into the ticket's folder and then writes the ticket file. That write is the commit point: if it fails, the files go back to staging and no ticket exists. A failed upload stops the app before the ticket. A retry sends only the files that are missing.
- Unused uploads stay in staging for 24 hours. When a practice has 10 files or 100 MB waiting, its oldest unused upload is dropped to make room, so an abandoned attempt never blocks the next one.
- File names are display text only: the server keeps the last path component without control characters and quotes (at most 120 characters, with an extension that matches the type) and stores the files by number. Downloads send the stored type, `Content-Disposition: attachment` and `X-Content-Type-Options: nosniff`. File names and contents are never logged; the log line names only the route (`/v1/uploads`).
- **Disk safety:** an upload is refused with `507` and „zu wenig freien Speicher“ when it would leave less than 1 GiB free on the data volume. Set `KREUZCHEN_MIN_FREE_MB` to change the reserve (`0` only checks that the file itself fits).
- Storage in the data directory:

  ```
  tickets/000014.json                 the ticket, with "attachments": [{id, name, size, type}]
  tickets/000014/attachments/1.pdf    its files, named by number
  uploads/<id>.bin + <id>.json        finished uploads waiting for their ticket
  uploads/<id>.part                   an upload in progress
  ```

  At start and before each upload the server deletes `.part` files and incomplete uploads older than an hour, unused uploads older than 24 hours, and ticket folders that have no ticket file (a creation that died before its commit).
- **Backups:** attachments live in the data volume next to the tickets. Back up the whole data directory (`tickets/` with its subfolders); `uploads/` holds only temporary files.
- Practices see the names and sizes of their own tickets' attachments under „Meine Anfragen“ and can save them again. `/admin` → Feedback filters by type („Fragebogen-Anfragen“) and lists each ticket's attachments with type, size and a download button.

### Notifications

The server can push a short notice when a practice creates a ticket or replies on one. Admin replies and admin status changes never notify. Each channel is optional and set through environment variables only (never in `config.yaml`); empty counts as unset. The startup line names the active channels (`notify discord,telegram` or `notify off`), and `/admin` → Feedback shows them with a **Testnachricht senden** button.

| Variable | Channel |
|---|---|
| `KREUZCHEN_DISCORD_WEBHOOK_URL` | Discord incoming webhook. `POST {"content", "allowed_mentions": {"parse": []}}`. |
| `KREUZCHEN_TELEGRAM_BOT_TOKEN` + `KREUZCHEN_TELEGRAM_CHAT_ID` | Telegram Bot API `sendMessage` (`{"chat_id", "text"}`). Both or neither: one alone stops the server at start. |
| `KREUZCHEN_NOTIFY_WEBHOOK_URL` | Generic JSON webhook: `POST {"event": "new_ticket"\|"new_reply"\|"test", "ticket_id", "practice", "type", "questionnaire": {id, title, version}\|null, "attachments": {count, bytes}, "url"}`. |
| `KREUZCHEN_PUBLIC_URL` | Base URL of this server, e.g. `https://bibliothek.example.org`. Notices link to `<url>/admin#ticket-12`. Unset: notices have no link. |

**Privacy: a notice carries metadata and the link only**, for example `Neues Ticket #12 – praxis_mitsche – Fehler – SRS-2 4–18 (v2)`, `Neue Fragebogen-Anfrage #14 – praxis_mitsche – 4 Anhänge (12 MB)` or `Neue Antwort auf Ticket #12 – praxis_mitsche`. The subject (for a request: the questionnaire's name), the message, replies, the reply email and attachment names or contents are never sent to Discord, Telegram or the webhook; read them in `/admin` behind the link. The tests in `crates/registry/src/notify.rs` and `crates/registry/tests/notify.rs` check every request body for that.

Delivery never blocks or fails the ticket request: it starts in the background once the ticket is stored, with a 10-second timeout per attempt and up to three retries (after 2, 10 and 30 seconds) on network errors, `429` and `5xx`. Other errors are not retried. A notice that still fails is dropped and logged as `notify <channel>: Ticket #12 nicht zugestellt (… Versuche): <status>`. Logs and the test button's errors contain the channel and the HTTP status, never the token or the webhook URL. Notices are not stored, so one sent while the server restarts can be lost; the ticket itself is safe.

Discord setup:

1. In Discord, open the server settings → **Integrationen** → **Webhooks** → **Neuer Webhook**, pick the channel, and copy the webhook URL.
2. Set `KREUZCHEN_DISCORD_WEBHOOK_URL` to it. The URL is a secret: anyone with it can post to the channel.

Telegram setup:

1. In Telegram, message [@BotFather](https://t.me/BotFather), send `/newbot`, and follow the steps. BotFather replies with the bot token (`123456789:AA…`). Set it as `KREUZCHEN_TELEGRAM_BOT_TOKEN`.
2. Open the new bot and send it any message (e.g. `/start`). A bot cannot write to you before you write to it.
3. Get the chat id: open `https://api.telegram.org/bot<token>/getUpdates` in a browser. The answer contains `"chat":{"id":123456789,…}`. That number is the chat id of your direct chat with the bot; set it as `KREUZCHEN_TELEGRAM_CHAT_ID`. For a group, add the bot to the group, send a message there, and use the group's id from `getUpdates` (negative, e.g. `-1001234567890`).
4. Restart the server, open `/admin` → Feedback and click **Testnachricht senden**.

Published image: `ghcr.io/w3d3/kreuzchen-registry` (amd64). `.github/workflows/registry.yml` builds the image for every change to the engine or the registry and publishes it when a `registry-v*` tag is pushed, e.g. `registry-v0.1.0` → tags `0.1.0`, `0.1` and `latest`. The registry is versioned separately from the app. The image contains only the server, never definitions or keys.

Container: `docker build -f crates/registry/Dockerfile -t kreuzchen-registry .` builds a static musl binary into a distroless, non-root image (`EXPOSE 8080`, `VOLUME /data`). [`docker-compose.example.yml`](crates/registry/docker-compose.example.yml) mounts the data directory writable and passes `KREUZCHEN_ADMIN_TOKEN` (and, for a `type: github` source, `KREUZCHEN_GITHUB_TOKEN`; for notifications the variables in [Notifications](#notifications)) from the environment or an `.env` file. `docker compose restart` applies hand edits to the data.

The server speaks plain HTTP. Run it behind a Cloudflare tunnel or another HTTPS reverse proxy (required when the admin token is set) and add a rate-limit rule on `/v1/` and `/admin/api/` to throttle guessing.
