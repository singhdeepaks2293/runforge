# AGENTS.md — RunForge

Project rules for anyone (human or agent) working in this repo. Short on
purpose; details live in README.md, FEATURES.md, ARCHITECTURE.md.

## What this is

- Single Rust binary `runforge`: `serve` (axum + SQLite + embedded UI),
  `runner`, `cli`, `admin create-user`. Default `0.0.0.0:8080`,
  data `./runforge-data`.
- Clean-room equivalents of AWX / Semaphore Pro+Enterprise / Rundeck
  commercial / AAP paid features. No vendor code, no vendor UI/API cloning
  beyond generic concepts. Apache-2.0.

## Hard rules

1. **No Git integration in v0.1.** Projects are uploaded/pasted files in the
   data dir. Do not add git clone/sync, a git dependency, or `git` to the
   Docker image until the Git milestone is explicitly opened.
2. **API-first.** Every UI capability exists in the REST API first
   (`/api/...`, OpenAPI at `/api/openapi.json`); `--no-ui` /
   `RUNFORGE_UI=off` must never lose functionality.
3. **Honesty labels.** FEATURES.md status is load-bearing:
   `Implemented+tested` only where unit/e2e tests actually cover it;
   otherwise `Implemented-untested-vs-real-vendor`, `Config-only`, or
   `Deferred`. Never upgrade a label without the test/vendor run that
   earns it. Ansible/Terraform execution, Docker/K8s executors, cloud
   secret managers, Vault/LDAP/OIDC, and named integrations stay
   untested-vs-real-vendor until exercised for real.
4. **Single writer.** One server process per data-dir envelope (SQLite +
   files). No multi-writer HA claims, no NFS data dir, k8s `replicas: 1`.
   Scale with runners.
5. **Secrets discipline.** Master key (`RUNFORGE_MASTER_KEY`) from env only,
   never persisted/logged; lose key = lose keystore — say so wherever it is
   documented. Secret values are write-only via API and masked in logs;
   never log, commit, or echo a credential value. Default `admin/admin`
   only with forced-change warning.
6. **UNKNOWN is terminal-for-automation.** Never auto-retry/re-run a task
   whose outcome is unproven; relaunch/retry-failed/resume are explicit
   operator actions. Fencing tokens are checked on every executor report.
7. **Tests before done.** A change is done when its tests pass and the
   affected FEATURES.md row still tells the truth. Run the test suite and
   a smoke run (`serve --no-ui`, login, create project/template, run, logs)
   before calling anything complete. Simulated/untested behaviour is
   labelled as such, never dressed as real.
8. **Embedded files in Docker COPY set.** Anything pulled in via
   `include_str!`/`include_bytes!` must be inside every Dockerfile COPY
   source; audit before pushing, not just `cargo test`.
9. **Hooks.** Run `python3 scripts/hooks/check.py --staged` before
   committing (wire it as your pre-commit hook:
   `git config core.hooksPath scripts/hooks` plus a `pre-commit` shim that
   calls it). It scans staged files for credentials and forbidden files;
   do not bypass it to land a secret — remove the secret.

## Conventions

- Keep the binary single and the data envelope self-contained; new
  dependencies need a reason that survives "could SQLite/the stdlib do it?"
- Docs are part of the feature: README (10-year-old step-by-step),
  FEATURES.md row, ARCHITECTURE.md if behaviour/semantics change.
- Prefer explicit failure over silent fallback, especially around auth,
  fencing, redaction, and recovery.
