# Hosting on Google Cloud: Design

- **Date:** 2026-12-15
- **Status:** Draft, waiting for the owner's approval
- **Pattern copied from:** the owner's `smoke-tracker` and `whichride` projects (`infra/`, `.github/workflows/`, `Dockerfile`)

## Intent

Put the first release online for one user (the owner), at the lowest possible cost, and in a way that can later serve a few invited people without a redesign. Cost matters more than speed: the target is about €0 a month.

## Goals

- The app runs on **Google Cloud Run**, europe-west3 (Frankfurt), scaled to zero, at most one instance.
- The database is **Neon Postgres 18** (Frankfurt), already created by the owner. The test suite passes on 18.
- Nightly backup of the database to a bucket, kept 30 days.
- All Google resources are Terraform in `infra/`, reviewed in PRs; deploys are keyless from GitHub.
- No secret in the repository, in Terraform state, in an image or in GitHub.

## Non-goals

- A domain name (the free `run.app` URL is used; a domain is one setting later).
- Terraform for Neon, or Terraform applied by CI.
- Voice: it stays paused, so no speech provider is set up.
- Several instances, a load balancer, or a staging environment.

## Constraints

- The AI limit holds an in-process per-user lock, so **max instances = 1** (a deploy briefly runs two; accepted for one user).
- The server only sets secure cookies, so everything is served over HTTPS (Cloud Run does that).
- Free tiers only. Outgoing traffic from Frankfurt and the small buckets are the only things that can cost anything (a few cents). A €1 budget alert warns; it does not cap.

## Approaches considered

| | What | Why not / why |
|---|---|---|
| **Cloud Run + Neon, the owner's pattern (chosen)** | Scale to zero, Terraform module reused | About €0; the module and workflows already exist and work |
| One Compute Engine VM with Docker | Free e2-micro only in US regions, or about €7–15 in the EU | A server to maintain, 150 ms from Italy on the free one |
| Cloud Run + Cloud SQL | Managed database | About €20–40 a month, too much |
| Dockerfile and a list of `gcloud` commands only | Lighter | Nothing reviewed or repeatable; the owner chose the full pattern |

## Layout

```
Dockerfile
.dockerignore
infra/
  README.md          manual vs Terraform, first-time setup, routine
  bootstrap/         state bucket, €1 budget alert
  modules/cloud-run-app/   service, registry, secrets, accounts, backup job, GitHub login
  prod/              AInki's production, its own Google project
  scripts/           redact-plan.sh and its test
.github/workflows/   infra.yml (plan on PRs), deploy.yml (build, scan, deploy on main)
```

The module is copied from `smoke-tracker` (the newer `whichride` copy is the reference if they differ), minus anything specific to those apps (the photos bucket).

## What AInki changes in the pattern

- **Image.** A static musl binary on distroless, as before, **plus the built web app** (`app/build`, `APP_DIR`) and `config/prices.toml`. A build stage runs `npm ci && npm run build`. Nothing is read from a volume. **The prompt lives only in the database** (owner's rule: changing a prompt never needs a deploy). The compiled-in fallback (`include_str!` in `src/core/prompts.rs`) is removed; a new migration `0006` inserts the current standard text into `prompts`, so a fresh database works at once, and from then on the admin screen's upload is the only way to change it (latest upload wins, as now). `prompts/standard.txt` stays in git as the owner's working copy, and is not shipped or read by the app. Prices are different: `config/prices.toml` is read at startup and a change needs a new image.
- **Port and cookies.** `BIND=0.0.0.0:8080`, `COOKIE_SECURE=true` (default).
- **Secrets in Secret Manager:** `DATABASE_URL` (Neon) and `OPENAI_API_KEY`. `AI_TEXT_MODEL=gpt-6.1-terra` is a plain setting. `AI_SPEECH_MODEL` is left unset (voice paused), so spoken requests stay off.
- **Migrations** run at startup (`db::connect`), against Neon's direct (not pooled) connection string.
- **Backup job** uses a `postgres:18` image: `pg_dump` must be at least the server's version. `ops/backup.sh` stays for restoring and for local use; `ops/restore.md` is updated for the bucket.
- **Code change before the Dockerfile:** the prompt change above (migration `0006`, no fallback in `prompts::current`, tests that relied on the fallback now upload or rely on the seeded row). My call: the seed is a migration, not a startup step, so there is one place the text comes from at creation and nothing to read at runtime.
- **No client-address header setting** is needed: the app does no per-address limiting.
- **First admin:** `create-admin` is run once from Cloud Shell with the deployed image and the connection string read from Secret Manager just for that run (as in `smoke-tracker`). The command echoes the password, so it is changed on the account screen afterwards.
- **Postgres 18 locally:** `compose.yaml` and the README already moved from 17 to 18 on this branch. A local volume made by 17 must be recreated.

## Manual and Terraform

| Piece | How |
|---|---|
| Google project (own, e.g. `anki-prod`), billing link | Manual, once |
| Neon project | Manual, done |
| Secret values (`DATABASE_URL`, `OPENAI_API_KEY`) | Manual, once, never in Terraform state |
| GitHub secrets and variable | Manual, once, copied from Terraform outputs |
| Budget alert, state bucket | Terraform `bootstrap/`, applied by hand |
| APIs, registry, secrets (empty), accounts, GitHub login, Cloud Run service, backup job and schedule | Terraform `prod/` |
| Which image runs | `deploy.yml` on pushes to `main` that change the app |

Terraform runs in Cloud Shell, as in the other projects. I write the files; the owner runs `terraform apply`.

## Order of work

1. Dockerfile, built and run locally against the local database (tested here).
2. `infra/` files, validated with `terraform validate` and the module's mocked `terraform test` (if Terraform is not installed here, the owner runs those in Cloud Shell).
3. Workflows.
4. Owner's manual steps and first apply, with me guiding each command.
5. First deploy, create the admin, first real AI card (needs the OpenAI key, which only the owner handles).
6. README "Still open" and `docs/ai-trials.md` updated.

## Left to the builder

Exact Terraform and provider versions (pinned from current releases), image tags and digests, memory and CPU of the service (smallest that starts reliably), the budget amount (€1 as in the other projects), the backup time (03:00 Europe/Berlin).

## Risks

- The first real call to OpenAI has never been made from this app, and `gpt-6.1-terra`'s price was taken from aggregator sites. Both are checked in step 5.
- Neon's free tier suspends an idle database; the first request after a pause is slower. Accepted.
- The AI cost is recorded at its maximum before each call. If Cloud Run throttles the CPU after a dropped connection, the exact cost may stay at that maximum: it can over-count, never under-count.
