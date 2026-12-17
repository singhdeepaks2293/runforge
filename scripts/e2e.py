#!/usr/bin/env python3
"""End-to-end test for the RunForge binary (stdlib only).

Usage:
    python3 scripts/e2e.py [path-to-binary]

The binary defaults to ``target/release/runforge`` relative to the repo
root (this script lives in ``scripts/``).

The test boots throwaway RunForge servers on fixed loopback ports
(18099/18100/18101) with a temporary data directory, exercises the HTTP
API end to end, prints PASS/FAIL per check, and exits 1 if any check
failed. All subprocesses are always killed. On failure the server log
tail is printed and the temp directory is kept for debugging.
"""

import hashlib
import hmac
import http.client
import http.cookiejar
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

ADMIN_USER = "admin"
ADMIN_PASSWORD = "adminpass123"
SECRET_VALUE = "s3cr3t-value-xyz"
KEY_NAME = "e2e-secret-key"
PROJECT_NAME = "e2e-project"

MAIN_PORT = 18099
RESTORE_PORT = 18100
NO_UI_PORT = 18101

SUCCESS_STATUSES = {"success", "succeeded", "completed", "complete", "done"}
FAILED_STATUSES = {"failed", "failure", "error", "errored", "cancelled", "canceled"}

# Every subprocess we start: dicts with name/proc/log_path/log_handle.
PROCESSES = []
# Shared state threaded through the checks.
CTX = {}


# --------------------------------------------------------------------------
# Small HTTP client (urllib + cookie jar, one per user)
# --------------------------------------------------------------------------

class Response:
    def __init__(self, status, headers, body):
        self.status = status
        self.headers = headers or {}
        self.body = body or b""
        self.text = self.body.decode("utf-8", "replace")
        try:
            self.json = json.loads(self.text) if self.text.strip() else None
        except (ValueError, TypeError):
            self.json = None

    def snippet(self, limit=400):
        return self.text[:limit].replace("\n", " ")


class Client:
    """HTTP client with its own cookie jar and stored CSRF token."""

    def __init__(self, base_url):
        self.base_url = base_url.rstrip("/")
        self.jar = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(
            urllib.request.HTTPCookieProcessor(self.jar)
        )
        self.csrf_token = None

    def req(self, method, path, body=None, headers=None):
        """Perform a request; never raises for HTTP error statuses.

        ``body`` may be a dict/list (sent as JSON), bytes/str (sent raw),
        or None (no body).
        """
        url = path if path.startswith("http") else self.base_url + path
        data = None
        hdrs = dict(headers or {})
        if isinstance(body, (dict, list)):
            data = json.dumps(body).encode("utf-8")
            hdrs.setdefault("Content-Type", "application/json")
        elif isinstance(body, str):
            data = body.encode("utf-8")
        elif isinstance(body, (bytes, bytearray)):
            data = bytes(body)
        if method.upper() not in ("GET", "HEAD") and self.csrf_token:
            hdrs.setdefault("X-CSRF-Token", self.csrf_token)
        request = urllib.request.Request(url, data=data, headers=hdrs, method=method.upper())
        try:
            with self.opener.open(request, timeout=15) as resp:
                return Response(resp.status, dict(resp.headers.items()), resp.read())
        except urllib.error.HTTPError as exc:
            return Response(exc.code, dict(exc.headers.items()) if exc.headers else {}, exc.read())
        except (urllib.error.URLError, OSError) as exc:
            return Response(0, {}, str(exc).encode("utf-8"))

    def cookie_header(self):
        return "; ".join("%s=%s" % (c.name, c.value) for c in self.jar)

    def login(self, username, password):
        resp = self.req("POST", "/api/auth/login",
                        {"username": username, "password": password})
        assert resp.status in (200, 201), \
            "login as %s -> %s: %s" % (username, resp.status, resp.snippet())
        token = find_key(resp.json, ("csrf_token", "csrfToken", "csrf"))
        if not token:
            for cookie in self.jar:
                if "csrf" in cookie.name.lower():
                    token = cookie.value
                    break
        self.csrf_token = token
        return resp


# --------------------------------------------------------------------------
# Response-shape helpers (tolerant of envelope variations)
# --------------------------------------------------------------------------

def find_key(obj, keys):
    """Depth-first search for the first non-empty value among ``keys``."""
    if isinstance(obj, dict):
        for key in keys:
            value = obj.get(key)
            if value not in (None, "", [], {}):
                return value
        for value in obj.values():
            found = find_key(value, keys)
            if found not in (None, ""):
                return found
    elif isinstance(obj, list):
        for item in obj:
            found = find_key(item, keys)
            if found not in (None, ""):
                return found
    return None


def extract_id(obj, extra_keys=()):
    """Pull an entity/run id out of the usual response envelopes."""
    keys = ("id",) + tuple(extra_keys)
    if isinstance(obj, dict):
        containers = [obj]
        for name in ("data", "entity", "run", "project", "item", "result",
                     "workflow_run", "template", "schedule"):
            nested = obj.get(name)
            if isinstance(nested, dict):
                containers.append(nested)
        for container in containers:
            for key in keys:
                value = container.get(key)
                if value not in (None, ""):
                    return value
    return find_key(obj, keys)


def extract_status(obj):
    if isinstance(obj, dict):
        containers = [obj]
        for name in ("data", "run", "entity", "item", "result", "workflow_run"):
            nested = obj.get(name)
            if isinstance(nested, dict):
                containers.append(nested)
        for container in containers:
            for key in ("status", "state"):
                value = container.get(key)
                if isinstance(value, str) and value:
                    return value.lower()
    value = find_key(obj, ("status", "state"))
    return value.lower() if isinstance(value, str) else None


def extract_items(obj):
    if isinstance(obj, list):
        return obj
    if isinstance(obj, dict):
        for key in ("items", "data", "approvals", "runs", "results",
                    "entities", "projects", "templates"):
            value = obj.get(key)
            if isinstance(value, list):
                return value
    return []


def assert_status(resp, expected, what):
    if isinstance(expected, int):
        expected = (expected,)
    assert resp.status in expected, \
        "%s -> HTTP %s (expected %s): %s" % (what, resp.status, expected, resp.snippet())


# --------------------------------------------------------------------------
# Server process management
# --------------------------------------------------------------------------

def start_process(name, argv, log_path, env=None):
    log_handle = open(log_path, "ab")
    proc = subprocess.Popen(
        argv,
        stdout=log_handle,
        stderr=subprocess.STDOUT,
        env=env,
        stdin=subprocess.DEVNULL,
    )
    entry = {"name": name, "proc": proc, "log_path": log_path,
             "log_handle": log_handle}
    PROCESSES.append(entry)
    return entry


def kill_process(entry):
    proc = entry["proc"]
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                pass


def kill_all():
    for entry in reversed(PROCESSES):
        try:
            kill_process(entry)
        except Exception:
            pass
        try:
            entry["log_handle"].close()
        except Exception:
            pass


def log_tail(entry, lines=60):
    try:
        with open(entry["log_path"], "rb") as handle:
            data = handle.read().decode("utf-8", "replace")
    except OSError as exc:
        return "(could not read log %s: %s)" % (entry["log_path"], exc)
    tail = data.splitlines()[-lines:]
    return "\n".join(tail) if tail else "(log empty)"


def server_env():
    env = dict(os.environ)
    env["RUNFORGE_ADMIN_USER"] = ADMIN_USER
    env["RUNFORGE_ADMIN_PASSWORD"] = ADMIN_PASSWORD
    env["RUNFORGE_SEED_DEMO"] = "0"
    # same master key across instances so backup/restore canary passes
    env["RUNFORGE_MASTER_KEY"] = "11" * 32
    return env


def start_server(name, binary, port, data_dir, log_path, extra_args=()):
    os.makedirs(data_dir, exist_ok=True)
    argv = [binary, "serve", "--port", str(port),
            "--data-dir", data_dir, "--bind", "127.0.0.1"] + list(extra_args)
    entry = start_process(name, argv, log_path, env=server_env())
    base = "http://127.0.0.1:%d" % port
    wait_healthz(base, entry)
    return entry, base


def wait_healthz(base, entry=None, timeout=20):
    deadline = time.time() + timeout
    client = Client(base)
    last = None
    while time.time() < deadline:
        if entry is not None and entry["proc"].poll() is not None:
            raise AssertionError(
                "%s exited early with code %s" % (entry["name"], entry["proc"].returncode))
        resp = client.req("GET", "/healthz")
        last = resp
        if resp.status == 200:
            return resp
        time.sleep(0.25)
    raise AssertionError("server at %s not healthy in %ss (last: %s %s)"
                         % (base, timeout, last.status if last else None,
                            last.snippet() if last else ""))


# --------------------------------------------------------------------------
# Run polling helpers
# --------------------------------------------------------------------------

def fetch_run(client, run_id, extra_paths=()):
    """GET a run from whichever canonical path the server exposes."""
    pid = CTX.get("project_id")
    paths = list(extra_paths)
    paths.append("/api/runs/%s" % run_id)
    if pid:
        paths.append("/api/projects/%s/runs/%s" % (pid, run_id))
    last = None
    for path in paths:
        resp = client.req("GET", path)
        last = resp
        if resp.status == 200:
            return resp
    return last


def fetch_logs(client, run_id, run_resp):
    """Combine any logs embedded in the run object with a logs endpoint."""
    parts = []
    if run_resp is not None and run_resp.text:
        parts.append(run_resp.text)
    pid = CTX.get("project_id")
    paths = ["/api/runs/%s/logs" % run_id]
    if pid:
        paths.append("/api/projects/%s/runs/%s/logs" % (pid, run_id))
    for path in paths:
        resp = client.req("GET", path)
        if resp.status == 200 and resp.text:
            parts.append(resp.text)
            break
    return "\n".join(parts)


def poll_run(client, run_id, want, timeout=30, extra_paths=()):
    """Poll until the run reaches a status in ``want``; return (resp, logs)."""
    assert run_id not in (None, ""), "no run id to poll"
    deadline = time.time() + timeout
    last_status = None
    last_resp = None
    while time.time() < deadline:
        resp = fetch_run(client, run_id, extra_paths=extra_paths)
        last_resp = resp
        if resp is not None and resp.status == 200:
            last_status = extract_status(resp.json)
            if last_status in want:
                return resp, fetch_logs(client, run_id, resp)
            if last_status in (SUCCESS_STATUSES | FAILED_STATUSES):
                raise AssertionError(
                    "run %s finished with status %r, wanted %s"
                    % (run_id, last_status, sorted(want)))
        time.sleep(0.5)
    raise AssertionError(
        "run %s did not reach %s within %ss (last status %r, last HTTP %s)"
        % (run_id, sorted(want), timeout, last_status,
           last_resp.status if last_resp else None))


def list_run_ids(client):
    """Return (set_of_run_ids, endpoint_worked)."""
    pid = CTX.get("project_id")
    paths = []
    if pid:
        paths.append("/api/projects/%s/runs" % pid)
    paths.append("/api/runs")
    for path in paths:
        resp = client.req("GET", path)
        if resp.status == 200:
            ids = set()
            for item in extract_items(resp.json):
                rid = extract_id(item, ("run_id",))
                if rid not in (None, ""):
                    ids.add(str(rid))
            return ids, True
    return set(), False


def create_entity(client, kind, name, data):
    pid = CTX["project_id"]
    resp = client.req("POST", "/api/projects/%s/%s" % (pid, kind),
                      {"name": name, "data": data})
    assert_status(resp, (200, 201), "create %s %r" % (kind, name))
    entity_id = extract_id(resp.json)
    assert entity_id not in (None, ""), \
        "create %s %r returned no id: %s" % (kind, name, resp.snippet())
    return entity_id, resp


def run_template(client, template_id):
    pid = CTX["project_id"]
    resp = client.req(
        "POST", "/api/projects/%s/templates/%s/run" % (pid, template_id),
        {"inputs": {}})
    assert_status(resp, (200, 201, 202), "run template %s" % template_id)
    run_id = extract_id(resp.json, ("run_id",))
    assert run_id not in (None, ""), \
        "template run returned no run id: %s" % resp.snippet()
    return run_id


# --------------------------------------------------------------------------
# Checks
# --------------------------------------------------------------------------

def check_healthz_and_ui():
    client = Client(CTX["base"])
    resp = client.req("GET", "/healthz")
    assert_status(resp, 200, "GET /healthz")
    resp = client.req("GET", "/")
    assert_status(resp, 200, "GET /")
    assert "RunForge" in resp.text, "UI at / does not contain 'RunForge'"


def check_admin_login():
    client = Client(CTX["base"])
    client.login(ADMIN_USER, ADMIN_PASSWORD)
    assert client.csrf_token, "login did not yield a CSRF token"
    resp = client.req("GET", "/api/auth/me")
    assert_status(resp, 200, "GET /api/auth/me")
    assert ADMIN_USER in resp.text, "/api/auth/me does not mention admin user"
    CTX["admin"] = client


def check_project_and_key():
    admin = CTX["admin"]
    resp = admin.req("POST", "/api/projects", {"name": PROJECT_NAME})
    if resp.status in (400, 422):
        resp = admin.req("POST", "/api/projects",
                         {"name": PROJECT_NAME, "data": {}})
    assert_status(resp, (200, 201), "create project")
    project_id = extract_id(resp.json, ("project_id",))
    assert project_id not in (None, ""), \
        "create project returned no id: %s" % resp.snippet()
    CTX["project_id"] = project_id

    create_entity(admin, "keys", KEY_NAME,
                  {"type": "password", "secret": SECRET_VALUE})
    resp = admin.req("GET", "/api/projects/%s/keys" % project_id)
    assert_status(resp, 200, "GET keys list")
    assert KEY_NAME in resp.text, "keys list does not contain the created key"
    assert SECRET_VALUE not in resp.text, \
        "keys list leaks the secret value in plaintext"


def check_shell_template_secret_masking():
    admin = CTX["admin"]
    template_id, _ = create_entity(admin, "templates", "e2e-shell", {
        "type": "shell",
        "script": "echo hello-runforge; echo $MY_SECRET",
        # Contract: secret_env maps env var name -> key NAME in same project.
        "secret_env": {"MY_SECRET": KEY_NAME},
    })
    CTX["template_id"] = template_id
    run_id = run_template(admin, template_id)
    _, logs = poll_run(admin, run_id, SUCCESS_STATUSES)
    assert "hello-runforge" in logs, "run logs missing 'hello-runforge'"
    assert SECRET_VALUE not in logs, "run logs leak the secret value unmasked"
    assert "***" in logs, "run logs do not show the masked secret (***)"


def check_viewer_rbac():
    admin = CTX["admin"]
    resp = admin.req("POST", "/api/users", {
        "username": "viewer1",
        "password": "viewerpass123",
        "role": "viewer",
    })
    assert_status(resp, (200, 201), "create viewer user")

    viewer = Client(CTX["base"])
    viewer.login("viewer1", "viewerpass123")
    pid = CTX["project_id"]
    resp = viewer.req("POST",
                      "/api/projects/%s/templates/%s/run" % (pid, CTX["template_id"]),
                      {"inputs": {}})
    assert resp.status == 403, \
        "viewer template run -> HTTP %s (expected 403): %s" % (resp.status, resp.snippet())
    resp = viewer.req("GET", "/api/projects/%s/templates" % pid)
    assert_status(resp, 200, "viewer GET templates")


def check_workflow_approval():
    admin = CTX["admin"]
    tid = CTX["template_id"]
    workflow_id, _ = create_entity(admin, "workflows", "e2e-workflow", {
        "nodes": [
            {"id": "a", "type": "template", "template_id": tid},
            {"id": "gate", "type": "approval", "approvers": ["admin"]},
            {"id": "b", "type": "template", "template_id": tid},
        ],
        "edges": [
            {"from": "a", "to": "gate", "on": "success"},
            {"from": "gate", "to": "b", "on": "success"},
        ],
    })
    pid = CTX["project_id"]
    resp = admin.req("POST", "/api/projects/%s/workflows/%s/run" % (pid, workflow_id),
                     {"inputs": {}})
    assert_status(resp, (200, 201, 202), "run workflow")
    run_id = extract_id(resp.json, ("run_id", "workflow_run_id"))
    assert run_id not in (None, ""), \
        "workflow run returned no run id: %s" % resp.snippet()

    approval_id = poll_pending_approval(admin, run_id)
    decide_approval(admin, approval_id)

    extra = [
        "/api/workflow-runs/%s" % run_id,
        "/api/projects/%s/workflows/%s/runs/%s" % (pid, workflow_id, run_id),
        "/api/projects/%s/workflow-runs/%s" % (pid, run_id),
    ]
    poll_run(admin, run_id, SUCCESS_STATUSES, extra_paths=extra)


def poll_pending_approval(client, run_id, timeout=30):
    deadline = time.time() + timeout
    last = None
    while time.time() < deadline:
        resp = client.req("GET", "/api/approvals")
        last = resp
        if resp.status == 200:
            pending = []
            for item in extract_items(resp.json):
                status = extract_status(item)
                if status in (None, "pending", "waiting", "awaiting_approval",
                              "awaiting", "requested"):
                    pending.append(item)
            for item in pending:
                owner = find_key(item, ("run_id", "workflow_run_id",
                                        "workflowRunId", "runId"))
                if owner is not None and str(owner) == str(run_id):
                    approval_id = extract_id(item, ("approval_id",))
                    assert approval_id not in (None, ""), "pending approval has no id"
                    return approval_id
            if pending:
                # Fresh instance: any pending approval is ours.
                approval_id = extract_id(pending[0], ("approval_id",))
                if approval_id not in (None, ""):
                    return approval_id
        time.sleep(0.5)
    raise AssertionError(
        "no pending approval for run %s within %ss (last HTTP %s)"
        % (run_id, timeout, last.status if last else None))


def decide_approval(client, approval_id):
    attempts = [
        ("POST", "/api/approvals/%s/decide" % approval_id,
         {"decision": "approved", "status": "approved", "approved": True,
          "comment": "approved by e2e"}),
        ("POST", "/api/approvals/%s/approve" % approval_id,
         {"comment": "approved by e2e"}),
        ("PUT", "/api/approvals/%s" % approval_id,
         {"decision": "approved", "status": "approved"}),
    ]
    last = None
    for method, path, body in attempts:
        resp = client.req(method, path, body)
        last = resp
        if resp.status in (200, 201, 202, 204):
            return
        if resp.status not in (400, 404, 405, 422):
            break
    raise AssertionError("approving %s failed: HTTP %s: %s"
                         % (approval_id, last.status, last.snippet()))


def check_schedule():
    admin = CTX["admin"]
    pid = CTX["project_id"]

    resp = admin.req("POST", "/api/projects/%s/schedules" % pid, {
        "name": "e2e-bad-cron",
        "data": {"cron": "not a cron", "template_id": CTX["template_id"],
                 "enabled": True},
    })
    assert resp.status == 400, \
        "invalid cron create -> HTTP %s (expected 400): %s" % (resp.status, resp.snippet())

    schedule_id, _ = create_entity(admin, "schedules", "e2e-schedule", {
        "cron": "* * * * *",
        "template_id": CTX["template_id"],
        "enabled": True,
    })
    before_ids, _ = list_run_ids(admin)
    resp = admin.req(
        "POST", "/api/projects/%s/schedules/%s/run-now" % (pid, schedule_id), {})
    assert_status(resp, (200, 201, 202), "schedule run-now")
    run_id = extract_id(resp.json, ("run_id",))
    if run_id in (None, "") or str(run_id) == str(schedule_id):
        run_id = wait_new_run_id(admin, before_ids)
    poll_run(admin, run_id, SUCCESS_STATUSES)


def wait_new_run_id(client, before_ids, timeout=30):
    deadline = time.time() + timeout
    while time.time() < deadline:
        ids, worked = list_run_ids(client)
        new_ids = ids - before_ids
        if worked and new_ids:
            return sorted(new_ids)[-1]
        time.sleep(0.5)
    raise AssertionError("no new run appeared within %ss" % timeout)


def check_runner():
    admin = CTX["admin"]
    pid = CTX["project_id"]
    resp = admin.req("POST", "/api/projects/%s/runners" % pid, {
        "name": "r1",
        "data": {"tags": ["lab"], "project_id": pid},
    })
    assert_status(resp, (200, 201), "create runner enrollment")
    token = find_key(resp.json, ("enrollment_token", "enrollmentToken", "token"))
    assert token, "runner enrollment response has no enrollment_token"

    log_path = os.path.join(CTX["tmp"], "runner.log")
    entry = start_process("runner", [
        CTX["binary"], "runner",
        "--server", CTX["base"],
        "--token", str(token),
        "--tags", "lab",
        "--name", "r1",
    ], log_path, env=server_env())
    try:
        # Give the runner a moment to enroll/connect; the run poll below
        # tolerates queueing while it comes online.
        time.sleep(1.0)
        assert entry["proc"].poll() is None, \
            "runner exited early with code %s" % entry["proc"].returncode

        template_id, _ = create_entity(admin, "templates", "e2e-runner-shell", {
            "type": "shell",
            "script": "echo from-runner",
            "runner_tags": ["lab"],
        })
        run_id = run_template(admin, template_id)
        _, logs = poll_run(admin, run_id, SUCCESS_STATUSES)
        assert "from-runner" in logs, "runner run logs missing 'from-runner'"
    finally:
        kill_process(entry)


def raw_method(client, method, path, body_obj):
    """Issue a request with http.client (for LOCK/UNLOCK verbs)."""
    host_port = client.base_url.split("://", 1)[1]
    host, _, port = host_port.partition(":")
    conn = http.client.HTTPConnection(host, int(port or "80"), timeout=15)
    body = json.dumps(body_obj).encode("utf-8")
    headers = {
        "Content-Type": "application/json",
        "Content-Length": str(len(body)),
        "Cookie": client.cookie_header(),
    }
    if client.csrf_token:
        headers["X-CSRF-Token"] = client.csrf_token
    try:
        conn.request(method, path, body=body, headers=headers)
        resp = conn.getresponse()
        return Response(resp.status, dict(resp.getheaders()), resp.read())
    finally:
        conn.close()


def check_tf_backend():
    admin = CTX["admin"]
    pid = CTX["project_id"]
    lock_path = "/api/tf/%s/default/lock" % pid
    state_path = "/api/tf/%s/default/state" % pid

    resp = raw_method(admin, "LOCK", lock_path, {"ID": "lock1", "Who": "e2e"})
    assert_status(resp, 200, "TF LOCK lock1")

    resp = raw_method(admin, "LOCK", lock_path, {"ID": "lock2", "Who": "e2e-other"})
    assert resp.status in (409, 423), \
        "second TF LOCK -> HTTP %s (expected 409/423): %s" % (resp.status, resp.snippet())

    resp = admin.req("POST", state_path, {"version": 4, "serial": 1})
    assert_status(resp, 200, "TF POST state")

    resp = admin.req("GET", state_path)
    assert_status(resp, 200, "TF GET state")
    assert "serial" in resp.text, "TF state does not contain serial: %s" % resp.snippet()

    resp = raw_method(admin, "UNLOCK", lock_path, {"ID": "lock1"})
    assert_status(resp, 200, "TF UNLOCK lock1")

    resp = raw_method(admin, "LOCK", lock_path, {"ID": "lock3", "Who": "e2e"})
    assert_status(resp, 200, "TF LOCK again after unlock")
    resp = raw_method(admin, "UNLOCK", lock_path, {"ID": "lock3"})
    assert_status(resp, 200, "TF UNLOCK lock3")


def check_webhook():
    admin = CTX["admin"]
    webhook_id, _ = create_entity(admin, "webhooks", "e2e-webhook", {
        "secret": "hooksecret",
        "template_id": CTX["template_id"],
        "conditions": [{"path": "$.action", "op": "eq", "value": "deploy"}],
        "match": "all",
    })

    before_ids, list_worked = list_run_ids(admin)
    body = json.dumps({"action": "deploy"})
    timestamp = str(int(time.time()))
    signature = hmac.new(
        b"hooksecret",
        (timestamp + "." + body).encode("utf-8"),
        hashlib.sha256,
    ).hexdigest()
    anon = Client(CTX["base"])
    resp = anon.req("POST", "/api/hooks/%s" % webhook_id, body, headers={
        "Content-Type": "application/json",
        "X-RF-Timestamp": timestamp,
        "X-RF-Signature": "sha256=" + signature,
    })
    assert resp.status in (200, 202), \
        "signed webhook -> HTTP %s (expected 200/202): %s" % (resp.status, resp.snippet())

    run_id = extract_id(resp.json, ("run_id",))
    if list_worked:
        # A new run must actually appear.
        wait_new_run_id(admin, before_ids, timeout=15)
    else:
        assert run_id not in (None, ""), \
            "webhook response has no run id and runs list is unavailable"

    bad_ts = str(int(time.time()))
    resp = anon.req("POST", "/api/hooks/%s" % webhook_id, body, headers={
        "Content-Type": "application/json",
        "X-RF-Timestamp": bad_ts,
        "X-RF-Signature": "sha256=" + ("0" * 64),
    })
    assert resp.status in (401, 403), \
        "bad-signature webhook -> HTTP %s (expected 401/403): %s" % (resp.status, resp.snippet())


def check_steps_resume():
    admin = CTX["admin"]
    marker = os.path.join(CTX["tmp"], "steps-marker")
    template_id, _ = create_entity(admin, "templates", "e2e-steps", {
        "type": "steps",
        "steps": [
            {"name": "s1", "type": "command", "command": "echo step-one"},
            {"name": "s2", "type": "command",
             "command": "if [ -f %s ]; then echo step-two; else touch %s; exit 1; fi"
                        % (marker, marker)},
        ],
    })
    run_id = run_template(admin, template_id)
    poll_run(admin, run_id, FAILED_STATUSES)

    resp = admin.req("POST", "/api/runs/%s/resume" % run_id, {})
    assert_status(resp, (200, 201, 202), "resume run")
    _, logs = poll_run(admin, run_id, SUCCESS_STATUSES)
    assert "step-two" in logs, "resumed run logs missing 'step-two'"


def check_audit_analytics_openapi_capabilities():
    admin = CTX["admin"]

    resp = admin.req("GET", "/api/audit/export?format=json")
    assert_status(resp, 200, "GET /api/audit/export?format=json")
    lowered = resp.text.lower()
    assert "login" in lowered or "run" in lowered, \
        "audit export mentions neither login nor run: %s" % resp.snippet()

    resp = first_ok(admin, ["/api/analytics", "/api/analytics/summary",
                            "/api/stats"])
    assert resp is not None, "analytics endpoint did not return 200"

    resp = first_ok(admin, ["/api/openapi.json", "/openapi.json",
                            "/api/openapi", "/api/docs/openapi.json"])
    assert resp is not None, "openapi endpoint did not return 200"
    assert "/api/projects" in resp.text, "openapi document lacks /api/projects"

    resp = first_ok(admin, ["/api/capabilities", "/api/meta/capabilities",
                            "/api/system/capabilities"])
    assert resp is not None, "capabilities endpoint did not return 200"


def first_ok(client, paths):
    for path in paths:
        resp = client.req("GET", path)
        if resp.status == 200:
            return resp
    return None


def check_backup_restore():
    admin = CTX["admin"]
    resp = admin.req("POST", "/api/backup", {})
    assert_status(resp, 200, "POST /api/backup")
    assert len(resp.body) > 1000, \
        "backup archive too small: %d bytes" % len(resp.body)
    archive = resp.body

    data2 = os.path.join(CTX["tmp"], "data2")
    entry, base2 = start_server(
        "server2-restore", CTX["binary"], RESTORE_PORT, data2,
        os.path.join(CTX["tmp"], "server2.log"))
    try:
        client2 = Client(base2)
        client2.login(ADMIN_USER, ADMIN_PASSWORD)
        resp = client2.req("POST", "/api/restore", archive, headers={
            "Content-Type": "application/octet-stream",
        })
        assert_status(resp, 200, "POST /api/restore")

        wait_healthz(base2, entry)
        fresh = Client(base2)
        fresh.login(ADMIN_USER, ADMIN_PASSWORD)
        resp = fresh.req("GET", "/api/projects")
        assert_status(resp, 200, "GET /api/projects on restored server")
        assert PROJECT_NAME in resp.text, \
            "restored server does not list project %r: %s" % (PROJECT_NAME, resp.snippet())
    finally:
        kill_process(entry)


def check_no_ui():
    data3 = os.path.join(CTX["tmp"], "data3")
    entry, base3 = start_server(
        "server3-no-ui", CTX["binary"], NO_UI_PORT, data3,
        os.path.join(CTX["tmp"], "server3.log"), extra_args=["--no-ui"])
    try:
        client = Client(base3)
        resp = client.req("GET", "/")
        assert resp.status == 404, \
            "--no-ui GET / -> HTTP %s (expected 404)" % resp.status
        resp = client.req("GET", "/healthz")
        assert_status(resp, 200, "--no-ui GET /healthz")
        client.login(ADMIN_USER, ADMIN_PASSWORD)
        resp = client.req("GET", "/api/projects")
        assert_status(resp, 200, "--no-ui GET /api/projects")
    finally:
        kill_process(entry)


CHECKS = [
    ("healthz and UI", check_healthz_and_ui),
    ("admin login and /api/auth/me", check_admin_login),
    ("project + key secret redaction", check_project_and_key),
    ("shell template secret_env masking", check_shell_template_secret_masking),
    ("viewer RBAC", check_viewer_rbac),
    ("workflow approval gate", check_workflow_approval),
    ("schedule run-now + invalid cron", check_schedule),
    ("runner execution", check_runner),
    ("terraform backend lock/state", check_tf_backend),
    ("webhook HMAC", check_webhook),
    ("steps resume", check_steps_resume),
    ("audit/analytics/openapi/capabilities",
     check_audit_analytics_openapi_capabilities),
    ("backup and restore", check_backup_restore),
    ("--no-ui mode", check_no_ui),
]


def main(argv):
    script_dir = os.path.dirname(os.path.abspath(__file__))
    repo_root = os.path.dirname(script_dir)
    if len(argv) > 1:
        binary = os.path.abspath(argv[1])
    else:
        binary = os.path.join(repo_root, "target", "release", "runforge")

    if not (os.path.isfile(binary) and os.access(binary, os.X_OK)):
        print("FAIL startup: binary not found or not executable: %s" % binary)
        return 1

    tmp = tempfile.mkdtemp(prefix="runforge-e2e-")
    CTX["tmp"] = tmp
    CTX["binary"] = binary
    failures = []

    try:
        try:
            _, base = start_server(
                "server-main", binary, MAIN_PORT,
                os.path.join(tmp, "data"),
                os.path.join(tmp, "server.log"))
            CTX["base"] = base
        except Exception as exc:  # server never came up: everything fails
            print("FAIL startup: %s" % exc)
            failures.append("startup")
            for name, _ in CHECKS:
                print("FAIL %s: server did not start" % name)
                failures.append(name)
            return finish(failures, tmp)

        for name, fn in CHECKS:
            try:
                fn()
            except Exception as exc:
                print("FAIL %s: %s" % (name, exc))
                failures.append(name)
            else:
                print("PASS %s" % name)
            sys.stdout.flush()

        return finish(failures, tmp)
    finally:
        kill_all()


def finish(failures, tmp):
    if failures:
        print("\n%d check(s) failed: %s" % (len(failures), ", ".join(failures)))
        for entry in PROCESSES:
            print("\n--- %s log tail (%s) ---" % (entry["name"], entry["log_path"]))
            print(log_tail(entry))
        print("\nTemp dir kept for debugging: %s" % tmp)
        return 1
    print("\nAll %d checks passed." % len(CHECKS))
    shutil.rmtree(tmp, ignore_errors=True)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
