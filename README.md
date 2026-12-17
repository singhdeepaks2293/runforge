# RunForge

RunForge is one small program that lets you run jobs from a web page or an API.

Think of it like a remote control for your servers:

- You save a **project** (a folder of playbooks / scripts / files).
- You save a **template** (which playbook or script to run, and with what settings).
- You press **Run**. RunForge runs it, shows you the live logs, and keeps the history.
- Other machines can join as **runners** and run jobs for you.

It is a single Rust binary (`runforge`) with a built-in web UI (Semaphore-like),
an open REST API, and an embedded SQLite database. No separate database server,
no message broker, no Git integration in v0.1 (Git comes later — for now you
upload or paste your files into a project).

Clean-room equivalents of features found in AWX, Semaphore Pro/Enterprise,
Rundeck commercial, and Ansible Automation Platform (AAP) paid tiers.
See [FEATURES.md](FEATURES.md) for the honest status of every feature and
[ARCHITECTURE.md](ARCHITECTURE.md) for how it works inside.

> **Honesty first:** some features are fully tested, some are implemented but
> not yet tested against the real vendor service, and some are config-only or
> deferred. FEATURES.md says which is which. Do not trust a feature in
> production until its row says `Implemented+tested` or you have tested it
> yourself.

---

## 1. The easy way: Docker Compose (5 minutes)

You need: a computer with Docker installed. That's it.

**Step 1 — unzip** the RunForge folder (or clone it) and open a terminal in it:

```bash
cd runforge
```

**Step 2 — start it:**

```bash
docker compose up -d
```

**Step 3 — open your browser:**

```
http://localhost:8080
```

**Step 4 — log in:**

- Username: `admin`
- Password: `admin`

> ⚠️ `admin` / `admin` is only a first-login default. RunForge will warn you
> to change it. **Change it immediately** (top-right menu → change password),
> or set your own before first start (see "Set your own admin" below).
> Never leave `admin/admin` on a machine anyone else can reach.

**Step 5 — create your first job:**

1. Click **Projects → New project**. Name it `demo`. Save.
2. Open the project and add a file, or just use a shell template (next step
   needs no files).
3. Click **Templates → New template**:
   - Name: `hello`
   - Type: `shell`
   - Project: `demo`
   - Command / script: `echo "hello from RunForge"; hostname; date`
   - Save.
4. Click **Run** on the template. Watch the live log. It should end
   **successful**.
5. Click **History / Tasks** to see the run again later. Every run, its
   logs, who started it, and how long it took are kept.

That's the whole idea. Everything else — Ansible, Terraform, schedules,
approvals, runners, secrets — is the same pattern with more settings.

**Stop it:**

```bash
docker compose down        # stops RunForge, keeps your data
docker compose down -v     # stops AND deletes all data (careful!)
```

Your data lives in the Docker volume `runforge-data` (mounted at `/data`
inside the container). Deleting the volume deletes projects, history,
users, and secrets.

### Set your own admin (recommended, before first start)

Edit `docker-compose.yml` (or create a `.env` file next to it):

```bash
RUNFORGE_ADMIN_USER=deepak
RUNFORGE_ADMIN_PASSWORD=pick-a-long-password-here
RUNFORGE_MASTER_KEY=pick-a-long-random-secret-here
```

- `RUNFORGE_ADMIN_USER` / `RUNFORGE_ADMIN_PASSWORD` — used only to create the
  first admin on an empty database. Changing them later does **not** change
  an existing user's password.
- `RUNFORGE_MASTER_KEY` — encrypts stored secrets (keystore). See the big
  warning in [Master key](#master-key-read-this) below.
- `RUNFORGE_SEED_DEMO=1` — optional: creates demo project/templates so you can
  click around. Do not use in production.

Then `docker compose up -d` as before and log in with your own credentials.

---

## 2. The build-it-yourself way: Cargo

You need: Rust (stable) and, for Ansible templates, `ansible` on the machine
that runs jobs. For Terraform templates, `terraform` on the machine that
runs jobs. (The Docker image already includes Ansible; Terraform is optional
there — see Dockerfile.)

```bash
cd runforge
cargo build --release
./target/release/runforge serve
```

Then open http://localhost:8080 and log in as in step 4 above.

Useful flags:

```bash
runforge serve                          # 0.0.0.0:8080, data in ./runforge-data
runforge serve --port 9090              # different port
runforge serve --bind 127.0.0.1         # only this machine can connect
runforge serve --data-dir /var/lib/runforge
runforge serve --no-ui                  # API only, no web pages (see §5)
```

Environment equivalents: `RUNFORGE_UI=off` is the same as `--no-ui`.

Create a user from the command line (for example if you locked yourself out
or run API-only):

```bash
runforge admin create-user --username alice --password '...' --role admin
# roles: admin | operator | viewer  (see FEATURES.md for RBAC detail)
```

---

## 3. Run an Ansible playbook

1. **Projects → New project** → name `webservers`.
2. Add your files to the project: `site.yml` and `inventory.ini`
   (ready-made examples are in [`examples/`](examples/)).
3. **Keystore / Credentials → New**: add the SSH key or password Ansible
   should use. Secrets are encrypted with the master key and masked in logs.
4. **Templates → New template**:
   - Type: `ansible`
   - Playbook: `site.yml`
   - Inventory: `inventory.ini`
   - Credential: the one you just made
   - Extra vars (optional): e.g. `{"env": "prod"}`
5. **Run**. Watch the live output, task by task.

> Note: Ansible/Terraform execution is implemented and the binaries are in
> the Docker image, but in the v0.1 build environment those binaries were
> absent, so execution is marked `Implemented-untested` in FEATURES.md.
> Test with `--check` / a throwaway host first.

Terraform is the same pattern: type `terraform`, point at your `.tf` files.
RunForge can also act as a Terraform HTTP state backend — see
[`examples/terraform-backend.tf`](examples/terraform-backend.tf).

Other template types: `shell` (one script), `steps` (several ordered steps,
see [`examples/steps-template.json`](examples/steps-template.json)), and
`workflow` (several templates in order / parallel with approvals, see
[`examples/workflow.json`](examples/workflow.json)).

---

## 4. Add a runner (another machine runs the jobs)

A **runner** is the same `runforge` binary running on another machine. The
server gives it jobs; the runner runs them locally (so it can reach machines
only it can reach) and streams logs back.

**Step 1 — on the server UI:** **Runners → New runner**. Give it a name and
tags (e.g. `linux,prod`). Copy the token it shows you. (Treat the token like
a password.)

**Step 2 — on the other machine:**

```bash
./runforge runner --server http://your-server:8080 --token PASTE-TOKEN-HERE \
  --name runner-1 --tags linux,prod
```

**Step 3 — use it:** on a template, set the runner/tags it needs. Runs of
that template now execute on a matching runner instead of the server.

Optional relay (lightweight mesh): a runner that can reach the server can
relay for a runner that cannot:

```bash
# on the reachable runner:
./runforge runner --server http://your-server:8080 --token T --relay-listen 8443
# point the isolated runner's --server at that relay address
```

This is a lightweight relay, **not** Ansible receptor — see FEATURES.md.

---

## 5. No-UI mode (API only) + curl examples

For automation, containers, or embedding RunForge inside another tool:

```bash
runforge serve --no-ui --port 8080 --data-dir ./runforge-data
# or: RUNFORGE_UI=off runforge serve
```

The web pages are off; the REST API is fully on. Everything the UI can do,
the API can do (API-first).

```bash
BASE=http://localhost:8080

# 1) Log in, get a token
TOKEN=$(curl -s -X POST $BASE/api/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"username":"admin","password":"admin"}' | python3 -c 'import sys,json;print(json.load(sys.stdin)["token"])')

# 2) Create a project
curl -s -X POST $BASE/api/projects \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
  -d '{"name":"demo","description":"my first project"}'

# 3) Create a shell template in project 1
curl -s -X POST $BASE/api/templates \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
  -d @examples/shell-template.json

# 4) Run template 1
curl -s -X POST $BASE/api/templates/1/run \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
  -d '{}'
# -> returns the task/run id, e.g. {"id": 7, "status": "queued", ...}

# 5) Watch status and logs
curl -s $BASE/api/tasks/7        -H "Authorization: Bearer $TOKEN"
curl -s $BASE/api/tasks/7/logs   -H "Authorization: Bearer $TOKEN"
```

Exact field names are defined by the OpenAPI document — always check it
rather than guessing:

```
GET http://localhost:8080/api/openapi.json
GET http://localhost:8080/healthz        # liveness, no auth
```

There is also a small CLI client (same binary):

```bash
export RUNFORGE_URL=http://localhost:8080
export RUNFORGE_TOKEN=$TOKEN
runforge cli --help
```

---

## 6. Schedules, approvals, webhooks (short version)

- **Schedule:** on a template, add a cron schedule (e.g. `0 2 * * *` = 02:00
  every day). RunForge starts it on time; missed runs during downtime are
  handled per the schedule's policy.
- **Approval:** mark a template/workflow step "requires approval". The run
  pauses until an approver clicks Approve (or approves via API). The person
  who started a run cannot approve their own run where separation-of-duties
  is enabled.
- **Webhook:** each template can have a webhook URL + secret. An external
  system POSTs to it (signed) and the template runs. This is
  webhook-triggered automation; full event-driven rulebooks (EDA) are
  deferred — see FEATURES.md.

---

## 7. Backup and restore

Everything important is in **one place**: the data directory
(`./runforge-data` by default, `/data` in Docker, your PVC in Kubernetes).
It holds the SQLite database and project files.

**Backup (server stopped, or use the built-in backup API/UI if available in
your build):**

```bash
docker compose stop runforge
docker run --rm -v runforge_runforge-data:/data -v "$PWD":/backup alpine \
  tar czf /backup/runforge-backup.tgz -C /data .
docker compose start runforge
```

Without Docker: stop `runforge serve`, copy the whole data directory, start
again. **Also back up your `RUNFORGE_MASTER_KEY` separately** (password
manager) — a backup without the master key cannot decrypt stored secrets.

**Restore:** stop RunForge, put the backed-up data directory back in place
(same path/volume), set the same `RUNFORGE_MASTER_KEY`, start RunForge.

> SQLite rule: **never put the data directory on NFS** (or SMB). SQLite file
> locking over NFS is unreliable and can corrupt the database. Use a local
> disk, a Docker volume, or a Kubernetes PVC with `ReadWriteOnce`.

---

## Master key (read this)

`RUNFORGE_MASTER_KEY` encrypts every secret in the keystore (SSH keys,
passwords, tokens).

- **Lose the master key = lose the keystore.** There is no recovery, no
  backdoor, no "reset" that brings secrets back. Projects, templates and
  history survive; stored secrets do not.
- Set it **before** you store real secrets, keep it in a password manager,
  and use the **same** key after every restart/restore.
- If you never set it, RunForge generates/uses a local default so the demo
  works — that is fine for a laptop demo and **not** fine for production.
- Rotating the key re-encrypts the keystore; do it with a fresh backup in
  hand and test a run afterwards.

---

## Security notes (please read before production)

1. **Change `admin/admin` immediately**, or bootstrap with
   `RUNFORGE_ADMIN_USER` / `RUNFORGE_ADMIN_PASSWORD`. Put RunForge behind
   HTTPS (reverse proxy) before exposing it beyond localhost/LAN.
2. **Local execution = code execution as the RunForge user.** A shell /
   Ansible / Terraform template runs real commands. Anyone who can create or
   run templates can run code on the server (or runner). Use RBAC roles,
   approvals, and separate runners for production. Treat "template author"
   as a privileged role. Local execution on the server is for dev/small
   setups; prefer runners with least privilege.
3. **Docker executor / Docker socket = root.** If you enable Docker
   execution by mounting `/var/run/docker.sock`, anything that can run a job
   can effectively become root on the host. Only do this on a dedicated,
   disposable host, never casually on a shared/production host.
4. **Secrets are masked in logs**, but masking is best-effort (a script can
   transform a secret so the masker no longer recognises it). Don't print
   secrets; keep log access restricted.
5. **No NFS for SQLite** (see Backup). One RunForge server process writes to
   one data directory. Do not run two servers on the same data directory —
   same-host takeover is supported, shared-writer multi-host is not
   (cross-host HA is config-only/deferred; see FEATURES.md).
6. **Runner tokens are passwords.** Scope them with tags, rotate them, and
   use HTTPS between runners and server outside a trusted LAN.
7. **SAML** is config-only via a reverse-proxy/IdP in v0.1; LDAP/OIDC are
   implemented but untested against real vendor directories. Test your IdP
   before relying on it, and keep a local admin break-glass account.

---

## Deployment options in this repo

| File | What it is |
|---|---|
| `Dockerfile` | Multi-stage build → slim runtime with Ansible (+ optional Terraform via `--build-arg INSTALL_TERRAFORM=1`) |
| `docker-compose.yml` | Server + optional runner (`--profile runner`) |
| `k8s/runforge.yaml` | Kubernetes: 1 replica, PVC, Service, commented Ingress |
| `systemd/runforge.service` | Run under systemd on a Linux host |
| `examples/` | Ansible playbook/inventory, Terraform backend, template/workflow JSON |
| `FEATURES.md` | Honest feature matrix vs paid tiers |
| `ARCHITECTURE.md` | Queue, fencing, runner protocol, redaction, recovery |

Kubernetes quick start:

```bash
kubectl apply -f k8s/runforge.yaml
kubectl -n runforge get pods,svc
# edit the Secret in the YAML first: admin password + master key
```

systemd quick start: see comments at the top of `systemd/runforge.service`.

---

## Modes cheat-sheet

```bash
runforge serve [--no-ui] [--port N] [--data-dir D] [--bind A]   # server (default 0.0.0.0:8080, ./runforge-data)
runforge runner --server URL --token T [--tags a,b] [--name N] [--relay-listen PORT]
runforge cli ...                                                # env RUNFORGE_URL / RUNFORGE_TOKEN
runforge admin create-user --username U --password P --role admin|operator|viewer
```

Environment: `RUNFORGE_ADMIN_USER`, `RUNFORGE_ADMIN_PASSWORD` (first-boot
bootstrap), `RUNFORGE_MASTER_KEY`, `RUNFORGE_SEED_DEMO=1`, `RUNFORGE_UI=off`.

## License

Apache-2.0. See [LICENSE](LICENSE). RunForge is a clean-room implementation;
it is not affiliated with Red Hat, Ansible, Semaphore, or Rundeck/PagerDuty.
Product names are used only to describe feature equivalence.
