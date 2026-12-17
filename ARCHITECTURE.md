# RunForge v0.1 — Architecture

Single Rust binary, three roles: **server** (`serve`, axum HTTP + embedded UI
+ SQLite), **runner** (`runner`, executes jobs), **client** (`cli`,
`admin create-user`). API-first: the UI is a client of the same REST API
(`/api/...`, OpenAPI at `/api/openapi.json`). No Git integration in v0.1;
project files live in the data directory.

## Diagram

```mermaid
flowchart LR
  subgraph clients [Clients]
    UI[Web UI<br/>embedded, optional]
    CLI[runforge cli / curl]
    WH[Inbound webhooks]
    TF[Terraform CLI<br/>HTTP backend]
  end
  subgraph server [runforge serve — one process, single writer]
    API[axum REST API<br/>authN/Z, RBAC, audit]
    Q[Job queue<br/>lease + fencing]
    SCH[Scheduler<br/>cron]
    RED[Redaction pipeline<br/>log masking]
    KS[Keystore<br/>master-key encrypted]
    DB[(SQLite + project files<br/>data dir envelope)]
  end
  subgraph exec [Execution]
    LOCAL[Local executor<br/>shell/steps/ansible/terraform]
    R1[runforge runner<br/>tags, heartbeat]
    R2[runforge runner<br/>via relay]
    DOCK[Docker executor<br/>untested v0.1]
    K8S[Kubernetes executor<br/>untested v0.1]
  end
  EXT[External systems<br/>Vault/cloud SM, LDAP/OIDC,<br/>PagerDuty/ServiceNow/...<br/>implemented-untested]
  UI --> API
  CLI --> API
  WH --> API
  TF --> API
  API --> Q
  SCH --> Q
  Q --> DB
  API --> DB
  API --> KS
  Q --> LOCAL
  Q -->|dispatch + log stream| R1
  R1 -->|relay| R2
  Q --> DOCK
  Q --> K8S
  LOCAL --> RED
  R1 --> RED
  RED --> DB
  API -.-> EXT
```

```text
  Browser / CLI / webhook / terraform
                  |
                  v
        +-------------------+        +----------------------+
        |  runforge serve   |------->| data dir (envelope)  |
        |  axum API + UI    |        |  SQLite DB           |
        |  queue/scheduler  |        |  project files       |
        |  keystore/redact  |        |  run logs/artifacts  |
        +---+-----------+---+        +----------------------+
            |           |
     local  |           |  dispatch (HTTPS, token auth)
   executor v           v
        shell/      runner(s) --relay--> runner(s)
        ansible/    shell/ansible/terraform on that host
        terraform
```

## Envelope: DB + data dir, single writer

- All durable state is one **envelope**: the data directory
  (`./runforge-data` default, `/data` in Docker, PVC in k8s) containing the
  SQLite database, project files, and run artifacts/logs.
- **Exactly one server process writes to one envelope.** There is no
  multi-writer clustering in v0.1. Backup = copy the envelope (plus keep
  `RUNFORGE_MASTER_KEY` separately); restore = put it back and start.
- SQLite requires local-disk locking semantics: **no NFS/SMB** for the data
  dir. Kubernetes uses `ReadWriteOnce` PVC + `replicas: 1` for this reason.
- Same-host takeover is supported: stop/replace the process, start a new one
  on the same envelope; it reconciles in-flight work (see Recovery).
  Cross-host HA is config-only/deferred (one active replica behind a
  balancer; scale execution with runners).

## Queue, lease, fencing

- Every run is a **task** row: `queued → leased → running →
  successful|failed|canceled|unknown` (plus `waiting_approval`,
  `scheduled`). The queue is the database; there is no external broker.
- Dispatch **leases** a task to one executor (local or a runner matching the
  template's tags) with a lease expiry and a monotonically increasing
  **fencing token** (epoch) stored on the task.
- The executor must present the current fencing token on every heartbeat,
  log chunk, and completion report. Reports carrying a stale token are
  rejected — a partitioned/zombie runner cannot overwrite the result of the
  executor that legitimately took over.
- Lease expiry without heartbeat ⇒ task is reconciled (see UNKNOWN), never
  silently re-run: re-execution is an explicit operator action
  (relaunch/retry/resume), because jobs are not assumed idempotent.
- Concurrency limits (global, per-template, per-runner) and queue ordering
  are enforced at lease time, inside the same DB transaction that creates
  the lease, so two dispatchers cannot lease the same task.

## Runner protocol

- Runner registers with a server-issued token (`runforge runner --server URL
  --token T [--tags a,b] [--name N]`), then long-polls / streams for leased
  tasks matching its tags. Token is a bearer credential: scope by tags,
  rotate on suspicion, use HTTPS off-LAN.
- Server → runner: task spec (template type, files, env, variable values,
  credential material decrypted server-side and sent only to the leased
  runner over the authenticated channel, timeout, fencing token).
- Runner → server: heartbeat (extends lease), ordered log chunks (with
  sequence numbers; server deduplicates/reorders), step/host results, final
  status with exit code. Cancellation is server-initiated and fenced the
  same way.
- **Relay:** a runner with `--relay-listen PORT` forwards protocol traffic
  for runners that cannot reach the server. Lightweight, single-hop,
  RunForge-only — not receptor, not AAP-mesh compatible.
- Runners are trusted code-execution hosts: a compromised runner can see the
  secrets of tasks leased to it. Give runners least-privilege OS users and
  only the network reach their jobs need.

## Redaction pipeline

1. **Collect:** every secret value materialised for a task (keystore entries,
   credential fields, secret variables, external-secret-manager fetches) is
   registered in the task's redaction set before execution starts.
2. **Mask at ingest:** log chunks pass through the redactor before being
   persisted or streamed to UI/API. Exact values and common encodings
   (e.g. base64 of the value) are replaced with `********`.
3. **Mask at egress:** API responses never return secret values (write-only
   fields); audit entries record secret *names/ids*, never values.
4. **Limits (honest):** masking is best-effort. A script that transforms a
   secret (splits, reverses, hashes-and-prints, exfiltrates) defeats it.
   Redaction is a safety net, not a security boundary — template authors
   are privileged (see Security boundaries).

## UNKNOWN semantics

`unknown` means: **the job may or may not have run to completion, and
RunForge cannot prove either.** It is a terminal-for-automation state, not a
retry trigger.

Entered when: lease expires with no heartbeat and no completion report;
runner disconnects mid-task and does not return within the grace window;
server crashes while a task is `running` and the executor cannot be
reconciled on restart.

Rules:

- UNKNOWN is never auto-retried, auto-failed, or auto-succeeded. Downstream
  workflow nodes depending on it do not proceed automatically.
- The operator decides, with the partial logs in hand: mark failed, relaunch,
  retry-failed, or resume (below). The decision and actor are audit-logged.
- Fencing guarantees a late report from the original executor cannot flip an
  UNKNOWN (or already-decided) task behind the operator's back; it is
  recorded as a stale report instead.

## Recovery definitions

| Term | Meaning |
|---|---|
| **Relaunch** | Start a brand-new run of the same template with the same inputs. New task id, full re-execution. Use when re-running everything is safe. |
| **Retry-failed** | New run scoped to what failed (e.g. Ansible `--limit` to failed hosts, or failed steps only). Inputs copied from the original run. |
| **Resume** | Continue the *same* logical run from the first incomplete step/node (steps/workflow). Completed steps are not re-executed; requires step results to have been recorded before the interruption. |
| **Crash (server)** | On startup, server reconciles: `queued` stays queued; `leased/running` with a live executor heartbeat resumes tracking; without one → `unknown`. Scheduler applies each schedule's missed-run policy. |
| **Crash (runner)** | Heartbeats stop → lease expires → task `unknown` (above). Runner re-registering later does not resurrect the task. |
| **Takeover** | New server process on the same envelope (same host or restored backup). Fencing epochs are persisted, so pre-takeover executors remain fenced out. |

## Master key custody

- `RUNFORGE_MASTER_KEY` encrypts keystore secrets at rest (envelope
  encryption: per-secret data keys wrapped by the master key). The key is
  supplied via environment/secret store at process start and held only in
  memory; it is never written to the database or data dir.
- **Lose the key = lose the keystore.** No recovery path exists by design.
  Back the key up separately from the data-dir backup (password manager /
  cloud KMS), and test restore with it.
- Unset key ⇒ local/demo default so first run works; startup logs a loud
  warning. Production must set it before storing real secrets.
- Rotation re-wraps data keys under the new master key; take a backup first
  and verify with a real run afterwards. Runners never receive the master
  key — only the decrypted secrets for their leased task.

## Security boundaries

- **Template author = code execution.** Anyone who can create/run templates
  can run code as the executor's OS user on the server/runner. RBAC,
  approvals, separation of duties, and dedicated runners are the controls;
  there is no sandbox promise for local execution.
- **Docker socket = root.** Enabling the Docker executor via a mounted
  socket gives job authors host-root equivalence. Dedicated hosts only.
- **Auth:** local users (forced change of default `admin/admin`, MFA/TOTP),
  scoped API tokens, RBAC (admin/operator/viewer + project/team scoping),
  audit log. LDAP/OIDC implemented-untested vs real IdPs; SAML config-only
  via reverse proxy. Keep a local break-glass admin.
- **Transport:** terminate HTTPS at a reverse proxy/ingress; runner and API
  tokens are bearer credentials. Webhook endpoints require signed payloads.
- **Secrets:** encrypted at rest, write-only via API, masked in logs
  (best-effort), delivered only to the leased executor. External secret
  managers (Vault, AWS/Azure/GCP) and integrations (PagerDuty, ServiceNow,
  Datadog, VMware, GitHub, SNS) are implemented-untested vs real vendors —
  see FEATURES.md before trusting them with production credentials.
- **Data dir** is the crown jewels: DB + files + logs. Restrict filesystem
  permissions to the RunForge user, encrypt backups, never on NFS.
