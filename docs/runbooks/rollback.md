# Rollback

Use this page when a release is bad. Decide in 15 minutes. A rollback is safer than a
fix under pressure.

## 1. Site only (Cloudflare Workers)

Workers keeps the earlier versions. A rollback takes seconds and needs no build.

```sh
npx wrangler@<version> deployments list --config infra/cloudflare/wrangler.jsonc --env production
npx wrangler@<version> rollback <version-id> --config infra/cloudflare/wrangler.jsonc --env production
```

Or use the Cloudflare dashboard: Workers, `cogore-site`, Deployments, Rollback. Set
`WRANGLER_SEND_METRICS=false`. If accounts are on, roll back the API to the same release
(step 2): the API serves the share, embed, daily and profile pages from its own copy of
the site files.

## 2. Whole release (Dokploy)

The schema rules make an older release work on the newer schema (`docs/release.md`,
"expand, then contract"). So a rollback changes only the code: a rollback is a commit.

1. Find the bad commit: `curl https://api.cogore.com/healthz` shows the running revision.
2. Revert it on `main` (`git revert <sha>`, then push). `deploy.yml` builds and deploys the
   reverted code: `predeploy-backup` makes a dump; `migrate` finds nothing to apply and
   ignores the newer migrations it does not know; `api` and `worker` start; then the site and
   the email Worker of the same build go to Cloudflare.
3. Check: `/healthz` and `https://cogore.com/release.json` show the new revision.

A build takes time (`docs/deploy.md`, "Build"). For a broken site, roll back the site
first (step 1), then revert. The API serves its pages from its own site files, so step 1
does not change them.

With the image stack (`docker-compose.prod.yml`), set `COGORE_IMAGE_SHA256` (and
`COGORE_IMAGE_REPOSITORY` if it changed) to the previous digest and deploy.

## 3. A migration damaged data

Only when step 2 is not enough, for example when a migration deleted or changed rows.

1. Stop `api` and `worker`.
2. Find the dump of this deploy: `cogore-restore list`, the newest
   `*-predeploy.dump.zst.age` before the bad deploy.
3. For a small damage, restore the dump into a separate database and copy back only the
   damaged rows. For a large damage, restore the whole dump
   (`docs/runbooks/backup-restore.md`, "Restore a dump"). The image stack can also use
   point-in-time restore to the minute before the deploy.
4. Deploy the previous code (step 2).
5. Write the incident record (`docs/runbooks/incident.md`).

## Rules that keep rollback possible

- Never edit an applied migration. `tools/migration-check.mjs` refuses it.
- A release never drops or renames a column that the previous release reads.
- A new required column has a default, or the code writes it before a later release makes
  it required.
- Image stack only: keep the previous image in GHCR for at least 30 days.
