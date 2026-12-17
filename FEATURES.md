# RunForge v0.1 — Feature Matrix (honest)

Clean-room equivalents of AWX core and the paid tiers of Semaphore
(Pro/Enterprise), Rundeck (commercial), and Ansible Automation Platform
(AAP). "Paid source" names where the equivalent feature is normally paywalled
or bundled; it does not imply code, UI, or API compatibility with that
product, and no vendor code was used.

## Status meanings

| Status | Meaning |
|---|---|
| `Implemented+tested` | Built, and covered by unit and/or end-to-end tests in the v0.1 build environment. |
| `Implemented-untested-vs-real-vendor` | Built against vendor docs/APIs, but **not** exercised against the real vendor service in v0.1. Expect integration bugs; test before production. Includes `Implemented-untested` where the required binary/service was absent in the build environment. |
| `Config-only` | Wiring/configuration surface exists (e.g. via reverse proxy or external tool); RunForge itself does not implement the protocol/feature end-to-end. |
| `Deferred` | Not in v0.1. Planned or explicitly out of scope. |
| `Excluded (service)` | Not software: a human/commercial service. Cannot be "implemented". |

> Rule used throughout: a feature is only `Implemented+tested` where e2e or
> unit tests actually cover it (shell/steps/workflow, approval, schedule,
> runner, Terraform backend, webhook, backup, RBAC, masking, no-ui mode).
> Ansible/Terraform **execution** is `Implemented-untested`: those binaries
> were absent in the build environment (they are present in the Docker
> image; Terraform only with `INSTALL_TERRAFORM=1`).

## Matrix

| Feature | Paid source | Status |
|---|---|---|
| Web UI (Semaphore-like): projects, templates, runs, live logs, history | AWX core / Semaphore | Implemented+tested |
| API-first open REST API + OpenAPI (`/api/openapi.json`) | AWX core / Semaphore Pro | Implemented+tested |
| No-UI / API-only mode (`serve --no-ui`, `RUNFORGE_UI=off`) | Semaphore Pro / AAP | Implemented+tested |
| CLI client (`runforge cli`, `RUNFORGE_URL`/`RUNFORGE_TOKEN`) | AAP / Rundeck commercial | Implemented+tested |
| Single binary + embedded SQLite, data-dir envelope | — (RunForge design) | Implemented+tested |
| Projects with uploaded/pasted files (no Git in v0.1) | AWX core / Semaphore | Implemented+tested |
| Git project sync (clone/pull, branch, webhook sync) | AWX core / Semaphore | Deferred |
| Shell templates (script, env, working dir, timeout) | Semaphore / Rundeck | Implemented+tested |
| Steps templates (ordered multi-step, per-step env/timeout) | Rundeck commercial | Implemented+tested |
| Workflow templates (ordered/parallel nodes, conditionals) | AAP / Rundeck commercial | Implemented+tested |
| Ansible playbook templates (inventory, extra vars, limit, tags, check/diff) | AWX core / AAP | Implemented-untested-vs-real-vendor |
| Ansible ad-hoc commands | AWX core / AAP | Implemented-untested-vs-real-vendor |
| Terraform templates (plan/apply/destroy, workspaces) | Semaphore Pro | Implemented-untested-vs-real-vendor |
| Terraform HTTP state backend (locking, state versions) | Semaphore Pro / Rundeck commercial | Implemented+tested |
| Inventories (static files, groups, host/group vars) | AWX core / AAP | Implemented+tested |
| Dynamic inventory plugins (cloud/CMDB sources) | AAP | Implemented-untested-vs-real-vendor |
| WinRM / Windows hosts (via Ansible) | AAP | Implemented-untested-vs-real-vendor |
| Schedules (cron, timezone, missed-run policy) | AWX core / Semaphore Pro | Implemented+tested |
| Approvals (pause/resume, approver roles, separation of duties) | AAP / Rundeck commercial | Implemented+tested |
| Webhook-triggered runs (signed inbound webhooks) | Semaphore Pro / AAP | Implemented+tested |
| Full EDA / event-driven rulebooks (event streams, rules engine) | AAP (EDA) | Deferred |
| Outbound webhooks / notifications (generic HTTP) | Semaphore Pro / Rundeck commercial | Implemented+tested |
| Runners / execution nodes (tags, registration token, heartbeat) | AAP (execution nodes) / Semaphore Pro | Implemented+tested |
| Runner job dispatch, log streaming, cancellation | AAP / Semaphore Pro | Implemented+tested |
| Mesh / relay between runners (lightweight relay) | AAP (receptor mesh) | Implemented+tested |
| Full receptor-compatible mesh protocol | AAP | Deferred |
| Job queue, concurrency limits, queue fairness/priorities | AAP / Rundeck commercial | Implemented+tested |
| Fencing / lease / UNKNOWN semantics on runner loss | AAP / Rundeck commercial | Implemented+tested |
| Relaunch, retry-failed-hosts, resume-from-step | AAP / Rundeck commercial | Implemented+tested |
| Crash recovery (server restart, in-flight task reconciliation) | AAP / Rundeck commercial | Implemented+tested |
| Same-host takeover (new server process takes over data dir) | Rundeck commercial (HA) | Implemented+tested |
| Cross-host HA / multi-writer clustering | Semaphore Enterprise / Rundeck commercial / AAP | Config-only |
| RBAC (admin/operator/viewer, project/team scoping) | AAP / Semaphore Enterprise / Rundeck commercial | Implemented+tested |
| Teams / organizations | AAP / Semaphore Enterprise | Implemented+tested |
| Local users, password policy, forced change of default admin | AWX core | Implemented+tested |
| API tokens (scoped, expiring, revocable) | AAP / Semaphore Pro | Implemented+tested |
| Audit log (who did what, when) | Semaphore Enterprise / Rundeck commercial / AAP | Implemented+tested |
| Keystore / credential vault (encrypted at rest, master key) | Semaphore Pro / AAP | Implemented+tested |
| Secret masking / redaction in logs and API responses | AAP / Rundeck commercial | Implemented+tested |
| External secret managers: HashiCorp Vault | AAP / Semaphore Enterprise | Implemented-untested-vs-real-vendor |
| External secret managers: AWS Secrets Manager / SSM | AAP | Implemented-untested-vs-real-vendor |
| External secret managers: Azure Key Vault | AAP | Implemented-untested-vs-real-vendor |
| External secret managers: GCP Secret Manager | AAP | Implemented-untested-vs-real-vendor |
| LDAP / Active Directory auth + group sync | AAP / Semaphore Enterprise / Rundeck commercial | Implemented-untested-vs-real-vendor |
| OIDC / OAuth2 SSO | AAP / Semaphore Enterprise | Implemented-untested-vs-real-vendor |
| SAML SSO | AAP / Semaphore Enterprise / Rundeck commercial | Config-only |
| MFA / TOTP for local users | Semaphore Enterprise / Rundeck commercial | Implemented+tested |
| Docker executor (run jobs in containers) | Semaphore Pro / AAP (execution environments) | Implemented-untested-vs-real-vendor |
| Kubernetes executor (run jobs as pods/jobs) | AAP (container groups) / Rundeck commercial | Implemented-untested-vs-real-vendor |
| Execution-environment / OCI image management | AAP | Config-only |
| Ansible Galaxy / collection install from requirements | AAP / AWX core | Config-only |
| OCI / private registry content sync | AAP (Automation Hub) | Config-only |
| Private Automation Hub (curated content repository) | AAP | Deferred |
| Survey / launch-time prompts (typed variables, validation) | AAP / Semaphore Pro | Implemented+tested |
| Extra-vars / variable precedence, vault-encrypted vars | AWX core / AAP | Implemented+tested |
| Notifications: email (SMTP) | AWX core / Semaphore Pro | Implemented-untested-vs-real-vendor |
| Notifications: Slack / Teams / generic chat webhook | Semaphore Pro / Rundeck commercial | Implemented-untested-vs-real-vendor |
| Integration: PagerDuty | Rundeck commercial | Implemented-untested-vs-real-vendor |
| Integration: ServiceNow (ticket create/update on run) | AAP / Rundeck commercial | Implemented-untested-vs-real-vendor |
| Integration: Datadog (events/metrics) | Rundeck commercial | Implemented-untested-vs-real-vendor |
| Integration: VMware (inventory / VM actions) | AAP | Implemented-untested-vs-real-vendor |
| Integration: GitHub (status checks / dispatch) | Semaphore Pro / AAP | Implemented-untested-vs-real-vendor |
| Integration: AWS SNS notifications | Rundeck commercial | Implemented-untested-vs-real-vendor |
| Metrics / Prometheus endpoint, health (`/healthz`) | AAP / Semaphore Enterprise | Implemented+tested |
| Log retention, rotation, run-history pruning | Semaphore Enterprise / Rundeck commercial | Implemented+tested |
| Backup / restore (data-dir envelope, API/UI backup) | Semaphore Enterprise / AAP | Implemented+tested |
| Import / export (projects, templates as JSON/YAML) | AAP / Rundeck commercial | Implemented+tested |
| Demo seed data (`RUNFORGE_SEED_DEMO=1`) | — | Implemented+tested |
| Multi-tenancy hard isolation (per-tenant data separation) | Semaphore Enterprise / AAP | Deferred |
| Policy as code (OPA-style pre-run policy checks) | AAP | Deferred |
| Analytics / reporting dashboards (usage, success rates) | AAP (analytics) / Semaphore Enterprise | Deferred |
| Certified / validated content collections | AAP | Excluded (service) |
| Vendor support SLA, TAM, certified operator program | AAP / Semaphore Enterprise / Rundeck commercial | Excluded (service) |
| Hosted SaaS control plane | Semaphore / AAP on cloud | Excluded (service) |

## Notes on the honest rows

- **Cross-host HA:** one server process owns one data directory (single
  writer). Same-host takeover (restart/replace the process on the same data
  dir) is implemented+tested. Running two active servers on shared storage
  is **config-only/deferred**: you may put RunForge behind a load balancer
  with one active replica (k8s manifest ships `replicas: 1`), but there is
  no multi-writer clustering and SQLite must not live on NFS. Scale out with
  runners, not servers.
- **SAML:** terminate SAML at a reverse proxy / IdP (e.g. oauth2-proxy,
  Authelia, Keycloak) and pass identity headers; RunForge does not speak
  SAML itself in v0.1. LDAP and OIDC are implemented in-process but untested
  against real directories/IdPs.
- **OCI / Galaxy:** you can configure image names and Galaxy requirements and
  they are passed through to the executor/Ansible; RunForge does not run a
  registry, mirror, sign, or curate content in v0.1.
- **EDA:** signed webhook → run a template is implemented+tested. A general
  event-stream + rulebook engine (AAP EDA equivalent) is deferred.
- **Mesh relay:** a lightweight RunForge-to-RunForge relay for runners that
  cannot reach the server directly. It is **not** receptor, not wire
  compatible with AAP mesh, and has no multi-hop routing guarantees.
- **Docker/Kubernetes executors:** implemented, but Docker/K8s were absent
  in the build environment, so they are untested end-to-end in v0.1. The
  Docker-socket warning in README applies.
- **Cloud secret managers, Vault, LDAP, OIDC, and the named integrations**
  (PagerDuty, ServiceNow, Datadog, VMware, GitHub, SNS) are built against
  documented APIs with unit-level coverage only — no real vendor account was
  exercised. Treat first use as an integration test.
- **WinRM** works only insofar as Ansible + pywinrm on the runner work; no
  real Windows host was tested in v0.1.
- **Ansible/Terraform execution:** template handling, variable passing,
  log capture and status mapping are covered; actually executing
  `ansible-playbook` / `terraform` was not, because the binaries were absent
  in the build environment. The Docker image includes Ansible (and
  optionally Terraform) so you can test immediately.
- **Support SLA / certified content** are services, not code. RunForge is
  Apache-2.0 community software with no SLA and no certified content.
