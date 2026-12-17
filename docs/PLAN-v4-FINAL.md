# RunForge plan v4 FINAL (frozen for review)

## What
Lightweight Rust automation runner, one binary + one SQLite file, embedded
Semaphore-like UI (left sidebar, project switcher, templates/tasks tables).
Functional equivalent of AWX + Semaphore UI (Community+Pro+Enterprise) +
Rundeck / PagerDuty Runbook Automation paid features, in lightweight form.
Delivered as a package zip (source + Dockerfile + k8s + guide). No GitHub push
unless owner says. NO Git integration in v0.1 (owner: build Git later):
projects are local folders, uploaded zip, or files edited in the UI.

Honesty rule: every feature labelled Implemented+tested / Implemented
untested-against-real-vendor / Config-only. No stub dressed as working.
Support SLA / certified content / vendor support are services, not code —
excluded explicitly, everything else paid must have a code equivalent.

## Paid-feature equivalents (must all be in)
Semaphore Pro/Enterprise: workflows (DAG, approval, branch on success/fail),
project+global runners with tags, Docker executor, Kubernetes executor,
Terraform/OpenTofu HTTP state backend with locking, external secret storages
(HashiCorp Vault, OpenBao, AWS Secrets Manager, Azure Key Vault, Devolutions
generic REST, env/file sources), hosts registry, audit log filters + SIEM
export (JSON/CEF/syslog), structured logging, task summaries + log export,
custom roles + extended RBAC, IdP group -> project role mapping, HA
(multi-instance, scheduler lease + auto-takeover on shared DB), TOTP 2FA,
LDAP/AD login, OIDC SSO, air-gapped (single binary, no phone-home).
Rundeck commercial: HA cluster + auto takeover, SSO (LDAP/SAML/OIDC),
ACL builder+evaluator in GUI, next-gen runner (polling agent, tags),
failed-job resume from failed step, retry failed nodes only, node health
checks, job queuing + concurrency limits, load-balanced job routing by
instance/runner tags, blackout calendaring, missed-fire records, advanced
webhooks with rule processing + debug log, certified-plugin equivalents as
built-in integrations (PagerDuty, ServiceNow, Datadog, VMware, GitHub, AWS
SNS, SQL runner), system report, dashboards/visualization.
AAP paid: private automation hub (collections/EE registry upload+version+
download), automation analytics dashboard, event-driven automation (event
rules -> template/workflow), execution environments (Docker image per
template), automation mesh (runner hop: runner reachable only via another
runner — relay polling), job slicing, instance groups (=runner groups).

## Core (free-tier parity, also in)
Orgs/teams/projects, users, API tokens, key store (encrypted at rest,
runtime injection, never shown back), inventories (static/file/dynamic
script/URL sync) + node filters, variable groups, templates for Ansible,
Terraform/OpenTofu, Shell, Python, PowerShell + Rundeck-style multi-step
jobs (command/script/HTTP/approval/job-reference steps), survey/options
(text/choice/masked/date, regex, required, remote choices URL), schedules
(cron), runs with live log, cancel, relaunch, artifacts, notifications
(webhook/Slack/Teams/Discord/Telegram/email), REST API + OpenAPI, CLI,
import/export project as JSON/YAML (config as code), backup/restore.

## API-first, two modes (owner, 2026-12-17)
Every feature is an open REST API first; the UI is only a client of that API.
No UI-only/hidden actions, no paywalled API. OpenAPI spec served at
/api/openapi.json + docs page. Two modes, same binary:
1. With UI (default): `runforge serve` — UI + API.
2. Without UI: `runforge serve --no-ui` (env RUNFORGE_UI=off) — API only,
   UI routes return 404, everything still works via API/CLI/runner.
Auth still applies (session or API token) — "open" means fully available
and documented, not unauthenticated. CLI is a thin client over the same API
(or direct DB for admin bootstrap only).

## Architecture
Rust, axum + tokio + rusqlite (bundled), argon2 passwords, AES-GCM key store
(master key from env/file, generated on first run), embedded HTML/CSS/JS UI
(no build step, no CDN — air-gap safe). Same binary modes: `serve`,
`runner` (polling agent), `cli`. Job queue in SQLite with claim leases;
scheduler leader lease for HA takeover; runner claim by tags/project.
Execution: local process, Docker container, kubectl Job, SSH to nodes.
Ansible/Terraform/etc are external binaries if present on runner — RunForge
orchestrates, does not embed them; missing binary = clear run failure.

## Security P0s (my own, Muse)
- Secrets never in logs/API responses/audit; masked in UI; injection via
  env/temp files 0600, deleted after run.
- RBAC enforced server-side on every route; custom roles = permission sets.
- Webhook inbound: per-hook secret + HMAC check; approval links signed+expiry.
- Command execution only from templates a role may run; survey values are
  data, shell-escaped / passed as env, never string-interpolated into shell.
- Audit append-only table, every mutation + run + login.

## Verification
cargo test; E2E script: boot, login, create project/template (shell +
ansible-if-present), run, live log, workflow with approval, schedule fire,
runner mode executes queued job, TF state backend lock/unlock, audit export,
RBAC deny check. Docker build if Docker available here, else labelled
not-verified. Package zip with README guide (simple steps), architecture
diagram, feature matrix with honest labels.

## Not authorized by this round
Git integration, GitHub push, production deployment, real cloud secret
accounts. Vendor integrations tested against mocks/local only, labelled so.

## v2 changes — Qwen P0s adopted (both A/B replies: AGREE WITH CHANGES)
1. HA honesty: same-host multi-process (shared SQLite WAL file, scheduler
   lease, auto-takeover, orphan-run reconciliation: runner runs continue,
   server-local runs marked unknown/failed, no double execution) =
   Implemented+tested. Cross-host controller HA = Config-only (warm standby
   via backup/restore; runners are the cross-host scale-out). K8s controller
   replicas=1. No NFS-shared SQLite claim.
2. Runner protocol specified: enrollment token -> per-runner credential
   (hashed at rest), claim scoped to project/tags (rogue runner cannot claim
   other projects or get their secrets), sequenced idempotent log/artifact
   upload, heartbeat+lease renewal, cancel via poll (latency = poll
   interval, stated), protocol version field, runner endpoints in OpenAPI.
   Mesh hop: child runner polls a parent runner's local relay endpoint which
   forwards claim/log/cancel to server with child's own credential =
   Implemented lightweight relay, NOT receptor parity (labelled).
3. Executors run on runners; server-local execution = dev mode with loud UI
   warning; Docker socket never mounted by default (socket=root warning).
   Cancel: process-group TERM->KILL, container stop, k8s Job delete, SSH
   best-effort labelled. Capability detection per executor/binary; missing
   dependency = clear failure + capability endpoint shows it.
4. Auth hardening: CSRF tokens on cookie mutations, cookie HttpOnly/
   SameSite/expiry/rotation, API tokens hashed+scopes+expiry, login+TOTP
   rate-limit/lockout, TOTP recovery codes, OIDC state/nonce/PKCE, LDAP
   StartTLS option, approval links single-use nonce AND clicker must
   authenticate with approve permission (link never bypasses RBAC),
   DB-bootstrap CLI writes audit. SAML: NOT hand-rolled; trusted reverse-
   proxy header auth (oauth2-proxy/Authelia) with strict proxy allowlist =
   Config-only labelled. OAuth2 applications + client-credentials tokens in.
5. Upload/URL surface: zip-slip + zip-bomb limits, path-traversal checks on
   downloads, SSRF guard (metadata/link-local always denied; private ranges
   only with explicit admin allow-private setting, needed for LAN), webhook
   HMAC + timestamp replay window, payload size limits, EDA dedup/throttle/
   loop-prevention.
6. Encryption honesty: only keystore + TF state + secret fields are
   ciphertext (AES-GCM); rest of DB plaintext, disk encryption recommended.
   TF state encrypted, RBAC'd, per-workspace paths, lock TTL + force-unlock
   (admin, audited). Export references secrets by name only. Master-key
   rotation (re-encrypt) + escrow warning. Masking best-effort stated.
   Audit: hash-chained (seq+prev-hash) tamper-evident, not WORM; SIEM
   export buffered with cursor, best-effort labelled if target down.
7. Workflow/queue semantics: step error handlers, key-value output capture
   passed to later steps, per-step timeout/retry/keepgoing, convergence
   all/any, approval timeout policy, waiting parent holds no concurrency
   slot, persisted step checkpoints for resume-from-failed, failed-host
   capture from Ansible recap for retry-failed-nodes (limit file), job
   slicing aggregation, cycle detection, orchestrator canary batching
   (maxPercentage/rank batches across nodes).
8. Hub honesty: local collection tarballs with namespaces, staging->
   approval, sha256+ed25519-style signing record, namespace RBAC, EE image
   references + registry credentials + pull policy. OCI Distribution v2 /
   Galaxy v3 API = Config-only labelled, not claimed.
9. Missing paid added: Rocket.Chat/Gotify/DingTalk, TF workspaces,
   ansible-vault secret type + Galaxy requirements step, log offload to
   S3-compatible storage, notification triggers (avg-duration, retryable),
   GCP Secret Manager, CyberArk Conjur/Delinea via generic REST secret
   source, custom credential types + injectors, smart/constructed
   inventories, ad-hoc commands, provisioning callbacks, Prometheus
   /metrics + healthz/readyz, cleanup/retention jobs (logs/artifacts/audit/
   sessions), WinRM via Ansible labelled, node sources (ServiceNow/EC2)
   via dynamic inventory config labelled, ACL YAML import/export (native
   format, not Rundeck-parity claim), PagerDuty incident field mapping +
   ack/resolve actions, Ansible knobs (forks/limit/tags/check/diff/
   verbosity/start-at-task), variable precedence documented, cron timezone
   per schedule, queue priority, runner drain mode, passive execution
   toggle per project.
10. Verification expanded: same-host two-process takeover + orphan
    recovery, TF lock contention/stale/force-unlock/workspaces, secret-
    masking grep across logs/API/audit/artifacts, RBAC role x route matrix
    (automated deny tests), rogue-runner/CSRF/SSRF/zip-slip negative tests,
    resume + retry-failed-nodes on synthetic recap, blackout/missed-fire
    with injected clock, backup/restore round-trip (SQLite online backup
    API) incl. artifacts+key warning, OpenAPI-route drift check, load smoke
    100 queued runs, --no-ui check, missing-binary failure check. Docker/
    K8s/Vault/OIDC/LDAP vendor tests labelled not-verified if dependency
    absent here. Envelope stated: DB + data dir (artifacts on disk),
    single-writer SQLite, retention jobs mandatory.

## v3 changes — ChatGPT P0s adopted (AGREE WITH CHANGES on v2)
P0-1 SQLite/queue contract: WAL + busy_timeout=5000, single-writer
discipline (all mutations in short transactions), atomic claim UPDATE ...
WHERE status='queued' with lease_expiry + monotonically increasing fencing
generation per run; stale worker writes rejected when generation mismatches;
unique run id + idempotency key (unique index) prevents duplicate launch;
expired-claim recovery requeues only if executor heartbeat also expired,
else marks UNKNOWN (side effect may have happened, never blind replay);
orphan reconciliation on startup; shared WAL over NFS/network FS explicitly
prohibited in docs+startup warning. Three capabilities named distinctly:
same-host process recovery (Implemented), cross-host operator recovery from
verified backup (Implemented), genuine cross-host HA (Config-only/deferred).
P0-2 Per-step recovery contract: Ansible re-run with failed-host limit;
Terraform state refresh/reconcile before retry, never blind apply; shell/
Python retry only if step marked idempotent or operator approves;
HTTP retry only with idempotency key or explicit unsafe flag, ambiguous
response -> UNKNOWN; job-reference parent/child identity deduped by
idempotency key; approval decision persisted, single-use consumption.
Relaunch != retry-failed-nodes != resume-from-failed != crash recovery,
each defined in docs/UI. Ambiguous side effect -> UNKNOWN state always.
P0-3 Master key: generated on first run to data-dir key file 0600 or env
RUNFORGE_MASTER_KEY (env wins, never in DB/backup); backup export excludes
key, restore on another machine requires supplying key, wrong key detected
by canary ciphertext check before restore proceeds; lost key = keystore
unrecoverable, stated in UI/docs, escrow = operator copies key file to
vault (guidance + export-key admin action, audited); rotation re-encrypts
in one transaction with old-key canary retained until commit, interrupted
rotation rolls back; backup checksum + integrity verify before restore.
Missing paid now added: hosts registry (observed hosts, last outcome
ok/changed/failed/unreachable, history, not-seen-recently), structured JSON
+ syslog logging, task summaries per host, secret sync from external
stores (scheduled pull into keystore, audited), node health checks
(periodic+on-demand, cached status, filter unhealthy from execution),
advanced webhook routing (JSONPath conditions, all/any, batch-key, debug
view showing evaluated conditions + result), DR replication (push job
definitions + execution history to peer RunForge instance via API,
labelled lightweight), system report + diagnostic export (redacted),
node sources ECS-Fargate/Datadog/Sensu/VMware via dynamic inventory config
labelled, workflow delay/pause node, workflow versioning (runs pin
definition version), analytics reports (host metrics, usage counts,
success/duration per template/org), cryptographic collection signing
(ed25519 keypair, sign on approve, verify on download/install).
EDA boundary: v0.1 = webhook-triggered automation only; persistent
rulebook activations/decision environments = Deferred, labelled.
Executor isolation: no socket to jobs, no privileged by default, cap/drop
+ mount restrictions, k8s namespace/SA isolation, image pull policy +
digest pin option. SSRF: resolved-IP validation, redirect revalidation,
DNS-rebinding defence, IPv4-mapped IPv6 handling.

## v4 changes — Qwen v3 P0s adopted
P0-4 Execution-side fencing: executor re-validates lease+fencing generation
immediately before launching each step; on lease loss it kills in-flight
child process group; requeued claim resumes via crash-recovery/per-step
rules, never as fresh run. Suspended-but-alive executor cannot double-push.
P0-5 Redaction pipeline mandatory before every sink (logs, syslog, webhook
debug, summaries, analytics, JSON logs, SIEM, artifacts index): keystore +
external-synced secret values masked; webhook debug masks auth headers/
secret fields, raw payloads never persisted (redacted copy only).
P0-6 EDA/webhook trigger auth: per-source HMAC or secret token, timestamp
replay window, authorization scoped to named templates/workflows only,
rate limit, audit of trigger source. No unauthenticated triggering.
