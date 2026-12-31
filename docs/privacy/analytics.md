# Visit statistics (Micaforge)

Cogore counts page visits with Micaforge, the operator's own analytics service (Internet
Technology Services LLC, servers in Germany). It uses no cookie and no other company gets the
data. Site id 58, domain `cogore.com`.

## In the browser

`apps/web/src/layouts/Root.astro` loads `https://api.micaforge.com/mf.js` after the page has
loaded. It does not load:

- on a host other than `cogore.com`, in a development server, or offline;
- in an embed on another site;
- when the browser sends Global Privacy Control or Do Not Track.

| Setting | Effect |
|---|---|
| `respectDnt` | a second guard for Do Not Track in the script |
| `outbound`, `downloads`, `vitals` off | no link clicks, no downloads, no speed values |
| `stripQuery` | the query of the page address and of the referrer stays in the browser |
| `mask` | `/u/*`, `/s/*`, `/d/*` and `/room/*` go out as the pattern, with no handle or id |
| `exclude` | `/signin/**` and `/recover` send nothing |

Sent: page address, referrer, language, time zone, screen and window size, time on the page,
scroll depth. The request itself has the IP address and the user agent.

Stored: the fields above, browser, system and device type (from the user agent), country,
region, city and network (from the IP address), and a visitor code. The IP address and the user
agent text are not stored. Cogore never calls `identify()` and sends no account id. The pages send
no event of their own.

The visitor code is a hash of a daily random key, the site id, the IP address and the user
agent. The key expires after 48 hours (a Redis expiry in Micaforge). After that nobody can make
the code again or link it to an address, and a visitor has a new code each day. The statistics
then stay with no time limit.

The script reads the `localStorage` key `mf-opt-out` and writes it only when a page calls
`micaforge.optOut()`. Cogore has no such call.

## In the API

`crates/api/src/http/visits.rs` sends one signed request to Micaforge after these changes are
stored:

| Event | When |
|---|---|
| `sign_up` | a sign-in made a new account |
| `level_passed` | the first verified pass of a level by an account |
| `lesson_saved` | an account stored a lesson that it did not have |

An event has its name, the time, the host `cogore.com` and the path `/`. It has no account id, email
address, level or lesson. The API also sends the IP address, the user agent and four request headers
(`accept`, `accept-language`, `sec-fetch-mode`, `sec-ch-ua`). Micaforge uses them to tell a person from
a program and to make the visitor code of the day, and stores none of them.

The API sends nothing when the browser sends Global Privacy Control or Do Not Track, and nothing
without the setting `MICAFORGE_INGEST_KEY`. It does not try again after a failure.

## In the site Worker

Crawlers and AI agents do not run scripts. `infra/cloudflare/worker.mjs` reports their requests
when the user agent names a program. It never reports a person's request. It sends the time, user
agent, method, path (ids removed), status, duration and IP address of the crawler. The Worker
sees every address: the pages, the blog, the Markdown copies, `robots.txt`, `llms.txt` and the
addresses with no page (status 404). It does not see the files that a page loads (scripts, fonts,
images, packs), and it does not report `/embed/labs/*`.

A request to the MCP server `/mcp` is reported in the same way: the address and the status, never the
body. The search words, the page and the drill answers that an assistant sends are in the body. The
Worker reads them to answer and does not store or log them.

The report is signed with the Worker secret `MICAFORGE_INGEST_KEY`. The API has the same key in the
Environment tab of Dokploy. Set the Worker secret without showing it:

```sh
<ingest_key.fetch of get_tracking_setup> | npx wrangler@4.42.0 secret put MICAFORGE_INGEST_KEY --name cogore-site
```

## Rules

- Change this page and `subprocessors.md` in the same commit as a change of the settings above.
- The Content-Security-Policy names `https://api.micaforge.com` in `apps/web/public/_headers` and
  in the API pages (`daily_html.rs`, `profile_html.rs`, `shares/html.rs`), but not for embeds.
