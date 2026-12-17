pub const UI_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>RunForge</title>
<style>
:root {
  --sidebar-bg: #1b2430;
  --sidebar-bg-2: #141c26;
  --sidebar-text: #c7d2de;
  --sidebar-muted: #7e8fa3;
  --sidebar-hover: #243144;
  --sidebar-active: #1e3a3a;
  --accent: #00bfa6;
  --accent-dark: #009e88;
  --accent-soft: #e0f7f3;
  --bg: #f3f5f7;
  --surface: #ffffff;
  --surface-2: #f8fafb;
  --border: #dde4ea;
  --border-strong: #cbd6df;
  --text: #1f2b36;
  --muted: #68798a;
  --faint: #93a5b5;
  --danger: #d64545;
  --danger-soft: #fdecec;
  --warn: #b7791f;
  --warn-soft: #fff4d6;
  --ok: #178a50;
  --ok-soft: #e2f4e9;
  --info: #2563eb;
  --info-soft: #e3ecfd;
  --shadow: 0 8px 28px rgba(20, 35, 50, .14);
  --shadow-sm: 0 1px 3px rgba(20, 35, 50, .08);
  --radius: 10px;
  --mono: ui-monospace, SFMono-Regular, Menlo, Consolas, "Liberation Mono", monospace;
  --sans: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
}
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; min-height: 100%; }
body { font-family: var(--sans); background: var(--bg); color: var(--text); font-size: 14px; line-height: 1.45; }
a { color: var(--accent-dark); text-decoration: none; }
a:hover { text-decoration: underline; }
button, input, select, textarea { font-family: inherit; font-size: 14px; }
.hidden { display: none !important; }
.muted { color: var(--muted); }
.faint { color: var(--faint); }
.small { font-size: 12px; }
.mono { font-family: var(--mono); font-size: 12.5px; }
.nowrap { white-space: nowrap; }
.truncate { max-width: 340px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.right { text-align: right; }
.mt { margin-top: 16px; }
.mb { margin-bottom: 16px; }
/* ---------- Login ---------- */
#loginView { min-height: 100vh; display: flex; align-items: center; justify-content: center; background: radial-gradient(900px 500px at 15% 10%, rgba(0, 191, 166, .22), transparent 60%), radial-gradient(800px 500px at 90% 90%, rgba(37, 99, 235, .18), transparent 60%), #141c26; padding: 24px; }
.login-card { width: 100%; max-width: 400px; background: var(--surface); border-radius: 14px; box-shadow: var(--shadow); padding: 34px 34px 28px; }
.login-logo { display: flex; align-items: center; gap: 12px; margin-bottom: 6px; }
.logo-mark { width: 42px; height: 42px; border-radius: 10px; background: linear-gradient(135deg, var(--accent), #008f7a); color: #ffffff; display: flex; align-items: center; justify-content: center; font-size: 22px; font-weight: 800; flex: none; }
.logo-mark.sm { width: 32px; height: 32px; border-radius: 8px; font-size: 17px; }
.login-logo h1 { margin: 0; font-size: 25px; letter-spacing: -.4px; }
.login-sub { color: var(--muted); margin: 2px 0 22px; }
.login-card label { display: block; font-weight: 600; font-size: 13px; margin: 14px 0 5px; }
.login-card input { width: 100%; }
.login-btn { width: 100%; margin-top: 22px; padding: 11px; font-size: 15px; }
.login-foot { margin-top: 18px; text-align: center; color: var(--faint); font-size: 12px; }
/* ---------- App frame ---------- */
#appView { display: flex; min-height: 100vh; }
#sidebar { width: 232px; flex: none; background: linear-gradient(180deg, var(--sidebar-bg), var(--sidebar-bg-2)); color: var(--sidebar-text); display: flex; flex-direction: column; position: sticky; top: 0; height: 100vh; overflow-y: auto; z-index: 30; }
.sidebar-brand { display: flex; align-items: center; gap: 10px; padding: 18px 18px 14px; }
.sidebar-brand .brand-name { font-size: 19px; font-weight: 750; color: #ffffff; letter-spacing: -.3px; line-height: 1.1; }
.sidebar-brand .brand-sub { font-size: 11px; color: var(--sidebar-muted); letter-spacing: .6px; text-transform: uppercase; }
.nav-section { padding: 14px 18px 5px; font-size: 10.5px; font-weight: 700; letter-spacing: 1.1px; text-transform: uppercase; color: var(--sidebar-muted); }
#sidebar nav { padding: 0 10px; }
.nav-item { display: flex; align-items: center; gap: 10px; width: 100%; padding: 8px 10px; margin: 1px 0; border: 0; border-radius: 8px; background: transparent; color: var(--sidebar-text); cursor: pointer; text-align: left; font-size: 13.5px; }
.nav-item:hover { background: var(--sidebar-hover); color: #ffffff; }
.nav-item.active { background: var(--sidebar-active); color: #ffffff; box-shadow: inset 3px 0 0 var(--accent); }
.nav-item .nav-icon { width: 18px; text-align: center; flex: none; color: var(--accent); font-size: 14px; }
.nav-item:not(.active) .nav-icon { color: var(--sidebar-muted); }
.sidebar-foot { margin-top: auto; padding: 14px 18px; border-top: 1px solid rgba(255, 255, 255, .08); font-size: 12px; color: var(--sidebar-muted); }
.sidebar-foot .dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; background: var(--accent); margin-right: 6px; }
#mainWrap { flex: 1; min-width: 0; display: flex; flex-direction: column; }
#topbar { height: 58px; flex: none; background: var(--surface); border-bottom: 1px solid var(--border); display: flex; align-items: center; gap: 14px; padding: 0 22px; position: sticky; top: 0; z-index: 20; }
#pageTitle { font-size: 18px; font-weight: 700; letter-spacing: -.2px; white-space: nowrap; }
#pageSubtitle { color: var(--muted); font-size: 12.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.topbar-spacer { flex: 1; }
.project-switcher { display: flex; align-items: center; gap: 8px; }
.project-switcher label { font-size: 12px; font-weight: 700; color: var(--muted); text-transform: uppercase; letter-spacing: .6px; }
#projectSelect { min-width: 190px; font-weight: 600; }
.user-chip { display: flex; align-items: center; gap: 9px; padding-left: 14px; border-left: 1px solid var(--border); }
.avatar { width: 32px; height: 32px; border-radius: 50%; background: var(--accent-soft); color: var(--accent-dark); font-weight: 800; display: flex; align-items: center; justify-content: center; flex: none; }
.user-chip .u-name { font-weight: 650; line-height: 1.15; }
.user-chip .u-role { font-size: 11.5px; color: var(--muted); line-height: 1.15; }
#content { padding: 22px; max-width: 1460px; width: 100%; margin: 0 auto; }
/* ---------- Banners ---------- */
.banner { border-radius: var(--radius); padding: 12px 16px; margin-bottom: 14px; display: flex; gap: 10px; align-items: flex-start; border: 1px solid transparent; font-size: 13.5px; }
.banner strong { font-weight: 700; }
.banner.warn { background: var(--warn-soft); border-color: #ecd28a; color: #6b4e08; }
.banner.danger { background: var(--danger-soft); border-color: #f2b8b8; color: #7c1d1d; }
.banner.info { background: var(--info-soft); border-color: #b9cdf5; color: #1e3a6e; }
.banner .banner-x { margin-left: auto; border: 0; background: transparent; cursor: pointer; color: inherit; font-size: 15px; line-height: 1; padding: 2px; }
/* ---------- Buttons / inputs ---------- */
.btn { display: inline-flex; align-items: center; gap: 6px; border: 1px solid var(--border-strong); background: var(--surface); color: var(--text); border-radius: 8px; padding: 7px 13px; cursor: pointer; font-weight: 600; font-size: 13px; white-space: nowrap; }
.btn:hover { background: var(--surface-2); border-color: var(--faint); }
.btn:disabled { opacity: .55; cursor: not-allowed; }
.btn.primary { background: var(--accent); border-color: var(--accent); color: #ffffff; }
.btn.primary:hover { background: var(--accent-dark); border-color: var(--accent-dark); }
.btn.danger { background: var(--surface); border-color: #e5a3a3; color: var(--danger); }
.btn.danger:hover { background: var(--danger-soft); }
.btn.ghost { border-color: transparent; background: transparent; color: var(--muted); }
.btn.ghost:hover { background: var(--surface-2); color: var(--text); }
.btn.sm { padding: 4px 9px; font-size: 12.5px; border-radius: 7px; }
.btn.dark { background: var(--sidebar-bg); border-color: var(--sidebar-bg); color: #ffffff; }
input[type="text"], input[type="password"], input[type="number"], input[type="email"], input[type="search"], select, textarea { border: 1px solid var(--border-strong); border-radius: 8px; padding: 8px 10px; background: var(--surface); color: var(--text); outline: none; }
input:focus, select:focus, textarea:focus { border-color: var(--accent); box-shadow: 0 0 0 3px rgba(0, 191, 166, .18); }
textarea { width: 100%; resize: vertical; }
textarea.code { font-family: var(--mono); font-size: 12.5px; line-height: 1.5; background: #fbfcfd; }
.field { margin-bottom: 13px; }
.field label { display: block; font-weight: 600; font-size: 13px; margin-bottom: 5px; }
.field .hint { font-size: 12px; color: var(--muted); margin-top: 4px; }
.field input[type="text"], .field input[type="password"], .field input[type="number"], .field select { width: 100%; }
.form-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 0 16px; }
.checkline { display: flex; align-items: center; gap: 8px; font-weight: 600; font-size: 13px; cursor: pointer; }
.toolbar { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin-bottom: 14px; }
.toolbar .spacer { flex: 1; }
.toolbar input[type="search"] { min-width: 220px; }
/* ---------- Cards / tables ---------- */
.card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow-sm); margin-bottom: 18px; overflow: hidden; }
.card-head { display: flex; align-items: center; gap: 10px; padding: 14px 18px; border-bottom: 1px solid var(--border); flex-wrap: wrap; }
.card-head h2, .card-head h3 { margin: 0; font-size: 15px; font-weight: 700; }
.card-head .spacer { flex: 1; }
.card-body { padding: 16px 18px; }
.card-body.flush { padding: 0; }
.grid { display: grid; gap: 16px; }
.grid.stats { grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); margin-bottom: 18px; }
.grid.two { grid-template-columns: 1fr 1fr; }
.grid.dash { grid-template-columns: 2fr 1fr; align-items: start; }
.stat-card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow-sm); padding: 16px 18px; position: relative; overflow: hidden; }
.stat-card::before { content: ""; position: absolute; left: 0; top: 0; bottom: 0; width: 4px; background: var(--accent); }
.stat-card.red::before { background: var(--danger); }
.stat-card.amber::before { background: #e0a100; }
.stat-card.blue::before { background: var(--info); }
.stat-label { font-size: 11.5px; font-weight: 700; letter-spacing: .7px; text-transform: uppercase; color: var(--muted); }
.stat-value { font-size: 30px; font-weight: 800; letter-spacing: -.6px; line-height: 1.15; margin-top: 2px; }
.stat-sub { font-size: 12.5px; color: var(--muted); }
table.tbl { width: 100%; border-collapse: collapse; }
table.tbl th { text-align: left; font-size: 11.5px; font-weight: 700; letter-spacing: .6px; text-transform: uppercase; color: var(--muted); padding: 10px 14px; border-bottom: 1px solid var(--border); background: var(--surface-2); white-space: nowrap; }
table.tbl td { padding: 10px 14px; border-bottom: 1px solid var(--border); vertical-align: middle; }
table.tbl tbody tr:last-child td { border-bottom: 0; }
table.tbl tbody tr:hover { background: #f4faf9; }
table.tbl tr.clickable { cursor: pointer; }
.cell-name { font-weight: 650; }
.cell-sub { font-size: 12px; color: var(--muted); }
.row-actions { display: flex; gap: 6px; justify-content: flex-end; flex-wrap: wrap; }
.empty { padding: 42px 20px; text-align: center; color: var(--muted); }
.empty .empty-icon { font-size: 34px; color: var(--faint); margin-bottom: 8px; }
.empty h3 { margin: 0 0 4px; color: var(--text); font-size: 15px; }
.loading { padding: 42px 20px; text-align: center; color: var(--muted); }
.spinner { width: 26px; height: 26px; border-radius: 50%; border: 3px solid var(--accent-soft); border-top-color: var(--accent); margin: 0 auto 10px; animation: spin .8s linear infinite; }
@keyframes spin {
  to { transform: rotate(360deg); }
}
/* ---------- Pills / tags ---------- */
.pill { display: inline-flex; align-items: center; gap: 5px; padding: 2px 9px; border-radius: 999px; font-size: 12px; font-weight: 700; white-space: nowrap; background: #edf1f4; color: #52616f; }
.pill::before { content: ""; width: 7px; height: 7px; border-radius: 50%; background: currentColor; flex: none; }
.pill.ok { background: var(--ok-soft); color: var(--ok); }
.pill.bad { background: var(--danger-soft); color: var(--danger); }
.pill.warn { background: var(--warn-soft); color: var(--warn); }
.pill.info { background: var(--info-soft); color: var(--info); }
.pill.teal { background: var(--accent-soft); color: var(--accent-dark); }
.pill.running::before { animation: pulse 1.1s ease-in-out infinite; }
@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: .25; }
}
.tag { display: inline-block; padding: 1px 7px; margin: 1px 2px 1px 0; border-radius: 5px; background: #edf1f4; color: #52616f; font-size: 11.5px; font-family: var(--mono); }
.tag.teal { background: var(--accent-soft); color: var(--accent-dark); }
/* ---------- Modal / toast ---------- */
#modalOverlay { position: fixed; inset: 0; background: rgba(18, 28, 38, .55); display: flex; align-items: flex-start; justify-content: center; padding: 48px 18px 24px; z-index: 100; overflow-y: auto; }
.modal { background: var(--surface); border-radius: 13px; box-shadow: var(--shadow); width: 100%; max-width: 640px; animation: modalIn .16s ease-out; }
.modal.wide { max-width: 820px; }
@keyframes modalIn {
  from { opacity: 0; transform: translateY(8px); }
  to { opacity: 1; transform: none; }
}
.modal-head { display: flex; align-items: center; gap: 10px; padding: 17px 22px 0; }
.modal-head h2 { margin: 0; font-size: 17px; flex: 1; }
.modal-body { padding: 16px 22px; }
.modal-foot { display: flex; justify-content: flex-end; gap: 9px; padding: 0 22px 19px; flex-wrap: wrap; }
#toasts { position: fixed; right: 20px; bottom: 20px; z-index: 200; display: flex; flex-direction: column; gap: 9px; max-width: min(430px, calc(100vw - 40px)); }
.toast { background: var(--sidebar-bg); color: #ffffff; border-radius: 10px; padding: 12px 15px; box-shadow: var(--shadow); font-size: 13.5px; display: flex; gap: 9px; align-items: flex-start; animation: modalIn .18s ease-out; word-break: break-word; }
.toast.ok { border-left: 4px solid var(--accent); }
.toast.err { border-left: 4px solid var(--danger); }
.toast.info { border-left: 4px solid var(--info); }
/* ---------- Run detail / logs ---------- */
.log-viewer { background: #101820; color: #d7e3ee; border-radius: 0 0 var(--radius) var(--radius); font-family: var(--mono); font-size: 12.5px; line-height: 1.55; padding: 14px 16px; height: 520px; overflow-y: auto; white-space: pre-wrap; word-break: break-word; }
.log-line { display: flex; gap: 12px; }
.log-seq { color: #5b7186; flex: none; min-width: 44px; text-align: right; user-select: none; }
.log-ts { color: #5b7186; flex: none; }
.log-stream-stderr .log-text { color: #ffb4b4; }
.log-stream-system .log-text { color: #8fe3d4; }
.log-empty { color: #5b7186; }
.kv { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 12px 22px; }
.kv .k { font-size: 11px; font-weight: 700; letter-spacing: .6px; text-transform: uppercase; color: var(--muted); }
.kv .v { font-weight: 600; margin-top: 1px; word-break: break-word; }
pre.json { background: #f6f8fa; border: 1px solid var(--border); border-radius: 8px; padding: 13px 15px; font-family: var(--mono); font-size: 12.5px; line-height: 1.55; overflow-x: auto; max-height: 480px; overflow-y: auto; margin: 0; white-space: pre-wrap; word-break: break-word; }
details.raw { margin-top: 12px; }
details.raw summary { cursor: pointer; font-weight: 600; color: var(--muted); font-size: 13px; }
/* ---------- Files ---------- */
.files-layout { display: grid; grid-template-columns: 300px 1fr; gap: 16px; align-items: start; }
.file-item { display: flex; align-items: center; gap: 8px; width: 100%; text-align: left; border: 0; border-bottom: 1px solid var(--border); background: transparent; padding: 9px 14px; cursor: pointer; }
.file-item:hover { background: #f4faf9; }
.file-item.active { background: var(--accent-soft); }
.file-item .f-path { flex: 1; font-family: var(--mono); font-size: 12.5px; word-break: break-all; }
.file-item .f-size { color: var(--faint); font-size: 11.5px; white-space: nowrap; }
textarea.file-editor { min-height: 480px; }
/* ---------- Chart / misc ---------- */
.chart-wrap { padding: 8px 6px 2px; }
.chart-wrap svg { width: 100%; height: auto; display: block; }
.legend { display: flex; gap: 16px; flex-wrap: wrap; font-size: 12.5px; color: var(--muted); padding: 4px 4px 8px; }
.legend .swatch { display: inline-block; width: 11px; height: 11px; border-radius: 3px; margin-right: 5px; vertical-align: -1px; }
.method { display: inline-block; min-width: 58px; text-align: center; padding: 2px 6px; border-radius: 5px; font-family: var(--mono); font-size: 11.5px; font-weight: 800; background: #edf1f4; color: #52616f; }
.method.get { background: var(--info-soft); color: var(--info); }
.method.post { background: var(--ok-soft); color: var(--ok); }
.method.put, .method.patch { background: var(--warn-soft); color: var(--warn); }
.method.delete { background: var(--danger-soft); color: var(--danger); }
.approval-item { display: flex; gap: 10px; align-items: flex-start; padding: 12px 18px; border-bottom: 1px solid var(--border); }
.approval-item:last-child { border-bottom: 0; }
.approval-item .a-main { flex: 1; min-width: 0; }
.cap-list { list-style: none; margin: 0; padding: 0; }
.cap-list li { display: flex; gap: 9px; align-items: baseline; padding: 7px 0; border-bottom: 1px solid var(--border); }
.cap-list li:last-child { border-bottom: 0; }
.token-once { background: var(--warn-soft); border: 1px solid #ecd28a; border-radius: 8px; padding: 12px 14px; font-family: var(--mono); font-size: 12.5px; word-break: break-all; }
.section-title { font-size: 13px; font-weight: 800; letter-spacing: .7px; text-transform: uppercase; color: var(--muted); margin: 22px 0 10px; }
.section-title:first-child { margin-top: 0; }
@media (max-width: 980px) {
  .grid.two, .grid.dash, .files-layout { grid-template-columns: 1fr; }
  #pageSubtitle { display: none; }
}
@media (max-width: 760px) {
  #sidebar { width: 64px; }
  .sidebar-brand .brand-text, .nav-item .nav-label, .nav-section, .sidebar-foot .foot-text { display: none; }
  .nav-item { justify-content: center; }
  #content { padding: 14px; }
  #topbar { padding: 0 12px; gap: 8px; }
  #projectSelect { min-width: 120px; }
  .user-chip .u-meta { display: none; }
  .form-grid { grid-template-columns: 1fr; }
  table.tbl th, table.tbl td { padding: 8px 9px; }
}
</style>
</head>
<body>

<div id="loginView" class="hidden">
  <form class="login-card" id="loginForm">
    <div class="login-logo">
      <div class="logo-mark">R</div>
      <div>
        <h1>RunForge</h1>
      </div>
    </div>
    <p class="login-sub">Automation runner &mdash; sign in to continue.</p>
    <label for="loginUser">Username</label>
    <input type="text" id="loginUser" autocomplete="username" required>
    <label for="loginPass">Password</label>
    <input type="password" id="loginPass" autocomplete="current-password" required>
    <label for="loginTotp">TOTP code <span class="muted" style="font-weight:400">(if enabled)</span></label>
    <input type="text" id="loginTotp" autocomplete="one-time-code" inputmode="numeric" placeholder="123456">
    <div id="loginError" class="banner danger hidden" style="margin-top:16px;margin-bottom:0"></div>
    <button type="submit" class="btn primary login-btn" id="loginBtn">Sign in</button>
    <div class="login-foot">Self-hosted &middot; air-gap safe &middot; no external assets</div>
  </form>
</div>

<div id="appView" class="hidden">
  <aside id="sidebar">
    <div class="sidebar-brand">
      <div class="logo-mark sm">R</div>
      <div class="brand-text">
        <div class="brand-name">RunForge</div>
        <div class="brand-sub">Automation</div>
      </div>
    </div>
    <div class="nav-section">Overview</div>
    <nav id="navMain">
      <button class="nav-item" data-page="dashboard"><span class="nav-icon">&#9638;</span><span class="nav-label">Dashboard</span></button>
      <button class="nav-item" data-page="templates"><span class="nav-icon">&#9636;</span><span class="nav-label">Templates</span></button>
      <button class="nav-item" data-page="tasks"><span class="nav-icon">&#9654;</span><span class="nav-label">Tasks</span></button>
      <button class="nav-item" data-page="workflows"><span class="nav-icon">&#10548;</span><span class="nav-label">Workflows</span></button>
      <button class="nav-item" data-page="schedules"><span class="nav-icon">&#128336;</span><span class="nav-label">Schedules</span></button>
    </nav>
    <div class="nav-section">Resources</div>
    <nav id="navResources">
      <button class="nav-item" data-page="inventory"><span class="nav-icon">&#9783;</span><span class="nav-label">Inventory</span></button>
      <button class="nav-item" data-page="hosts"><span class="nav-icon">&#128421;</span><span class="nav-label">Hosts</span></button>
      <button class="nav-item" data-page="keys"><span class="nav-icon">&#128273;</span><span class="nav-label">Key Store</span></button>
      <button class="nav-item" data-page="variable-groups"><span class="nav-icon">&#123;x&#125;</span><span class="nav-label">Variable Groups</span></button>
      <button class="nav-item" data-page="runners"><span class="nav-icon">&#9889;</span><span class="nav-label">Runners</span></button>
      <button class="nav-item" data-page="hub"><span class="nav-icon">&#128230;</span><span class="nav-label">Hub</span></button>
      <button class="nav-item" data-page="files"><span class="nav-icon">&#128193;</span><span class="nav-label">Files</span></button>
    </nav>
    <div class="nav-section">Automation</div>
    <nav id="navAutomation">
      <button class="nav-item" data-page="webhooks"><span class="nav-icon">&#128279;</span><span class="nav-label">Webhooks</span></button>
      <button class="nav-item" data-page="event-rules"><span class="nav-icon">&#9889;</span><span class="nav-label">Event Rules</span></button>
      <button class="nav-item" data-page="notifications"><span class="nav-icon">&#128276;</span><span class="nav-label">Notifications</span></button>
      <button class="nav-item" data-page="secret-sources"><span class="nav-icon">&#128272;</span><span class="nav-label">Secret Sources</span></button>
      <button class="nav-item" data-page="integrations"><span class="nav-icon">&#128268;</span><span class="nav-label">Integrations</span></button>
      <button class="nav-item" data-page="node-sources"><span class="nav-icon">&#127760;</span><span class="nav-label">Node Sources</span></button>
      <button class="nav-item" data-page="credential-types"><span class="nav-icon">&#127915;</span><span class="nav-label">Credential Types</span></button>
      <button class="nav-item" data-page="blackouts"><span class="nav-icon">&#127769;</span><span class="nav-label">Blackouts</span></button>
    </nav>
    <div class="nav-section">System</div>
    <nav id="navSystem">
      <button class="nav-item" data-page="audit"><span class="nav-icon">&#128220;</span><span class="nav-label">Audit</span></button>
      <button class="nav-item" data-page="analytics"><span class="nav-icon">&#128202;</span><span class="nav-label">Analytics</span></button>
      <button class="nav-item" data-page="users"><span class="nav-icon">&#128101;</span><span class="nav-label">Users &amp; Roles</span></button>
      <button class="nav-item" data-page="acl"><span class="nav-icon">&#128737;</span><span class="nav-label">ACL</span></button>
      <button class="nav-item" data-page="settings"><span class="nav-icon">&#9881;</span><span class="nav-label">Settings</span></button>
      <button class="nav-item" data-page="api-docs"><span class="nav-icon">&#128214;</span><span class="nav-label">API Docs</span></button>
    </nav>
    <div class="sidebar-foot">
      <span class="dot"></span><span class="foot-text" id="sidebarFoot">connected</span>
    </div>
  </aside>

  <div id="mainWrap">
    <header id="topbar">
      <div>
        <div id="pageTitle">Dashboard</div>
      </div>
      <div id="pageSubtitle"></div>
      <div class="topbar-spacer"></div>
      <div class="project-switcher">
        <label for="projectSelect">Project</label>
        <select id="projectSelect"></select>
        <button class="btn sm" id="newProjectBtn" title="New project">+ New</button>
        <button class="btn sm ghost" id="manageProjectsBtn" title="Manage projects">&#9881;</button>
      </div>
      <button class="btn sm ghost" id="refreshBtn" title="Refresh page">&#8635;</button>
      <div class="user-chip">
        <div class="avatar" id="userAvatar">?</div>
        <div class="u-meta">
          <div class="u-name" id="userName"></div>
          <div class="u-role" id="userRole"></div>
        </div>
        <button class="btn sm" id="logoutBtn">Logout</button>
      </div>
    </header>
    <main id="content">
      <div id="bannerArea"></div>
      <div id="pageBody"><div class="loading"><div class="spinner"></div>Loading&hellip;</div></div>
    </main>
  </div>
</div>

<div id="modalOverlay" class="hidden"></div>
<div id="toasts"></div>

<script>
"use strict";
/* ============================== state ============================== */
var state = {
  user: null,
  csrf: localStorage.getItem("rf_csrf") || "",
  projects: [],
  projectId: localStorage.getItem("rf_project") || "",
  page: "dashboard",
  capabilities: null,
  entities: [],
  entityKind: "",
  runs: [],
  selectedRunId: null,
  logSeq: 0,
  logTimer: null,
  runPollBusy: false,
  files: [],
  currentFile: "",
  auditRows: [],
  openapi: null,
  bannerDismissed: {}
};

var GENERIC_PAGES = {
  "templates":        { kind: "templates",        title: "Templates",        sub: "Runnable task templates",              singular: "Template" },
  "workflows":        { kind: "workflows",        title: "Workflows",        sub: "Multi-step workflow definitions",      singular: "Workflow" },
  "schedules":        { kind: "schedules",        title: "Schedules",        sub: "Cron schedules for templates",         singular: "Schedule" },
  "inventory":        { kind: "inventories",      title: "Inventory",        sub: "Host inventories",                     singular: "Inventory" },
  "hosts":            { kind: "hosts",            title: "Hosts",            sub: "Managed hosts",                        singular: "Host" },
  "keys":             { kind: "keys",             title: "Key Store",        sub: "SSH keys, passwords and secrets",      singular: "Key" },
  "variable-groups":  { kind: "variable-groups",  title: "Variable Groups",  sub: "Shared variable sets",                 singular: "Variable group" },
  "runners":          { kind: "runners",          title: "Runners",          sub: "Execution runners",                    singular: "Runner" },
  "hub":              { kind: "hub-items",        title: "Hub",              sub: "Shared hub items",                     singular: "Hub item" },
  "webhooks":         { kind: "webhooks",         title: "Webhooks",         sub: "Incoming webhook endpoints",           singular: "Webhook" },
  "event-rules":      { kind: "event-rules",      title: "Event Rules",      sub: "React to events automatically",        singular: "Event rule" },
  "notifications":    { kind: "notifications",    title: "Notifications",    sub: "Notification channels",                singular: "Notification" },
  "secret-sources":   { kind: "secret-sources",   title: "Secret Sources",   sub: "External secret backends",             singular: "Secret source" },
  "integrations":     { kind: "integrations",     title: "Integrations",     sub: "External system integrations",         singular: "Integration" },
  "node-sources":     { kind: "node-sources",     title: "Node Sources",     sub: "Dynamic node / host sources",          singular: "Node source" },
  "credential-types": { kind: "credential-types", title: "Credential Types", sub: "Custom credential schemas",            singular: "Credential type" },
  "blackouts":        { kind: "blackouts",        title: "Blackouts",        sub: "Maintenance / blackout windows",       singular: "Blackout" }
};

var PAGE_META = {
  "dashboard":  { title: "Dashboard",     sub: "Overview of runs, runners and approvals" },
  "tasks":      { title: "Tasks",         sub: "Run history and live logs" },
  "files":      { title: "Files",         sub: "Project files" },
  "audit":      { title: "Audit",         sub: "Who did what, and when" },
  "analytics":  { title: "Analytics",     sub: "Run statistics" },
  "users":      { title: "Users & Roles", sub: "Accounts, roles, API tokens and TOTP" },
  "acl":        { title: "ACL",           sub: "Evaluate permissions" },
  "settings":   { title: "Settings",      sub: "Server settings, capabilities and tools" },
  "api-docs":   { title: "API Docs",      sub: "REST API routes from OpenAPI" }
};

var EXAMPLES = {
  "templates":        { type: "ansible", playbook: "site.yml", inventory_id: "", variable_group_id: "", key_id: "", survey: [] },
  "workflows":        { steps: [{ template_id: "", name: "step 1" }], survey: [] },
  "schedules":        { cron: "0 2 * * *", template_id: "", enabled: true, timezone: "UTC" },
  "inventories":      { type: "static", source: "", content: "[all]\nlocalhost ansible_connection=local\n" },
  "hosts":            { address: "", port: 22, groups: [], vars: {} },
  "keys":             { type: "ssh", username: "", private_key: "" },
  "variable-groups":  { vars: { example: "value" } },
  "runners":          { tags: [], max_concurrent: 4, online: false },
  "hub-items":        { version: "1.0.0", description: "", approved: false },
  "webhooks":         { template_id: "", secret: "", enabled: true },
  "event-rules":      { event: "run.failed", action: "notify", enabled: true },
  "notifications":    { type: "webhook", url: "", events: ["run.failed", "run.success"] },
  "secret-sources":   { type: "vault", url: "", path: "" },
  "integrations":     { type: "generic", url: "", enabled: true },
  "node-sources":     { type: "static", source: "" },
  "credential-types": { fields: [{ name: "username", type: "string", required: true }] },
  "blackouts":        { starts_at: "", ends_at: "", reason: "" }
};

/* ============================== helpers ============================== */
function $(sel, root) {
  return (root || document).querySelector(sel);
}
function $all(sel, root) {
  return Array.prototype.slice.call((root || document).querySelectorAll(sel));
}
function esc(v) {
  if (v === null || v === undefined) return "";
  return String(v)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}
function asList(resp) {
  if (Array.isArray(resp)) return resp;
  if (resp && typeof resp === "object") {
    var keys = ["items", "data", "results", "projects", "runs", "users", "roles",
      "tokens", "approvals", "files", "logs", "audit", "entries", "hosts", "entities"];
    for (var i = 0; i < keys.length; i++) {
      if (Array.isArray(resp[keys[i]])) return resp[keys[i]];
    }
    var vals = Object.keys(resp).map(function (k) { return resp[k]; });
    for (var j = 0; j < vals.length; j++) {
      if (Array.isArray(vals[j])) return vals[j];
    }
  }
  return [];
}
function entityData(e) {
  if (!e) return {};
  var d = e.data;
  if (d === null || d === undefined) return {};
  if (typeof d === "string") {
    try { return JSON.parse(d) || {}; } catch (err) { return { value: d }; }
  }
  return d;
}
function fmtTime(v) {
  if (!v) return "-";
  var d = new Date(v);
  if (isNaN(d.getTime())) return String(v);
  return d.toLocaleString(undefined, {
    year: "numeric", month: "short", day: "numeric",
    hour: "2-digit", minute: "2-digit", second: "2-digit"
  });
}
function fmtTimeShort(v) {
  if (!v) return "-";
  var d = new Date(v);
  if (isNaN(d.getTime())) return String(v);
  return d.toLocaleTimeString(undefined, { hour12: false });
}
function fmtDuration(run) {
  var start = run.started_at || run.started || run.created;
  var end = run.finished_at || run.finished || run.ended_at || run.updated;
  if (!start) return "-";
  var ms = new Date(end || Date.now()).getTime() - new Date(start).getTime();
  if (isNaN(ms) || ms < 0) return "-";
  var s = Math.round(ms / 1000);
  if (s < 60) return s + "s";
  var m = Math.floor(s / 60);
  if (m < 60) return m + "m " + (s % 60) + "s";
  return Math.floor(m / 60) + "h " + (m % 60) + "m";
}
function fmtBytes(n) {
  n = Number(n) || 0;
  if (n < 1024) return n + " B";
  if (n < 1024 * 1024) return (n / 1024).toFixed(1) + " KB";
  return (n / 1024 / 1024).toFixed(1) + " MB";
}
function statusClass(status) {
  var s = String(status || "").toLowerCase();
  if (["success", "succeeded", "completed", "complete", "ok", "passed", "approved", "online", "healthy", "active", "enabled"].indexOf(s) >= 0) return "ok";
  if (["failed", "failure", "error", "errored", "rejected", "offline", "unhealthy", "denied"].indexOf(s) >= 0) return "bad";
  if (["running", "in_progress", "in-progress", "executing"].indexOf(s) >= 0) return "info running";
  if (["pending", "queued", "waiting", "waiting_approval", "awaiting_approval", "scheduled", "paused"].indexOf(s) >= 0) return "warn";
  if (["canceled", "cancelled", "stopped", "skipped", "disabled", "passive"].indexOf(s) >= 0) return "";
  return "teal";
}
function pill(status) {
  var label = status === null || status === undefined || status === "" ? "unknown" : String(status);
  return '<span class="pill ' + statusClass(label) + '">' + esc(label.replace(/_/g, " ")) + "</span>";
}
function isTerminal(status) {
  var s = String(status || "").toLowerCase();
  return ["success", "succeeded", "completed", "failed", "error", "canceled", "cancelled", "stopped", "rejected"].indexOf(s) >= 0;
}
function prettyJson(v) {
  try { return JSON.stringify(v, null, 2); } catch (e) { return String(v); }
}
function parseJsonField(text, label) {
  var t = String(text || "").trim();
  if (!t) return {};
  try {
    return JSON.parse(t);
  } catch (e) {
    throw new Error((label || "JSON") + " is not valid JSON: " + e.message);
  }
}
function summarizeData(d) {
  if (!d || typeof d !== "object") return "";
  var parts = [];
  var preferred = ["type", "playbook", "script", "command", "cron", "address", "url",
    "source", "version", "event", "action", "status", "description"];
  preferred.forEach(function (k) {
    if (d[k] !== undefined && d[k] !== null && d[k] !== "" && typeof d[k] !== "object") {
      parts.push(k + ": " + d[k]);
    }
  });
  if (Array.isArray(d.tags) && d.tags.length) parts.push("tags: " + d.tags.join(", "));
  if (d.enabled === false) parts.push("disabled");
  if (d.online === true) parts.push("online");
  if (d.online === false) parts.push("offline");
  return parts.slice(0, 4).join("  ·  ");
}
function toast(msg, kind) {
  var box = $("#toasts");
  var el = document.createElement("div");
  el.className = "toast " + (kind || "info");
  el.innerHTML = "<div>" + esc(msg) + "</div>";
  box.appendChild(el);
  setTimeout(function () {
    if (el.parentNode) el.parentNode.removeChild(el);
  }, kind === "err" ? 7000 : 4200);
}
function toastErr(err) {
  toast(err && err.message ? err.message : String(err), "err");
}

/* ============================== API ============================== */
function api(method, path, body) {
  var opts = { method: method, headers: {}, credentials: "same-origin" };
  if (body !== undefined && body !== null) {
    opts.headers["Content-Type"] = "application/json";
    opts.body = JSON.stringify(body);
  }
  if (method !== "GET" && state.csrf) {
    opts.headers["X-CSRF-Token"] = state.csrf;
  }
  return fetch(path, opts).then(function (resp) {
    return resp.text().then(function (text) {
      var data = null;
      if (text) {
        try { data = JSON.parse(text); } catch (e) { data = text; }
      }
      if (!resp.ok) {
        var msg = "";
        if (data && typeof data === "object") {
          msg = data.error || data.message || data.detail || "";
          if (msg && typeof msg === "object") msg = prettyJson(msg);
        } else if (typeof data === "string" && data) {
          msg = data;
        }
        if (resp.status === 401 && path.indexOf("/api/auth/login") !== 0) {
          showLogin();
        }
        throw new Error(msg || (method + " " + path + " failed (" + resp.status + ")"));
      }
      return data;
    });
  });
}
function pid() {
  return state.projectId;
}
function projectPath(kind) {
  return "/api/projects/" + encodeURIComponent(pid()) + "/" + kind;
}
function requireProject() {
  if (!pid()) {
    throw new Error("No project selected. Create a project first with the + New button.");
  }
}

/* ============================== modal ============================== */
var modalOnSubmit = null;
function openModal(title, bodyHtml, submitLabel, onSubmit, wide) {
  var overlay = $("#modalOverlay");
  overlay.innerHTML =
    '<div class="modal' + (wide ? " wide" : "") + '" role="dialog" aria-modal="true">' +
      '<div class="modal-head"><h2>' + esc(title) + "</h2>" +
      '<button class="btn ghost sm" data-action="close-modal" title="Close">&#10005;</button></div>' +
      '<form id="modalForm"><div class="modal-body">' + bodyHtml + "</div>" +
      '<div class="modal-foot">' +
        '<button type="button" class="btn" data-action="close-modal">Cancel</button>' +
        (submitLabel ? '<button type="submit" class="btn primary" id="modalSubmit">' + esc(submitLabel) + "</button>" : "") +
      "</div></form></div>";
  overlay.classList.remove("hidden");
  modalOnSubmit = onSubmit || null;
  var form = $("#modalForm");
  form.addEventListener("submit", function (ev) {
    ev.preventDefault();
    if (!modalOnSubmit) { closeModal(); return; }
    var btn = $("#modalSubmit");
    if (btn) btn.disabled = true;
    Promise.resolve()
      .then(function () { return modalOnSubmit(form); })
      .then(function () { closeModal(); })
      .catch(function (err) {
        toastErr(err);
        if (btn) btn.disabled = false;
      });
  });
  var first = $("input, select, textarea", form);
  if (first) setTimeout(function () { first.focus(); }, 30);
}
function closeModal() {
  var overlay = $("#modalOverlay");
  overlay.classList.add("hidden");
  overlay.innerHTML = "";
  modalOnSubmit = null;
}
function confirmModal(title, message, confirmLabel, onConfirm) {
  openModal(title,
    '<p style="margin:4px 0">' + esc(message) + "</p>",
    confirmLabel || "Confirm",
    function () { return onConfirm(); });
  var btn = $("#modalSubmit");
  if (btn) btn.className = "btn danger";
}
function fieldVal(form, name) {
  var el = form.elements[name];
  return el ? el.value : "";
}

/* ============================== auth / boot ============================== */
function showLogin() {
  stopLogPolling();
  $("#appView").classList.add("hidden");
  $("#loginView").classList.remove("hidden");
}
function showApp() {
  $("#loginView").classList.add("hidden");
  $("#appView").classList.remove("hidden");
  var u = state.user || {};
  $("#userName").textContent = u.username || "";
  $("#userRole").textContent = u.role || (Array.isArray(u.permissions) ? u.permissions.join(", ") : "");
  $("#userAvatar").textContent = String(u.username || "?").charAt(0).toUpperCase();
  renderBanners();
}
function renderBanners() {
  var area = $("#bannerArea");
  var html = "";
  var u = state.user || {};
  if (u.must_change_password && !state.bannerDismissed.pw) {
    html += '<div class="banner danger"><div><strong>Default admin password.</strong> ' +
      "This account still uses the default password (must_change_password). Change it now under Users &amp; Roles, " +
      "and enable TOTP.</div>" +
      '<button class="banner-x" data-action="dismiss-banner" data-id="pw" title="Dismiss">&#10005;</button></div>';
  }
  var cap = state.capabilities || {};
  var warn = cap.local_execution_warning;
  if (warn && !state.bannerDismissed.local) {
    var text = typeof warn === "string" ? warn :
      "Dev mode: tasks execute locally on the RunForge server. Do not use this for production workloads.";
    html += '<div class="banner warn"><div><strong>Local execution warning.</strong> ' + esc(text) + "</div>" +
      '<button class="banner-x" data-action="dismiss-banner" data-id="local" title="Dismiss">&#10005;</button></div>';
  }
  var proj = currentProject();
  if (proj && entityData(proj).passive && !state.bannerDismissed.passive) {
    html += '<div class="banner info"><div><strong>Passive project.</strong> ' +
      esc(proj.name) + " is marked passive; schedules and triggers may not fire.</div>" +
      '<button class="banner-x" data-action="dismiss-banner" data-id="passive" title="Dismiss">&#10005;</button></div>';
  }
  area.innerHTML = html;
}
function currentProject() {
  for (var i = 0; i < state.projects.length; i++) {
    if (String(state.projects[i].id) === String(state.projectId)) return state.projects[i];
  }
  return null;
}
function loadCapabilities() {
  return api("GET", "/api/capabilities").then(function (cap) {
    state.capabilities = cap || {};
    var foot = $("#sidebarFoot");
    if (foot) {
      var v = (cap && (cap.version || cap.name)) || "connected";
      foot.textContent = String(v);
    }
    renderBanners();
  }).catch(function () { /* capabilities are best-effort */ });
}
function loadProjects() {
  return api("GET", "/api/projects").then(function (resp) {
    state.projects = asList(resp);
    var sel = $("#projectSelect");
    if (!state.projects.length) {
      sel.innerHTML = '<option value="">(no projects)</option>';
      state.projectId = "";
      localStorage.removeItem("rf_project");
      renderBanners();
      return;
    }
    var found = state.projects.some(function (p) { return String(p.id) === String(state.projectId); });
    if (!found) state.projectId = String(state.projects[0].id);
    localStorage.setItem("rf_project", state.projectId);
    sel.innerHTML = state.projects.map(function (p) {
      var d = entityData(p);
      var label = p.name + (d.passive ? " (passive)" : "");
      return '<option value="' + esc(p.id) + '"' +
        (String(p.id) === String(state.projectId) ? " selected" : "") + ">" + esc(label) + "</option>";
    }).join("");
    renderBanners();
  });
}
function afterLogin() {
  showApp();
  return loadProjects()
    .then(loadCapabilities)
    .then(function () { return navigate(state.page || "dashboard"); })
    .catch(toastErr);
}
function boot() {
  api("GET", "/api/auth/me").then(function (resp) {
    if (resp && resp.user) {
      state.user = resp.user;
      if (resp.csrf_token) {
        state.csrf = resp.csrf_token;
        localStorage.setItem("rf_csrf", state.csrf);
      }
      return afterLogin();
    }
    showLogin();
  }).catch(function () {
    showLogin();
  });
}

/* ============================== navigation ============================== */
function pageMeta(page) {
  if (GENERIC_PAGES[page]) {
    return { title: GENERIC_PAGES[page].title, sub: GENERIC_PAGES[page].sub };
  }
  return PAGE_META[page] || { title: page, sub: "" };
}
function setLoading() {
  $("#pageBody").innerHTML = '<div class="loading"><div class="spinner"></div>Loading&hellip;</div>';
}
function navigate(page) {
  stopLogPolling();
  if (page !== "tasks") state.selectedRunId = null;
  state.page = page;
  $all(".nav-item").forEach(function (b) {
    b.classList.toggle("active", b.getAttribute("data-page") === page);
  });
  var meta = pageMeta(page);
  $("#pageTitle").textContent = meta.title;
  $("#pageSubtitle").textContent = meta.sub || "";
  renderBanners();
  setLoading();
  var p;
  try {
    if (GENERIC_PAGES[page]) p = renderGenericPage(page);
    else if (page === "dashboard") p = renderDashboard();
    else if (page === "tasks") p = renderTasks();
    else if (page === "files") p = renderFiles();
    else if (page === "audit") p = renderAudit();
    else if (page === "analytics") p = renderAnalytics();
    else if (page === "users") p = renderUsers();
    else if (page === "acl") p = renderAcl();
    else if (page === "settings") p = renderSettings();
    else if (page === "api-docs") p = renderApiDocs();
    else p = Promise.resolve();
  } catch (err) {
    p = Promise.reject(err);
  }
  return Promise.resolve(p).catch(function (err) {
    toastErr(err);
    $("#pageBody").innerHTML =
      '<div class="card"><div class="empty"><div class="empty-icon">&#9888;</div>' +
      "<h3>Could not load this page</h3><p>" + esc(err.message || err) + "</p>" +
      '<button class="btn primary" data-action="refresh">Retry</button></div></div>';
  });
}
function refreshPage() {
  return navigate(state.page);
}
function emptyState(title, text, actionHtml) {
  return '<div class="empty"><div class="empty-icon">&#9636;</div><h3>' + esc(title) + "</h3>" +
    "<p>" + esc(text) + "</p>" + (actionHtml || "") + "</div>";
}
function noProjectHtml() {
  return '<div class="card">' + emptyState("No project yet",
    "Create your first project to add templates, inventories, schedules and more.",
    '<button class="btn primary" data-action="new-project">+ New project</button>') + "</div>";
}

/* ============================== chart ============================== */
var CHART_COLORS = ["#00bfa6", "#2563eb", "#e0a100", "#d64545", "#7c5cd6", "#68798a", "#178a50", "#e06ba8"];
function barChartSvg(series, height) {
  /* series: [{label, value}] */
  height = height || 190;
  if (!series.length) {
    return '<div class="empty" style="padding:26px"><p>No data yet.</p></div>';
  }
  var max = 0;
  series.forEach(function (s) { if (s.value > max) max = s.value; });
  if (max <= 0) max = 1;
  var w = 720;
  var padL = 34, padR = 10, padT = 18, padB = 34;
  var plotW = w - padL - padR;
  var plotH = height - padT - padB;
  var slot = plotW / series.length;
  var barW = Math.min(64, slot * 0.62);
  var out = '<svg viewBox="0 0 ' + w + " " + height + '" role="img" aria-label="Bar chart">';
  for (var g = 0; g <= 4; g++) {
    var gy = padT + plotH - (plotH * g / 4);
    var gv = Math.round(max * g / 4);
    out += '<line x1="' + padL + '" y1="' + gy + '" x2="' + (w - padR) + '" y2="' + gy +
      '" stroke="#e3eaf0" stroke-width="1"/>';
    out += '<text x="' + (padL - 6) + '" y="' + (gy + 4) + '" text-anchor="end" font-size="11" fill="#93a5b5">' + gv + "</text>";
  }
  series.forEach(function (s, i) {
    var bh = Math.max(2, plotH * (s.value / max));
    var x = padL + slot * i + (slot - barW) / 2;
    var y = padT + plotH - bh;
    var color = s.color || CHART_COLORS[i % CHART_COLORS.length];
    out += '<rect x="' + x.toFixed(1) + '" y="' + y.toFixed(1) + '" width="' + barW.toFixed(1) +
      '" height="' + bh.toFixed(1) + '" rx="4" fill="' + color + '"><title>' +
      esc(s.label) + ": " + esc(s.value) + "</title></rect>";
    out += '<text x="' + (x + barW / 2).toFixed(1) + '" y="' + (y - 5) +
      '" text-anchor="middle" font-size="12" font-weight="700" fill="#1f2b36">' + esc(s.value) + "</text>";
    var label = String(s.label);
    if (label.length > 14) label = label.slice(0, 13) + "…";
    out += '<text x="' + (x + barW / 2).toFixed(1) + '" y="' + (height - 12) +
      '" text-anchor="middle" font-size="11.5" fill="#68798a">' + esc(label) + "</text>";
  });
  out += "</svg>";
  return out;
}
function runsByStatus(runs) {
  var counts = {};
  var order = [];
  runs.forEach(function (r) {
    var s = String(r.status || "unknown");
    if (!(s in counts)) { counts[s] = 0; order.push(s); }
    counts[s]++;
  });
  var preferred = ["success", "completed", "running", "pending", "queued", "waiting_approval", "failed", "error", "canceled", "cancelled"];
  order.sort(function (a, b) {
    var ia = preferred.indexOf(a.toLowerCase());
    var ib = preferred.indexOf(b.toLowerCase());
    if (ia < 0) ia = 99;
    if (ib < 0) ib = 99;
    return ia - ib;
  });
  var colorFor = function (s) {
    var c = statusClass(s);
    if (c.indexOf("ok") === 0) return "#178a50";
    if (c.indexOf("bad") === 0) return "#d64545";
    if (c.indexOf("warn") === 0) return "#e0a100";
    if (c.indexOf("info") === 0) return "#2563eb";
    return "#00bfa6";
  };
  return order.map(function (s) {
    return { label: s.replace(/_/g, " "), value: counts[s], color: colorFor(s) };
  });
}
function analyticsSeries(analytics, runs) {
  if (analytics && typeof analytics === "object") {
    var candidates = [analytics.runs_by_status, analytics.by_status, analytics.status_counts,
      analytics.runsByStatus, analytics.per_status];
    for (var i = 0; i < candidates.length; i++) {
      var c = candidates[i];
      if (c && typeof c === "object" && !Array.isArray(c) && Object.keys(c).length) {
        return Object.keys(c).map(function (k, idx) {
          return { label: k.replace(/_/g, " "), value: Number(c[k]) || 0, color: CHART_COLORS[idx % CHART_COLORS.length] };
        });
      }
      if (Array.isArray(c) && c.length) {
        return c.map(function (row, idx) {
          return {
            label: String(row.status || row.label || row.name || ("item " + (idx + 1))),
            value: Number(row.count !== undefined ? row.count : row.value) || 0,
            color: CHART_COLORS[idx % CHART_COLORS.length]
          };
        });
      }
    }
    var daily = analytics.runs_per_day || analytics.per_day || analytics.daily || analytics.by_day;
    if (Array.isArray(daily) && daily.length) {
      return daily.slice(-14).map(function (row) {
        if (row && typeof row === "object") {
          return {
            label: String(row.day || row.date || row.label || ""),
            value: Number(row.count !== undefined ? row.count : (row.runs !== undefined ? row.runs : row.value)) || 0,
            color: "#00bfa6"
          };
        }
        return { label: "", value: Number(row) || 0, color: "#00bfa6" };
      });
    }
  }
  return runsByStatus(runs || []);
}

/* ============================== dashboard ============================== */
function runRowHtml(run, showProject) {
  var name = run.template_name || run.workflow_name || run.name ||
    (run.template_id ? "Template #" + run.template_id :
     run.workflow_id ? "Workflow #" + run.workflow_id : "Run #" + run.id);
  var sub = [];
  if (run.id !== undefined) sub.push("#" + run.id);
  if (run.trigger) sub.push(String(run.trigger));
  if (run.actor || run.username || run.created_by) sub.push("by " + (run.actor || run.username || run.created_by));
  if (showProject && run.project_id !== undefined) sub.push("project " + run.project_id);
  return '<tr class="clickable" data-action="open-run" data-id="' + esc(run.id) + '">' +
    '<td><div class="cell-name">' + esc(name) + '</div><div class="cell-sub">' + esc(sub.join(" · ")) + "</div></td>" +
    "<td>" + pill(run.status) + "</td>" +
    '<td class="nowrap muted">' + esc(fmtTime(run.created || run.started_at)) + "</td>" +
    '<td class="nowrap muted">' + esc(fmtDuration(run)) + "</td>" +
    '<td class="right"><button class="btn sm" data-action="open-run" data-id="' + esc(run.id) + '">Logs</button></td></tr>';
}
function runsTableHtml(runs, showProject) {
  if (!runs.length) {
    return emptyState("No runs yet", "Run a template or workflow and it will show up here.",
      '<button class="btn primary" data-action="goto" data-id="templates">Go to Templates</button>');
  }
  return '<table class="tbl"><thead><tr><th>Run</th><th>Status</th><th>Started</th><th>Duration</th><th></th></tr></thead><tbody>' +
    runs.map(function (r) { return runRowHtml(r, showProject); }).join("") + "</tbody></table>";
}
function approvalsHtml(approvals) {
  var pending = approvals.filter(function (a) {
    var s = String(a.status || a.decision || "pending").toLowerCase();
    return s === "pending" || s === "waiting" || s === "";
  });
  if (!pending.length) {
    return '<div class="card-body muted">No pending approvals. &#10003;</div>';
  }
  return pending.map(function (a) {
    var title = a.title || a.name || a.template_name ||
      (a.run_id ? "Run #" + a.run_id : "Approval #" + a.id);
    var sub = [];
    if (a.requested_by || a.actor || a.username) sub.push("requested by " + (a.requested_by || a.actor || a.username));
    if (a.created) sub.push(fmtTime(a.created));
    if (a.reason || a.message) sub.push(String(a.reason || a.message));
    return '<div class="approval-item"><div class="a-main">' +
      '<div class="cell-name">' + esc(title) + "</div>" +
      '<div class="cell-sub">' + esc(sub.join(" · ")) + "</div></div>" +
      '<button class="btn sm primary" data-action="approve" data-id="' + esc(a.id) + '">Approve</button>' +
      '<button class="btn sm danger" data-action="reject" data-id="' + esc(a.id) + '">Reject</button></div>';
  }).join("");
}
function renderDashboard() {
  if (!pid()) {
    $("#pageBody").innerHTML = noProjectHtml();
    return Promise.resolve();
  }
  var q = "?project_id=" + encodeURIComponent(pid());
  return Promise.allSettled([
    api("GET", "/api/runs" + q),
    api("GET", projectPath("templates")),
    api("GET", projectPath("runners")),
    api("GET", projectPath("hosts")),
    api("GET", "/api/approvals"),
    api("GET", "/api/analytics")
  ]).then(function (res) {
    var runs = res[0].status === "fulfilled" ? asList(res[0].value) : [];
    var templates = res[1].status === "fulfilled" ? asList(res[1].value) : [];
    var runners = res[2].status === "fulfilled" ? asList(res[2].value) : [];
    var hosts = res[3].status === "fulfilled" ? asList(res[3].value) : [];
    var approvals = res[4].status === "fulfilled" ? asList(res[4].value) : [];
    var analytics = res[5].status === "fulfilled" ? res[5].value : null;
    state.runs = runs;
    var byStatus = {};
    runs.forEach(function (r) {
      var s = String(r.status || "unknown").toLowerCase();
      byStatus[s] = (byStatus[s] || 0) + 1;
    });
    var running = (byStatus.running || 0) + (byStatus.in_progress || 0);
    var failed = (byStatus.failed || 0) + (byStatus.error || 0);
    var succeeded = (byStatus.success || 0) + (byStatus.succeeded || 0) + (byStatus.completed || 0);
    var finished = succeeded + failed;
    var rate = finished ? Math.round(100 * succeeded / finished) + "%" : "-";
    var runnersOnline = runners.filter(function (r) {
      var d = entityData(r);
      return d.online === true || String(d.status || r.status || "").toLowerCase() === "online";
    }).length;
    var pendingApprovals = approvals.filter(function (a) {
      return String(a.status || "pending").toLowerCase() === "pending";
    }).length;
    var recent = runs.slice().sort(function (a, b) {
      return String(b.created || b.id).localeCompare(String(a.created || a.id));
    }).slice(0, 10);
    var series = analyticsSeries(analytics, runs);

    var html = "";
    html += '<div class="grid stats">';
    html += statCard("", "Total runs", runs.length, "in this project");
    html += statCard("blue", "Running now", running, pendingApprovals + " awaiting approval");
    html += statCard("", "Success rate", rate, succeeded + " succeeded · " + failed + " failed");
    html += statCard(failed ? "red" : "", "Failed runs", failed, "needs attention");
    html += statCard("", "Templates", templates.length, "ready to run");
    html += statCard(runners.length && !runnersOnline ? "amber" : "", "Runners online",
      runnersOnline + " / " + runners.length, "execution capacity");
    html += statCard("", "Hosts", hosts.length, "managed hosts");
    html += "</div>";

    html += '<div class="grid dash"><div>';
    html += '<div class="card"><div class="card-head"><h2>Runs by status</h2><div class="spacer"></div>' +
      '<button class="btn sm" data-action="goto" data-id="analytics">Analytics</button></div>' +
      '<div class="card-body chart-wrap">' + barChartSvg(series) + "</div></div>";
    html += '<div class="card"><div class="card-head"><h2>Recent runs</h2><div class="spacer"></div>' +
      '<button class="btn sm" data-action="goto" data-id="tasks">All tasks</button></div>' +
      '<div class="card-body flush">' + runsTableHtml(recent) + "</div></div>";
    html += "</div><div>";
    html += '<div class="card"><div class="card-head"><h2>Approvals</h2>' +
      (pendingApprovals ? '<span class="pill warn">' + pendingApprovals + " pending</span>" : "") +
      '</div><div class="card-body flush">' + approvalsHtml(approvals) + "</div></div>";
    html += '<div class="card"><div class="card-head"><h2>Quick actions</h2></div><div class="card-body">' +
      '<div style="display:flex;flex-direction:column;gap:8px">' +
      '<button class="btn primary" data-action="goto" data-id="templates">&#9654; Run a template</button>' +
      '<button class="btn" data-action="goto" data-id="workflows">Run a workflow</button>' +
      '<button class="btn" data-action="goto" data-id="schedules">Manage schedules</button>' +
      '<button class="btn" data-action="goto" data-id="audit">View audit log</button>' +
      "</div></div></div>";
    var proj = currentProject();
    if (proj) {
      var pd = entityData(proj);
      html += '<div class="card"><div class="card-head"><h2>Project</h2></div><div class="card-body">' +
        '<div class="kv"><div><div class="k">Name</div><div class="v">' + esc(proj.name) + "</div></div>" +
        '<div><div class="k">ID</div><div class="v">' + esc(proj.id) + "</div></div>" +
        '<div><div class="k">Passive</div><div class="v">' + (pd.passive ? "yes" : "no") + "</div></div>" +
        '<div><div class="k">Created</div><div class="v">' + esc(fmtTime(proj.created)) + "</div></div></div>" +
        (pd.description ? '<p class="muted" style="margin-bottom:0">' + esc(pd.description) + "</p>" : "") +
        "</div></div>";
    }
    html += "</div></div>";
    $("#pageBody").innerHTML = html;
  });
}
function statCard(cls, label, value, sub) {
  return '<div class="stat-card ' + cls + '"><div class="stat-label">' + esc(label) + "</div>" +
    '<div class="stat-value">' + esc(value) + '</div><div class="stat-sub">' + esc(sub) + "</div></div>";
}

/* ============================== generic CRUD ============================== */
function extraActionsHtml(kind, e) {
  var id = esc(e.id);
  var out = "";
  if (kind === "templates" || kind === "workflows") {
    out += '<button class="btn sm primary" data-action="run-entity" data-kind="' + kind + '" data-id="' + id + '">&#9654; Run</button>';
  }
  if (kind === "schedules") {
    out += '<button class="btn sm primary" data-action="entity-action" data-kind="' + kind + '" data-op="run-now" data-id="' + id + '">Run now</button>';
  }
  if (kind === "inventories" || kind === "secret-sources") {
    out += '<button class="btn sm" data-action="entity-action" data-kind="' + kind + '" data-op="sync" data-id="' + id + '">Sync</button>';
  }
  if (kind === "hosts") {
    out += '<button class="btn sm" data-action="entity-action" data-kind="' + kind + '" data-op="health-check" data-id="' + id + '">Health check</button>';
  }
  if (kind === "hub-items") {
    out += '<button class="btn sm" data-action="entity-action" data-kind="' + kind + '" data-op="approve" data-id="' + id + '">Approve</button>';
    out += '<button class="btn sm" data-action="entity-verify" data-kind="' + kind + '" data-id="' + id + '">Verify</button>';
  }
  return out;
}
function entityStatusHtml(kind, e) {
  var d = entityData(e);
  if (d.status) return pill(d.status);
  if (kind === "runners") return pill(d.online ? "online" : "offline");
  if (d.enabled === false) return pill("disabled");
  if (d.enabled === true) return pill("enabled");
  if (kind === "hub-items") return pill(d.approved ? "approved" : "pending");
  if (d.type) return '<span class="tag teal">' + esc(d.type) + "</span>";
  return '<span class="faint">-</span>';
}
function renderGenericPage(page) {
  var cfg = GENERIC_PAGES[page];
  if (!pid()) {
    $("#pageBody").innerHTML = noProjectHtml();
    return Promise.resolve();
  }
  state.entityKind = cfg.kind;
  return api("GET", projectPath(cfg.kind)).then(function (resp) {
    state.entities = asList(resp);
    drawGenericPage(page, "");
  });
}
function drawGenericPage(page, filter) {
  var cfg = GENERIC_PAGES[page];
  var rows = state.entities.filter(function (e) {
    if (!filter) return true;
    var hay = (e.name + " " + summarizeData(entityData(e)) + " " + e.id).toLowerCase();
    return hay.indexOf(filter.toLowerCase()) >= 0;
  });
  var html = "";
  html += '<div class="toolbar">' +
    '<input type="search" id="entitySearch" placeholder="Search ' + esc(cfg.title.toLowerCase()) + '…" value="' + esc(filter) + '">' +
    '<span class="muted small">' + rows.length + " of " + state.entities.length + "</span>" +
    '<div class="spacer"></div>' +
    '<button class="btn" data-action="refresh">&#8635; Refresh</button>' +
    '<button class="btn primary" data-action="new-entity" data-kind="' + cfg.kind + '">+ New ' + esc(cfg.singular.toLowerCase()) + "</button></div>";
  html += '<div class="card"><div class="card-body flush">';
  if (!rows.length) {
    html += emptyState("No " + cfg.title.toLowerCase() + (filter ? " match your search" : " yet"),
      filter ? "Try a different search term." : "Create the first " + cfg.singular.toLowerCase() + " in this project.",
      filter ? "" : '<button class="btn primary" data-action="new-entity" data-kind="' + cfg.kind + '">+ New ' + esc(cfg.singular.toLowerCase()) + "</button>");
  } else {
    html += '<table class="tbl"><thead><tr><th>Name</th><th>Status / type</th><th>Details</th><th>Updated</th><th></th></tr></thead><tbody>';
    rows.forEach(function (e) {
      var d = entityData(e);
      html += "<tr>" +
        '<td><div class="cell-name">' + esc(e.name || ("#" + e.id)) + '</div><div class="cell-sub">#' + esc(e.id) + "</div></td>" +
        "<td>" + entityStatusHtml(cfg.kind, e) + "</td>" +
        '<td class="muted truncate" title="' + esc(summarizeData(d)) + '">' + esc(summarizeData(d) || "-") + "</td>" +
        '<td class="nowrap muted">' + esc(fmtTime(e.updated || e.created)) + "</td>" +
        '<td><div class="row-actions">' + extraActionsHtml(cfg.kind, e) +
        '<button class="btn sm" data-action="edit-entity" data-kind="' + cfg.kind + '" data-id="' + esc(e.id) + '">Edit</button>' +
        '<button class="btn sm danger" data-action="delete-entity" data-kind="' + cfg.kind + '" data-id="' + esc(e.id) + '">Delete</button>' +
        "</div></td></tr>";
    });
    html += "</tbody></table>";
  }
  html += "</div></div>";
  $("#pageBody").innerHTML = html;
  var search = $("#entitySearch");
  if (search) {
    search.addEventListener("input", function () {
      var v = search.value;
      drawGenericPage(page, v);
      var again = $("#entitySearch");
      if (again) {
        again.focus();
        again.setSelectionRange(v.length, v.length);
      }
    });
  }
}
function findEntity(id) {
  for (var i = 0; i < state.entities.length; i++) {
    if (String(state.entities[i].id) === String(id)) return state.entities[i];
  }
  return null;
}
function templateFieldsHtml(d) {
  var types = ["ansible", "terraform", "tofu", "shell", "python", "powershell", "steps", "adhoc"];
  var cur = d.type || "ansible";
  var opts = types.map(function (t) {
    return '<option value="' + t + '"' + (t === cur ? " selected" : "") + ">" + t + "</option>";
  }).join("");
  return '<div class="form-grid">' +
    '<div class="field"><label>Type</label><select name="tpl_type">' + opts + "</select></div>" +
    '<div class="field"><label>Inventory ID</label><input type="text" name="tpl_inventory_id" value="' + esc(d.inventory_id || "") + '" placeholder="optional"></div>' +
    '<div class="field"><label>Playbook</label><input type="text" name="tpl_playbook" value="' + esc(d.playbook || "") + '" placeholder="site.yml"></div>' +
    '<div class="field"><label>Script</label><input type="text" name="tpl_script" value="' + esc(d.script || "") + '" placeholder="deploy.py / deploy.sh"></div>' +
    '<div class="field"><label>Variable group ID</label><input type="text" name="tpl_variable_group_id" value="' + esc(d.variable_group_id || "") + '" placeholder="optional"></div>' +
    '<div class="field"><label>Key ID</label><input type="text" name="tpl_key_id" value="' + esc(d.key_id || "") + '" placeholder="optional"></div>' +
    "</div>" +
    '<div class="field"><label>Command</label><input type="text" name="tpl_command" value="' + esc(d.command || "") + '" placeholder="shell / adhoc command">' +
    '<div class="hint">Friendly fields are merged into the JSON data below on save. ' +
    "Add a <span class=\"mono\">survey</span> array in JSON to prompt for inputs at run time.</div></div>";
}
function mergeTemplateFields(form, data) {
  var map = {
    tpl_type: "type",
    tpl_playbook: "playbook",
    tpl_script: "script",
    tpl_command: "command",
    tpl_inventory_id: "inventory_id",
    tpl_variable_group_id: "variable_group_id",
    tpl_key_id: "key_id"
  };
  Object.keys(map).forEach(function (field) {
    var v = fieldVal(form, field).trim();
    if (v) data[map[field]] = v;
    else if (map[field] !== "type") delete data[map[field]];
  });
  return data;
}
function openEntityModal(kind, entity) {
  var cfg = null;
  Object.keys(GENERIC_PAGES).forEach(function (p) {
    if (GENERIC_PAGES[p].kind === kind) cfg = GENERIC_PAGES[p];
  });
  var singular = cfg ? cfg.singular : kind;
  var isNew = !entity;
  var d = entity ? entityData(entity) : (EXAMPLES[kind] || {});
  var body = "";
  body += '<div class="field"><label>Name</label>' +
    '<input type="text" name="name" required value="' + esc(entity ? entity.name : "") + '" placeholder="' + esc(singular) + ' name"></div>';
  if (kind === "templates") body += templateFieldsHtml(d);
  body += '<div class="field"><label>Data (JSON)</label>' +
    '<textarea name="data" class="code" rows="13" spellcheck="false">' + esc(prettyJson(d)) + "</textarea>" +
    '<div class="hint">Stored as the entity <span class="mono">data</span> object. Secret values are write-only via the API.</div></div>';
  openModal((isNew ? "New " : "Edit ") + singular.toLowerCase(), body,
    isNew ? "Create" : "Save changes",
    function (form) {
      requireProject();
      var name = fieldVal(form, "name").trim();
      if (!name) throw new Error("Name is required.");
      var data = parseJsonField(fieldVal(form, "data"), "Data");
      if (kind === "templates") data = mergeTemplateFields(form, data);
      var payload = { name: name, data: data };
      var req = isNew
        ? api("POST", projectPath(kind), payload)
        : api("PUT", projectPath(kind) + "/" + encodeURIComponent(entity.id), payload);
      return req.then(function () {
        toast((isNew ? "Created " : "Saved ") + name, "ok");
        return refreshPage();
      });
    }, true);
}
function deleteEntity(kind, id) {
  var e = findEntity(id);
  var name = e ? e.name : ("#" + id);
  confirmModal("Delete " + name + "?",
    "This permanently deletes \"" + name + "\" from this project. This cannot be undone.",
    "Delete",
    function () {
      return api("DELETE", projectPath(kind) + "/" + encodeURIComponent(id)).then(function () {
        toast("Deleted " + name, "ok");
        return refreshPage();
      });
    });
}
function entityAction(kind, id, op) {
  var e = findEntity(id);
  var name = e ? e.name : ("#" + id);
  return api("POST", projectPath(kind) + "/" + encodeURIComponent(id) + "/" + op, {})
    .then(function (resp) {
      toast(op + " started for " + name, "ok");
      if (resp && (resp.id !== undefined) && (op === "run-now")) {
        return openRun(resp.id);
      }
      if (resp && typeof resp === "object" && Object.keys(resp).length) {
        showJsonModal(op + " — " + name, resp);
      }
      return refreshPage();
    })
    .catch(toastErr);
}
function showJsonModal(title, value) {
  openModal(title, '<pre class="json">' + esc(prettyJson(value)) + "</pre>", "Close", null, true);
}

/* ============================== run dialog (survey) ============================== */
function surveyFieldHtml(field, idx) {
  var name = field.name || ("input_" + idx);
  var label = field.label || field.title || name;
  var type = String(field.type || "text").toLowerCase();
  var required = field.required ? " required" : "";
  var def = field.default !== undefined && field.default !== null ? field.default : "";
  var html = '<div class="field"><label>' + esc(label) +
    (field.required ? ' <span style="color:var(--danger)">*</span>' : "") + "</label>";
  if (type === "select" || type === "choice" || (Array.isArray(field.choices) && field.choices.length)) {
    html += '<select name="survey_' + idx + '"' + required + ">";
    if (!field.required) html += '<option value=""></option>';
    (field.choices || []).forEach(function (c) {
      var v = (c && typeof c === "object") ? (c.value !== undefined ? c.value : c.name) : c;
      var lab = (c && typeof c === "object") ? (c.label || c.name || v) : c;
      html += '<option value="' + esc(v) + '"' + (String(v) === String(def) ? " selected" : "") + ">" + esc(lab) + "</option>";
    });
    html += "</select>";
  } else if (type === "boolean" || type === "checkbox" || type === "bool") {
    html += '<label class="checkline"><input type="checkbox" name="survey_' + idx + '"' +
      (def === true || def === "true" ? " checked" : "") + "> " + esc(field.description || "Enabled") + "</label>";
  } else if (type === "textarea" || type === "multiline") {
    html += '<textarea name="survey_' + idx + '" rows="4"' + required + ">" + esc(def) + "</textarea>";
  } else if (type === "number" || type === "integer" || type === "int") {
    html += '<input type="number" name="survey_' + idx + '" value="' + esc(def) + '"' + required + ">";
  } else if (type === "password" || type === "secret") {
    html += '<input type="password" name="survey_' + idx + '" value="' + esc(def) + '"' + required + ' autocomplete="off">';
  } else {
    html += '<input type="text" name="survey_' + idx + '" value="' + esc(def) + '"' + required + ">";
  }
  if (field.description && type !== "boolean" && type !== "checkbox") {
    html += '<div class="hint">' + esc(field.description) + "</div>";
  }
  html += "</div>";
  return html;
}
function collectSurvey(form, survey) {
  var inputs = {};
  survey.forEach(function (field, idx) {
    var name = field.name || ("input_" + idx);
    var el = form.elements["survey_" + idx];
    if (!el) return;
    var type = String(field.type || "text").toLowerCase();
    if (type === "boolean" || type === "checkbox" || type === "bool") {
      inputs[name] = !!el.checked;
    } else if (type === "number" || type === "integer" || type === "int") {
      inputs[name] = el.value === "" ? null : Number(el.value);
    } else {
      inputs[name] = el.value;
    }
    if (field.required && (inputs[name] === "" || inputs[name] === null || inputs[name] === undefined)) {
      throw new Error("\"" + (field.label || name) + "\" is required.");
    }
  });
  return inputs;
}
function openRunDialog(kind, id) {
  var e = findEntity(id);
  var name = e ? e.name : ("#" + id);
  var d = e ? entityData(e) : {};
  var survey = Array.isArray(d.survey) ? d.survey : null;
  var body = "";
  if (d.type || d.playbook || d.script || d.command) {
    body += '<p class="muted" style="margin-top:0">' + esc(summarizeData(d)) + "</p>";
  }
  if (survey && survey.length) {
    body += survey.map(surveyFieldHtml).join("");
  } else {
    body += '<div class="field"><label>Inputs (JSON)</label>' +
      '<textarea name="inputs" class="code" rows="7" spellcheck="false">{}</textarea>' +
      '<div class="hint">Extra variables passed to this run. Leave as {} for none.</div></div>';
  }
  openModal("Run " + name, body, "▶ Run", function (form) {
    requireProject();
    var inputs = (survey && survey.length)
      ? collectSurvey(form, survey)
      : parseJsonField(fieldVal(form, "inputs"), "Inputs");
    var path = projectPath(kind) + "/" + encodeURIComponent(id) + "/run";
    return api("POST", path, { inputs: inputs }).then(function (run) {
      toast("Run started: " + name, "ok");
      if (run && run.id !== undefined) return openRun(run.id);
      state.page = "tasks";
      return navigate("tasks");
    });
  });
}

/* ============================== projects ============================== */
function openProjectModal(project) {
  var isNew = !project;
  var d = project ? entityData(project) : {};
  var body =
    '<div class="field"><label>Name</label><input type="text" name="name" required value="' +
      esc(project ? project.name : "") + '" placeholder="Project name"></div>' +
    '<div class="field"><label>Description</label><textarea name="description" rows="3">' +
      esc(d.description || "") + "</textarea></div>" +
    '<div class="field"><label class="checkline"><input type="checkbox" name="passive"' +
      (d.passive ? " checked" : "") + "> Passive (schedules/triggers do not fire)</label></div>";
  openModal(isNew ? "New project" : "Edit project", body, isNew ? "Create project" : "Save changes",
    function (form) {
      var name = fieldVal(form, "name").trim();
      if (!name) throw new Error("Name is required.");
      var payload = {
        name: name,
        data: {
          description: fieldVal(form, "description").trim(),
          passive: !!form.elements.passive.checked
        }
      };
      var req = isNew
        ? api("POST", "/api/projects", payload)
        : api("PUT", "/api/projects/" + encodeURIComponent(project.id), payload);
      return req.then(function (resp) {
        toast((isNew ? "Created project " : "Saved project ") + name, "ok");
        if (isNew && resp && resp.id !== undefined) {
          state.projectId = String(resp.id);
          localStorage.setItem("rf_project", state.projectId);
        }
        return loadProjects().then(refreshPage);
      });
    });
}
function openManageProjects() {
  var rows = state.projects.map(function (p) {
    var d = entityData(p);
    return "<tr><td><div class=\"cell-name\">" + esc(p.name) + '</div><div class="cell-sub">#' + esc(p.id) +
      (String(p.id) === String(state.projectId) ? " · current" : "") + "</div></td>" +
      "<td>" + (d.passive ? pill("passive") : pill("active")) + "</td>" +
      '<td class="muted truncate">' + esc(d.description || "-") + "</td>" +
      '<td><div class="row-actions">' +
      '<button class="btn sm" data-action="switch-project" data-id="' + esc(p.id) + '">Open</button>' +
      '<button class="btn sm" data-action="edit-project" data-id="' + esc(p.id) + '">Edit</button>' +
      '<a class="btn sm" href="/api/projects/' + encodeURIComponent(p.id) + '/export?format=json">Export</a>' +
      '<button class="btn sm danger" data-action="delete-project" data-id="' + esc(p.id) + '">Delete</button>' +
      "</div></td></tr>";
  }).join("");
  openModal("Projects",
    '<table class="tbl"><thead><tr><th>Project</th><th>State</th><th>Description</th><th></th></tr></thead><tbody>' +
    (rows || '<tr><td colspan="4" class="muted">No projects yet.</td></tr>') + "</tbody></table>" +
    '<p class="hint muted small">Export downloads the project definition as JSON.</p>',
    "+ New project",
    function () {
      setTimeout(function () { openProjectModal(null); }, 0);
      return Promise.resolve();
    }, true);
}
function deleteProject(id) {
  var p = null;
  state.projects.forEach(function (x) { if (String(x.id) === String(id)) p = x; });
  var name = p ? p.name : ("#" + id);
  confirmModal("Delete project " + name + "?",
    "This permanently deletes the project and everything in it. This cannot be undone.",
    "Delete project",
    function () {
      return api("DELETE", "/api/projects/" + encodeURIComponent(id)).then(function () {
        toast("Deleted project " + name, "ok");
        if (String(state.projectId) === String(id)) {
          state.projectId = "";
          localStorage.removeItem("rf_project");
        }
        return loadProjects().then(refreshPage);
      });
    });
}

/* ============================== tasks / runs ============================== */
function renderTasks() {
  if (state.selectedRunId !== null && state.selectedRunId !== undefined) {
    return renderRunDetail(state.selectedRunId);
  }
  if (!pid()) {
    $("#pageBody").innerHTML = noProjectHtml();
    return Promise.resolve();
  }
  return api("GET", "/api/runs?project_id=" + encodeURIComponent(pid())).then(function (resp) {
    state.runs = asList(resp);
    drawTasks("", "");
  });
}
function drawTasks(filter, status) {
  var statuses = [];
  state.runs.forEach(function (r) {
    var s = String(r.status || "unknown");
    if (statuses.indexOf(s) < 0) statuses.push(s);
  });
  var rows = state.runs.filter(function (r) {
    if (status && String(r.status || "") !== status) return false;
    if (!filter) return true;
    var hay = [r.id, r.status, r.template_name, r.workflow_name, r.name, r.trigger, r.actor]
      .join(" ").toLowerCase();
    return hay.indexOf(filter.toLowerCase()) >= 0;
  }).sort(function (a, b) {
    return String(b.created || b.id).localeCompare(String(a.created || a.id));
  });
  var html = '<div class="toolbar">' +
    '<input type="search" id="runSearch" placeholder="Search runs…" value="' + esc(filter) + '">' +
    '<select id="runStatus"><option value="">All statuses</option>' +
    statuses.map(function (s) {
      return '<option value="' + esc(s) + '"' + (s === status ? " selected" : "") + ">" + esc(s) + "</option>";
    }).join("") + "</select>" +
    '<span class="muted small">' + rows.length + " of " + state.runs.length + " runs</span>" +
    '<div class="spacer"></div>' +
    '<button class="btn" data-action="refresh">&#8635; Refresh</button>' +
    '<button class="btn primary" data-action="goto" data-id="templates">&#9654; New run</button></div>';
  html += '<div class="card"><div class="card-body flush">' + runsTableHtml(rows) + "</div></div>";
  $("#pageBody").innerHTML = html;
  var search = $("#runSearch");
  var sel = $("#runStatus");
  if (search) search.addEventListener("input", function () {
    var v = search.value;
    drawTasks(v, sel ? sel.value : "");
    var again = $("#runSearch");
    if (again) { again.focus(); again.setSelectionRange(v.length, v.length); }
  });
  if (sel) sel.addEventListener("change", function () {
    drawTasks(search ? search.value : "", sel.value);
  });
}
function openRun(id) {
  state.selectedRunId = id;
  state.page = "tasks";
  $all(".nav-item").forEach(function (b) {
    b.classList.toggle("active", b.getAttribute("data-page") === "tasks");
  });
  $("#pageTitle").textContent = "Tasks";
  $("#pageSubtitle").textContent = "Run #" + id;
  setLoading();
  return renderRunDetail(id).catch(function (err) {
    toastErr(err);
    state.selectedRunId = null;
    return navigate("tasks");
  });
}
function runSummaryHtml(run) {
  var name = run.template_name || run.workflow_name || run.name ||
    (run.template_id ? "Template #" + run.template_id :
     run.workflow_id ? "Workflow #" + run.workflow_id : "Run");
  var items = [
    ["Run", "#" + run.id],
    ["Name", name],
    ["Status", null],
    ["Project", run.project_id !== undefined ? run.project_id : "-"],
    ["Trigger", run.trigger || "-"],
    ["Started by", run.actor || run.username || run.created_by || "-"],
    ["Created", fmtTime(run.created)],
    ["Started", fmtTime(run.started_at || run.started)],
    ["Finished", fmtTime(run.finished_at || run.finished || run.ended_at)],
    ["Duration", fmtDuration(run)]
  ];
  if (run.exit_code !== undefined && run.exit_code !== null) items.push(["Exit code", run.exit_code]);
  if (run.runner_id !== undefined && run.runner_id !== null) items.push(["Runner", run.runner_id]);
  if (run.host) items.push(["Host", run.host]);
  var html = '<div class="kv">' + items.map(function (it) {
    var v = it[0] === "Status" ? pill(run.status) : esc(it[1]);
    return '<div><div class="k">' + esc(it[0]) + '</div><div class="v">' + v + "</div></div>";
  }).join("") + "</div>";
  if (run.error || run.message) {
    html += '<div class="banner danger" style="margin:14px 0 0"><div>' + esc(run.error || run.message) + "</div></div>";
  }
  var summary = run.summary || run.result || run.output_summary;
  if (summary !== undefined && summary !== null && summary !== "") {
    html += '<div class="section-title">Summary</div>';
    html += typeof summary === "object"
      ? '<pre class="json">' + esc(prettyJson(summary)) + "</pre>"
      : "<p>" + esc(summary) + "</p>";
  }
  if (run.inputs && typeof run.inputs === "object" && Object.keys(run.inputs).length) {
    html += '<details class="raw"><summary>Inputs</summary><pre class="json">' +
      esc(prettyJson(run.inputs)) + "</pre></details>";
  }
  html += '<details class="raw"><summary>Raw run JSON</summary><pre class="json">' +
    esc(prettyJson(run)) + "</pre></details>";
  return html;
}
function renderRunDetail(id) {
  stopLogPolling();
  state.logSeq = 0;
  return api("GET", "/api/runs/" + encodeURIComponent(id)).then(function (resp) {
    var run = (resp && resp.run) ? resp.run : resp;
    var terminal = isTerminal(run.status);
    var html = "";
    html += '<div class="toolbar">' +
      '<button class="btn" data-action="back-to-tasks">&larr; All tasks</button>' +
      "<strong>Run #" + esc(run.id) + "</strong> " + pill(run.status) +
      '<div class="spacer"></div>' +
      '<a class="btn" href="/api/runs/' + encodeURIComponent(id) + '/log.txt">Download log.txt</a>' +
      (terminal ? "" : '<button class="btn danger" data-action="run-op" data-op="cancel" data-id="' + esc(id) + '">Cancel</button>') +
      '<button class="btn" data-action="run-op" data-op="relaunch" data-id="' + esc(id) + '">Relaunch</button>' +
      '<button class="btn" data-action="run-op" data-op="resume" data-id="' + esc(id) + '">Resume</button>' +
      '<button class="btn" data-action="run-op" data-op="retry-failed" data-id="' + esc(id) + '">Retry failed</button>' +
      "</div>";
    html += '<div class="card"><div class="card-head"><h2>Summary</h2></div>' +
      '<div class="card-body" id="runSummary">' + runSummaryHtml(run) + "</div></div>";
    html += '<div class="card"><div class="card-head"><h2>Logs</h2>' +
      '<span class="pill ' + (terminal ? "" : "info running") + '" id="logLivePill">' +
      (terminal ? "finished" : "live") + "</span>" +
      '<div class="spacer"></div>' +
      '<label class="checkline small"><input type="checkbox" id="logAutoscroll" checked> Autoscroll</label>' +
      '<button class="btn sm" data-action="log-bottom">Jump to bottom</button></div>' +
      '<div class="log-viewer" id="logViewer"><div class="log-empty">Loading logs…</div></div></div>';
    $("#pageBody").innerHTML = html;
    return pollLogs(id, true).then(function () {
      if (!terminal) startLogPolling(id);
    });
  });
}
function logLineHtml(log) {
  var stream = String(log.stream || "stdout").toLowerCase();
  return '<div class="log-line log-stream-' + esc(stream) + '">' +
    '<span class="log-seq">' + esc(log.seq !== undefined ? log.seq : "") + "</span>" +
    '<span class="log-ts">' + esc(fmtTimeShort(log.ts || log.created)) + "</span>" +
    '<span class="log-text">' + esc(log.line !== undefined ? log.line : (log.text || log.message || "")) + "</span></div>";
}
function pollLogs(id, first) {
  if (state.runPollBusy && !first) return Promise.resolve();
  state.runPollBusy = true;
  var path = "/api/runs/" + encodeURIComponent(id) + "/logs?after_seq=" + encodeURIComponent(state.logSeq);
  return api("GET", path).then(function (resp) {
    var logs = asList(resp);
    var viewer = $("#logViewer");
    if (!viewer) return;
    if (first) viewer.innerHTML = "";
    if (!logs.length && first) {
      viewer.innerHTML = '<div class="log-empty">No log lines yet.</div>';
    }
    if (logs.length) {
      var empty = $(".log-empty", viewer);
      if (empty) viewer.innerHTML = "";
      var frag = logs.map(logLineHtml).join("");
      viewer.insertAdjacentHTML("beforeend", frag);
      logs.forEach(function (l) {
        if (Number(l.seq) > state.logSeq) state.logSeq = Number(l.seq);
      });
      var auto = $("#logAutoscroll");
      if (!auto || auto.checked) viewer.scrollTop = viewer.scrollHeight;
    }
    if (!first) {
      return api("GET", "/api/runs/" + encodeURIComponent(id)).then(function (resp2) {
        var run = (resp2 && resp2.run) ? resp2.run : resp2;
        var sum = $("#runSummary");
        if (sum) sum.innerHTML = runSummaryHtml(run);
        if (isTerminal(run.status)) {
          stopLogPolling();
          var pillEl = $("#logLivePill");
          if (pillEl) { pillEl.className = "pill"; pillEl.textContent = "finished"; }
          /* one last drain so trailing lines are not missed */
          return pollLogs(id, false).catch(function () {});
        }
      }).catch(function () {});
    }
  }).catch(function (err) {
    if (first) throw err;
    /* transient poll errors are ignored; next tick retries */
  }).then(function () {
    state.runPollBusy = false;
  }, function (err) {
    state.runPollBusy = false;
    throw err;
  });
}
function startLogPolling(id) {
  stopLogPolling();
  state.logTimer = setInterval(function () {
    if (String(state.selectedRunId) !== String(id) || state.page !== "tasks") {
      stopLogPolling();
      return;
    }
    pollLogs(id, false);
  }, 1000);
}
function stopLogPolling() {
  if (state.logTimer) {
    clearInterval(state.logTimer);
    state.logTimer = null;
  }
}
function runOp(id, op) {
  var labels = {
    "cancel": "Cancel this run?",
    "relaunch": "Relaunch this run as a new run?",
    "resume": "Resume this run?",
    "retry-failed": "Retry only the failed parts of this run?"
  };
  confirmModal(op.replace(/-/g, " ") + " run #" + id,
    labels[op] || ("Run " + op + " on run #" + id + "?"),
    "Yes, " + op.replace(/-/g, " "),
    function () {
      return api("POST", "/api/runs/" + encodeURIComponent(id) + "/" + op, {})
        .then(function (resp) {
          toast(op + " accepted for run #" + id, "ok");
          if (resp && resp.id !== undefined && String(resp.id) !== String(id)) {
            return openRun(resp.id);
          }
          return renderRunDetail(id);
        });
    });
}

/* ============================== files ============================== */
function renderFiles() {
  if (!pid()) {
    $("#pageBody").innerHTML = noProjectHtml();
    return Promise.resolve();
  }
  return api("GET", projectPath("files")).then(function (resp) {
    state.files = asList(resp);
    drawFiles();
  });
}
function drawFiles() {
  var list = state.files.length
    ? state.files.map(function (f) {
        return '<button class="file-item' + (f.path === state.currentFile ? " active" : "") +
          '" data-action="open-file" data-id="' + esc(f.path) + '">' +
          '<span>&#128196;</span><span class="f-path">' + esc(f.path) + "</span>" +
          '<span class="f-size">' + esc(fmtBytes(f.size)) + "</span></button>";
      }).join("")
    : emptyState("No files", "Upload project files by creating one here.", "");
  var html = '<div class="files-layout"><div class="card">' +
    '<div class="card-head"><h2>Project files</h2><div class="spacer"></div>' +
    '<button class="btn sm primary" data-action="new-file">+ New file</button></div>' +
    '<div class="card-body flush">' + list + "</div></div>" +
    '<div class="card"><div class="card-head"><h2 id="fileTitle">' +
    esc(state.currentFile || "No file selected") + '</h2><div class="spacer"></div>' +
    '<button class="btn sm danger" data-action="delete-file" ' + (state.currentFile ? "" : "disabled") + ">Delete</button>" +
    '<button class="btn sm primary" data-action="save-file" ' + (state.currentFile ? "" : "disabled") + ">Save</button></div>" +
    '<div class="card-body">' +
    '<div class="field"><label>Path</label><input type="text" id="filePath" value="' + esc(state.currentFile) +
    '" placeholder="playbooks/site.yml"></div>' +
    '<textarea id="fileContent" class="code file-editor" spellcheck="false" placeholder="Select a file, or create a new one."></textarea>' +
    "</div></div></div>";
  $("#pageBody").innerHTML = html;
  if (state.currentFile) {
    var cached = state.fileContentCache;
    if (cached !== undefined && cached !== null) $("#fileContent").value = cached;
  }
}
function openFile(path) {
  var url = projectPath("files/content") + "?path=" + encodeURIComponent(path);
  return api("GET", url).then(function (resp) {
    state.currentFile = (resp && resp.path) || path;
    state.fileContentCache = (resp && resp.content !== undefined) ? resp.content : "";
    drawFiles();
  }).catch(toastErr);
}
function saveFile() {
  var path = $("#filePath").value.trim();
  var content = $("#fileContent").value;
  if (!path) { toast("File path is required.", "err"); return; }
  api("PUT", projectPath("files/content"), { path: path, content: content })
    .then(function () {
      toast("Saved " + path, "ok");
      state.currentFile = path;
      state.fileContentCache = content;
      return renderFiles();
    })
    .catch(toastErr);
}
function deleteFile() {
  var path = state.currentFile;
  if (!path) return;
  confirmModal("Delete " + path + "?",
    "This permanently deletes the file from the project.",
    "Delete file",
    function () {
      var url = projectPath("files/content") + "?path=" + encodeURIComponent(path);
      return api("DELETE", url).then(function () {
        toast("Deleted " + path, "ok");
        state.currentFile = "";
        state.fileContentCache = null;
        return renderFiles();
      });
    });
}

/* ============================== audit ============================== */
function renderAudit() {
  var html = '<div class="card"><div class="card-head"><h2>Audit log</h2><div class="spacer"></div>' +
    '<a class="btn sm" href="/api/audit/export?format=json">Export JSON</a>' +
    '<a class="btn sm" href="/api/audit/export?format=cef">Export CEF</a></div>' +
    '<div class="card-body">' +
    '<div class="toolbar" style="margin-bottom:0">' +
    '<input type="text" id="auditActor" placeholder="Actor (username)">' +
    '<input type="text" id="auditAction" placeholder="Action (e.g. run.create)">' +
    '<input type="number" id="auditLimit" value="100" min="1" max="1000" style="width:100px" title="Limit">' +
    '<button class="btn primary" data-action="audit-search">Search</button>' +
    '<button class="btn" data-action="audit-clear">Clear</button></div>' +
    "</div>" +
    '<div class="card-body flush" id="auditResults"><div class="loading"><div class="spinner"></div>Loading…</div></div></div>';
  $("#pageBody").innerHTML = html;
  return loadAudit();
}
function loadAudit() {
  var actor = $("#auditActor") ? $("#auditActor").value.trim() : "";
  var action = $("#auditAction") ? $("#auditAction").value.trim() : "";
  var limit = $("#auditLimit") ? $("#auditLimit").value : "100";
  var qs = "?actor=" + encodeURIComponent(actor) +
    "&action=" + encodeURIComponent(action) +
    "&limit=" + encodeURIComponent(limit || "100");
  return api("GET", "/api/audit" + qs).then(function (resp) {
    state.auditRows = asList(resp);
    var box = $("#auditResults");
    if (!box) return;
    if (!state.auditRows.length) {
      box.innerHTML = emptyState("No audit entries", "Nothing matches these filters.", "");
      return;
    }
    var rows = state.auditRows.map(function (a) {
      var detail = a.detail || a.details || a.message || a.target || "";
      if (detail && typeof detail === "object") detail = prettyJson(detail);
      return "<tr>" +
        '<td class="nowrap muted">' + esc(fmtTime(a.ts || a.created || a.time)) + "</td>" +
        '<td><span class="cell-name">' + esc(a.actor || a.username || a.user || "-") + "</span></td>" +
        '<td><span class="tag teal">' + esc(a.action || "-") + "</span></td>" +
        '<td class="muted">' + esc(a.resource || a.entity || a.kind || "") +
        (a.resource_id !== undefined && a.resource_id !== null ? " #" + esc(a.resource_id) : "") + "</td>" +
        '<td class="muted truncate" title="' + esc(detail) + '">' + esc(detail || "-") + "</td>" +
        '<td class="muted mono">' + esc(a.ip || a.remote_addr || "") + "</td></tr>";
    }).join("");
    box.innerHTML = '<table class="tbl"><thead><tr><th>Time</th><th>Actor</th><th>Action</th>' +
      "<th>Resource</th><th>Detail</th><th>IP</th></tr></thead><tbody>" + rows + "</tbody></table>";
  }).catch(function (err) {
    var box = $("#auditResults");
    if (box) box.innerHTML = emptyState("Could not load audit log", err.message || String(err), "");
    throw err;
  });
}

/* ============================== analytics ============================== */
function analyticsCardsHtml(a) {
  if (!a || typeof a !== "object") return "";
  var cards = [];
  var known = [
    ["total_runs", "Total runs"], ["runs_total", "Total runs"], ["total", "Total runs"],
    ["success_rate", "Success rate"], ["failure_rate", "Failure rate"],
    ["avg_duration_seconds", "Avg duration (s)"], ["average_duration", "Avg duration"],
    ["running", "Running now"], ["failed", "Failed"], ["succeeded", "Succeeded"],
    ["templates", "Templates"], ["hosts", "Hosts"], ["runners_online", "Runners online"]
  ];
  var seen = {};
  known.forEach(function (pair) {
    if (a[pair[0]] !== undefined && a[pair[0]] !== null && typeof a[pair[0]] !== "object" && !seen[pair[1]]) {
      seen[pair[1]] = true;
      var v = a[pair[0]];
      if (pair[1].indexOf("rate") > 0 && typeof v === "number" && v <= 1) v = Math.round(v * 100) + "%";
      cards.push(statCard("", pair[1], v, ""));
    }
  });
  if (!cards.length) return "";
  return '<div class="grid stats">' + cards.join("") + "</div>";
}
function renderAnalytics() {
  var q = pid() ? "?project_id=" + encodeURIComponent(pid()) : "";
  return Promise.allSettled([
    api("GET", "/api/analytics"),
    api("GET", "/api/runs" + q)
  ]).then(function (res) {
    var analytics = res[0].status === "fulfilled" ? res[0].value : null;
    var runs = res[1].status === "fulfilled" ? asList(res[1].value) : [];
    if (!analytics && res[0].status === "rejected") throw res[0].reason;
    var series = analyticsSeries(analytics, runs);
    var statusSeries = runsByStatus(runs);
    var html = analyticsCardsHtml(analytics);
    html += '<div class="grid two">';
    html += '<div class="card"><div class="card-head"><h2>Runs</h2></div>' +
      '<div class="card-body chart-wrap">' + barChartSvg(series) + "</div></div>";
    html += '<div class="card"><div class="card-head"><h2>Current project by status</h2></div>' +
      '<div class="card-body chart-wrap">' + barChartSvg(statusSeries) + "</div></div>";
    html += "</div>";
    if (statusSeries.length) {
      html += '<div class="card"><div class="card-head"><h2>Status breakdown</h2></div>' +
        '<div class="card-body flush"><table class="tbl"><thead><tr><th>Status</th><th>Runs</th><th>Share</th></tr></thead><tbody>' +
        statusSeries.map(function (s) {
          var share = runs.length ? Math.round(100 * s.value / runs.length) + "%" : "-";
          return "<tr><td>" + pill(s.label) + "</td><td><strong>" + esc(s.value) + "</strong></td>" +
            '<td class="muted">' + esc(share) + "</td></tr>";
        }).join("") + "</tbody></table></div></div>";
    }
    html += '<div class="card"><div class="card-head"><h2>Raw analytics</h2></div><div class="card-body">' +
      '<pre class="json">' + esc(prettyJson(analytics)) + "</pre></div></div>";
    $("#pageBody").innerHTML = html;
  });
}

/* ============================== users / roles / tokens / totp ============================== */
function renderUsers() {
  return Promise.allSettled([
    api("GET", "/api/users"),
    api("GET", "/api/roles"),
    api("GET", "/api/tokens")
  ]).then(function (res) {
    var users = res[0].status === "fulfilled" ? asList(res[0].value) : [];
    var roles = res[1].status === "fulfilled" ? asList(res[1].value) : [];
    var tokens = res[2].status === "fulfilled" ? asList(res[2].value) : [];
    state.users = users;
    state.roles = roles;
    state.tokens = tokens;
    var u = state.user || {};
    var html = "";

    html += '<div class="card"><div class="card-head"><h2>Your account</h2></div><div class="card-body">' +
      '<div class="kv"><div><div class="k">Username</div><div class="v">' + esc(u.username || "-") + "</div></div>" +
      '<div><div class="k">Role</div><div class="v">' + esc(u.role || "-") + "</div></div>" +
      '<div><div class="k">Permissions</div><div class="v">' +
      (Array.isArray(u.permissions) && u.permissions.length
        ? u.permissions.map(function (p) { return '<span class="tag">' + esc(p) + "</span>"; }).join("")
        : "-") + "</div></div></div>" +
      '<div class="section-title">Two-factor authentication (TOTP)</div>' +
      '<p class="muted" style="margin-top:0">Set up TOTP, add the secret to your authenticator app, ' +
      "then confirm with a code. Save the recovery codes somewhere safe.</p>" +
      '<div style="display:flex;gap:9px;flex-wrap:wrap;align-items:center">' +
      '<button class="btn" data-action="totp-setup">Set up TOTP</button>' +
      '<input type="text" id="totpCode" placeholder="123456" inputmode="numeric" style="width:130px">' +
      '<button class="btn primary" data-action="totp-enable">Enable with code</button></div>' +
      '<div id="totpResult"></div>' +
      "</div></div>";

    html += '<div class="card"><div class="card-head"><h2>Users</h2><div class="spacer"></div>' +
      '<button class="btn sm primary" data-action="new-user">+ New user</button></div>' +
      '<div class="card-body flush">';
    if (!users.length) {
      html += emptyState("No users", "Create the first user account.", "");
    } else {
      html += '<table class="tbl"><thead><tr><th>Username</th><th>Role</th><th>Flags</th><th>Created</th><th></th></tr></thead><tbody>' +
        users.map(function (x) {
          var flags = [];
          if (x.must_change_password) flags.push(pill("must change password"));
          if (x.totp_enabled || x.totp) flags.push('<span class="tag teal">TOTP</span>');
          if (x.disabled) flags.push(pill("disabled"));
          return "<tr><td><div class=\"cell-name\">" + esc(x.username || x.name || ("#" + x.id)) +
            '</div><div class="cell-sub">#' + esc(x.id) + "</div></td>" +
            "<td>" + esc(x.role || "-") + "</td>" +
            "<td>" + (flags.join(" ") || '<span class="faint">-</span>') + "</td>" +
            '<td class="nowrap muted">' + esc(fmtTime(x.created)) + "</td>" +
            '<td><div class="row-actions">' +
            '<button class="btn sm" data-action="edit-user" data-id="' + esc(x.id) + '">Edit</button>' +
            '<button class="btn sm danger" data-action="delete-user" data-id="' + esc(x.id) + '">Delete</button>' +
            "</div></td></tr>";
        }).join("") + "</tbody></table>";
    }
    html += "</div></div>";

    html += '<div class="grid two"><div class="card"><div class="card-head"><h2>Roles</h2><div class="spacer"></div>' +
      '<button class="btn sm primary" data-action="new-role">+ New role</button></div><div class="card-body flush">';
    if (!roles.length) {
      html += emptyState("No roles", "Create a role with a permission set.", "");
    } else {
      html += '<table class="tbl"><thead><tr><th>Role</th><th>Permissions</th><th></th></tr></thead><tbody>' +
        roles.map(function (r) {
          var perms = r.permissions || entityData(r).permissions || [];
          if (typeof perms === "string") perms = perms.split(",");
          return "<tr><td><div class=\"cell-name\">" + esc(r.name || ("#" + r.id)) +
            '</div><div class="cell-sub">#' + esc(r.id) + "</div></td><td>" +
            (Array.isArray(perms) && perms.length
              ? perms.map(function (p) { return '<span class="tag">' + esc(p) + "</span>"; }).join("")
              : '<span class="faint">-</span>') + "</td>" +
            '<td><div class="row-actions">' +
            '<button class="btn sm" data-action="edit-role" data-id="' + esc(r.id) + '">Edit</button>' +
            '<button class="btn sm danger" data-action="delete-role" data-id="' + esc(r.id) + '">Delete</button>' +
            "</div></td></tr>";
        }).join("") + "</tbody></table>";
    }
    html += "</div></div>";

    html += '<div class="card"><div class="card-head"><h2>API tokens</h2><div class="spacer"></div>' +
      '<button class="btn sm primary" data-action="new-token">+ New token</button></div><div class="card-body flush">';
    if (!tokens.length) {
      html += emptyState("No API tokens", "Tokens authenticate API and CLI calls.", "");
    } else {
      html += '<table class="tbl"><thead><tr><th>Token</th><th>Created</th><th>Last used</th><th></th></tr></thead><tbody>' +
        tokens.map(function (t) {
          return "<tr><td><div class=\"cell-name\">" + esc(t.name || t.label || ("Token #" + t.id)) +
            '</div><div class="cell-sub">#' + esc(t.id) +
            (t.prefix ? " · " + esc(t.prefix) + "…" : "") + "</div></td>" +
            '<td class="nowrap muted">' + esc(fmtTime(t.created)) + "</td>" +
            '<td class="nowrap muted">' + esc(fmtTime(t.last_used_at || t.last_used)) + "</td>" +
            '<td><div class="row-actions">' +
            '<button class="btn sm danger" data-action="delete-token" data-id="' + esc(t.id) + '">Revoke</button>' +
            "</div></td></tr>";
        }).join("") + "</tbody></table>";
    }
    html += "</div></div></div>";
    $("#pageBody").innerHTML = html;
  });
}
function findById(list, id) {
  list = list || [];
  for (var i = 0; i < list.length; i++) {
    if (String(list[i].id) === String(id)) return list[i];
  }
  return null;
}
function openUserModal(user) {
  var isNew = !user;
  var roleNames = (state.roles || []).map(function (r) { return r.name; }).filter(Boolean);
  if (!roleNames.length) roleNames = ["admin", "operator", "viewer"];
  var cur = user ? (user.role || "") : roleNames[roleNames.length - 1];
  var body =
    '<div class="field"><label>Username</label><input type="text" name="username" required value="' +
      esc(user ? user.username : "") + '" autocomplete="off"></div>' +
    '<div class="field"><label>Role</label><select name="role">' +
      roleNames.map(function (r) {
        return '<option value="' + esc(r) + '"' + (r === cur ? " selected" : "") + ">" + esc(r) + "</option>";
      }).join("") + "</select></div>" +
    '<div class="field"><label>Password' + (isNew ? "" : ' <span class="muted" style="font-weight:400">(leave blank to keep)</span>') + "</label>" +
    '<input type="password" name="password" autocomplete="new-password"' + (isNew ? " required" : "") + "></div>";
  openModal(isNew ? "New user" : "Edit user", body, isNew ? "Create user" : "Save changes",
    function (form) {
      var payload = {
        username: fieldVal(form, "username").trim(),
        role: fieldVal(form, "role")
      };
      var pw = fieldVal(form, "password");
      if (pw) payload.password = pw;
      if (!payload.username) throw new Error("Username is required.");
      if (isNew && !pw) throw new Error("Password is required for a new user.");
      var req = isNew
        ? api("POST", "/api/users", payload)
        : api("PUT", "/api/users/" + encodeURIComponent(user.id), payload);
      return req.then(function () {
        toast((isNew ? "Created user " : "Saved user ") + payload.username, "ok");
        return refreshPage();
      });
    });
}
function openRoleModal(role) {
  var isNew = !role;
  var perms = role ? (role.permissions || entityData(role).permissions || []) : [];
  if (Array.isArray(perms)) perms = perms.join("\n");
  var body =
    '<div class="field"><label>Role name</label><input type="text" name="name" required value="' +
      esc(role ? role.name : "") + '" placeholder="operator"></div>' +
    '<div class="field"><label>Permissions (one per line, or comma separated)</label>' +
    '<textarea name="permissions" class="code" rows="7" spellcheck="false" ' +
    'placeholder="templates:read&#10;templates:run&#10;runs:read">' + esc(perms) + "</textarea>" +
    '<div class="hint">Use the ACL page to check what a permission allows.</div></div>';
  openModal(isNew ? "New role" : "Edit role", body, isNew ? "Create role" : "Save changes",
    function (form) {
      var name = fieldVal(form, "name").trim();
      if (!name) throw new Error("Role name is required.");
      var list = fieldVal(form, "permissions")
        .split(/[\n,]+/).map(function (s) { return s.trim(); }).filter(Boolean);
      var payload = { name: name, permissions: list, data: { permissions: list } };
      var req = isNew
        ? api("POST", "/api/roles", payload)
        : api("PUT", "/api/roles/" + encodeURIComponent(role.id), payload);
      return req.then(function () {
        toast((isNew ? "Created role " : "Saved role ") + name, "ok");
        return refreshPage();
      });
    });
}
function openTokenModal() {
  var body = '<div class="field"><label>Token name</label>' +
    '<input type="text" name="name" required placeholder="ci-runner"></div>' +
    '<p class="muted small">The token value is shown once, right after creation. Store it in your secret manager.</p>';
  openModal("New API token", body, "Create token", function (form) {
    var name = fieldVal(form, "name").trim();
    if (!name) throw new Error("Token name is required.");
    return api("POST", "/api/tokens", { name: name }).then(function (resp) {
      var token = resp && (resp.token || resp.value || resp.secret);
      if (token) {
        setTimeout(function () {
          openModal("Copy your token now",
            '<p class="muted" style="margin-top:0">This is the only time the full token is shown.</p>' +
            '<div class="token-once">' + esc(token) + "</div>",
            "Done", function () { return refreshPage(); });
        }, 0);
      } else {
        toast("Token created", "ok");
        return refreshPage();
      }
    });
  });
}

/* ============================== ACL ============================== */
function renderAcl() {
  var projectOpts = state.projects.map(function (p) {
    return '<option value="' + esc(p.id) + '"' +
      (String(p.id) === String(state.projectId) ? " selected" : "") + ">" + esc(p.name) + "</option>";
  }).join("");
  var html = '<div class="grid two"><div class="card">' +
    '<div class="card-head"><h2>Evaluate permission</h2></div><div class="card-body">' +
    '<form id="aclForm">' +
    '<div class="field"><label>Username</label><input type="text" name="username" required value="' +
      esc((state.user || {}).username || "") + '"></div>' +
    '<div class="field"><label>Permission</label><input type="text" name="permission" required ' +
      'placeholder="templates:run"></div>' +
    '<div class="field"><label>Project</label><select name="project_id">' +
      '<option value="">(global / none)</option>' + projectOpts + "</select></div>" +
    '<button type="submit" class="btn primary">Evaluate</button></form>' +
    '<div id="aclResult" class="mt"></div>' +
    "</div></div>" +
    '<div class="card"><div class="card-head"><h2>ACL export</h2><div class="spacer"></div>' +
    '<a class="btn sm" href="/api/acl/export">Download export</a>' +
    '<button class="btn sm" data-action="acl-export-view">View</button></div>' +
    '<div class="card-body"><p class="muted" style="margin-top:0">' +
    "Export the full access-control list (users, roles, permissions and project grants) " +
    "for review or backup. Use Evaluate to answer &ldquo;can this user do X in this project?&rdquo; " +
    "without guessing.</p><div id=\"aclExport\"></div></div></div></div>";
  $("#pageBody").innerHTML = html;
  $("#aclForm").addEventListener("submit", function (ev) {
    ev.preventDefault();
    var form = ev.target;
    var projectId = fieldVal(form, "project_id");
    var payload = {
      username: fieldVal(form, "username").trim(),
      permission: fieldVal(form, "permission").trim(),
      project_id: projectId === "" ? null : (isNaN(Number(projectId)) ? projectId : Number(projectId))
    };
    var box = $("#aclResult");
    box.innerHTML = '<div class="loading"><div class="spinner"></div>Evaluating…</div>';
    api("POST", "/api/acl/evaluate", payload).then(function (resp) {
      var allowed = resp && (resp.allowed !== undefined ? resp.allowed :
        resp.allow !== undefined ? resp.allow :
        resp.permitted !== undefined ? resp.permitted :
        resp.decision !== undefined ? String(resp.decision).toLowerCase() === "allow" : null);
      var banner = allowed === null ? "" :
        '<div class="banner ' + (allowed ? "info" : "danger") + '"><div><strong>' +
        (allowed ? "Allowed" : "Denied") + "</strong> — " + esc(payload.username) +
        (allowed ? " can " : " cannot ") + esc(payload.permission) +
        (projectId ? " in project " + esc(projectId) : " globally") + ".</div></div>";
      box.innerHTML = banner + '<pre class="json">' + esc(prettyJson(resp)) + "</pre>";
    }).catch(function (err) {
      box.innerHTML = '<div class="banner danger"><div>' + esc(err.message || err) + "</div></div>";
    });
  });
  return Promise.resolve();
}

/* ============================== settings ============================== */
function capabilitiesHtml(cap) {
  if (!cap || typeof cap !== "object") return '<p class="muted">No capability data.</p>';
  var keys = Object.keys(cap).sort();
  if (!keys.length) return '<p class="muted">No capability data.</p>';
  return '<ul class="cap-list">' + keys.map(function (k) {
    var v = cap[k];
    var rendered;
    if (typeof v === "boolean") rendered = pill(v ? "enabled" : "disabled");
    else if (v && typeof v === "object") rendered = '<span class="mono small">' + esc(prettyJson(v)) + "</span>";
    else rendered = "<strong>" + esc(v) + "</strong>";
    return "<li><span class=\"mono\" style=\"min-width:230px\">" + esc(k) + "</span><span>" + rendered + "</span></li>";
  }).join("") + "</ul>";
}
function renderSettings() {
  return Promise.allSettled([
    api("GET", "/api/settings"),
    api("GET", "/api/capabilities")
  ]).then(function (res) {
    var settings = res[0].status === "fulfilled" ? res[0].value : {};
    var cap = res[1].status === "fulfilled" ? res[1].value : state.capabilities;
    if (cap) state.capabilities = cap;
    var html = "";
    html += '<div class="grid two"><div class="card">' +
      '<div class="card-head"><h2>Server settings</h2></div><div class="card-body">' +
      '<div class="field"><label>Settings (JSON object)</label>' +
      '<textarea id="settingsJson" class="code" rows="16" spellcheck="false">' +
      esc(prettyJson(settings || {})) + "</textarea>" +
      '<div class="hint">Saved with PUT /api/settings. Unknown keys may be rejected by the server.</div></div>' +
      '<button class="btn primary" data-action="save-settings">Save settings</button>' +
      "</div></div>";
    html += '<div class="card"><div class="card-head"><h2>Capabilities</h2></div>' +
      '<div class="card-body">' + capabilitiesHtml(cap) + "</div></div></div>";

    html += '<div class="card"><div class="card-head"><h2>System tools</h2></div><div class="card-body">' +
      '<div style="display:flex;gap:9px;flex-wrap:wrap">' +
      '<button class="btn" data-action="system-report">System report</button>' +
      '<button class="btn" data-action="backup">Create backup</button>' +
      (pid() ? '<a class="btn" href="/api/projects/' + encodeURIComponent(pid()) + '/export?format=json">Export current project</a>' : "") +
      '<button class="btn" data-action="tool-view" data-id="hosts-registry">Hosts registry</button>' +
      '<button class="btn" data-action="tool-view" data-id="missed-fires">Missed fires</button>' +
      '<button class="btn" data-action="tool-view" data-id="webhook-debug">Webhook debug</button>' +
      '<button class="btn" data-action="tool-view" data-id="notifications-outbox">Notifications outbox</button>' +
      '<a class="btn" href="/api/openapi.json">OpenAPI JSON</a>' +
      "</div>" +
      '<p class="muted small">Backup creates a server-side backup of the data envelope. ' +
      "Keep the master key from your environment safe: losing it means losing the key store.</p>" +
      '<div id="toolResult"></div>' +
      "</div></div>";
    $("#pageBody").innerHTML = html;
  });
}
function toolView(which) {
  var paths = {
    "hosts-registry": "/api/hosts-registry" + (pid() ? "?project_id=" + encodeURIComponent(pid()) : ""),
    "missed-fires": "/api/missed-fires",
    "webhook-debug": "/api/webhook-debug",
    "notifications-outbox": "/api/notifications-outbox",
    "system-report": "/api/system-report"
  };
  var path = paths[which];
  if (!path) return;
  var box = $("#toolResult");
  if (box) box.innerHTML = '<div class="loading"><div class="spinner"></div>Loading…</div>';
  api("GET", path).then(function (resp) {
    var list = asList(resp);
    var content;
    if (list.length && list.every(function (x) { return x && typeof x === "object"; })) {
      var cols = [];
      list.slice(0, 20).forEach(function (row) {
        Object.keys(row).forEach(function (k) {
          if (cols.indexOf(k) < 0 && cols.length < 7) cols.push(k);
        });
      });
      content = '<div class="section-title">' + esc(which.replace(/-/g, " ")) +
        " (" + list.length + ')</div><table class="tbl"><thead><tr>' +
        cols.map(function (c) { return "<th>" + esc(c) + "</th>"; }).join("") +
        "</tr></thead><tbody>" +
        list.slice(0, 100).map(function (row) {
          return "<tr>" + cols.map(function (c) {
            var v = row[c];
            if (v && typeof v === "object") v = prettyJson(v);
            return '<td class="truncate" title="' + esc(v) + '">' + esc(v === undefined || v === null ? "-" : v) + "</td>";
          }).join("") + "</tr>";
        }).join("") + "</tbody></table>" +
        '<details class="raw"><summary>Raw JSON</summary><pre class="json">' + esc(prettyJson(resp)) + "</pre></details>";
    } else {
      content = '<div class="section-title">' + esc(which.replace(/-/g, " ")) + "</div>" +
        '<pre class="json">' + esc(prettyJson(resp)) + "</pre>";
    }
    if (box) box.innerHTML = content;
  }).catch(function (err) {
    if (box) box.innerHTML = '<div class="banner danger"><div>' + esc(err.message || err) + "</div></div>";
    toastErr(err);
  });
}

/* ============================== API docs ============================== */
function renderApiDocs() {
  var load = state.openapi
    ? Promise.resolve(state.openapi)
    : api("GET", "/api/openapi.json").then(function (doc) {
        state.openapi = doc;
        return doc;
      });
  return load.then(function (doc) {
    var paths = (doc && doc.paths) || {};
    var info = (doc && doc.info) || {};
    var rows = [];
    Object.keys(paths).sort().forEach(function (path) {
      var ops = paths[path] || {};
      Object.keys(ops).forEach(function (method) {
        var op = ops[method] || {};
        rows.push({
          method: method.toUpperCase(),
          path: path,
          summary: op.summary || op.description || op.operationId || "",
          tags: Array.isArray(op.tags) ? op.tags.join(", ") : ""
        });
      });
    });
    state.apiRoutes = rows;
    var html = '<div class="toolbar">' +
      '<input type="search" id="apiSearch" placeholder="Filter routes… e.g. runs">' +
      '<span class="muted small">' + rows.length + " routes" +
      (info.title ? " · " + esc(info.title) : "") +
      (info.version ? " " + esc(info.version) : "") + "</span>" +
      '<div class="spacer"></div>' +
      '<a class="btn" href="/api/openapi.json">Raw OpenAPI JSON</a></div>';
    html += '<div class="card"><div class="card-body flush" id="apiRoutes"></div></div>';
    $("#pageBody").innerHTML = html;
    drawApiRoutes("");
    var search = $("#apiSearch");
    search.addEventListener("input", function () { drawApiRoutes(search.value); });
  });
}
function drawApiRoutes(filter) {
  var rows = (state.apiRoutes || []).filter(function (r) {
    if (!filter) return true;
    var hay = (r.method + " " + r.path + " " + r.summary + " " + r.tags).toLowerCase();
    return hay.indexOf(filter.toLowerCase()) >= 0;
  });
  var box = $("#apiRoutes");
  if (!box) return;
  if (!rows.length) {
    box.innerHTML = emptyState("No routes match", "Try a different filter.", "");
    return;
  }
  box.innerHTML = '<table class="tbl"><thead><tr><th>Method</th><th>Path</th><th>Summary</th><th>Tags</th></tr></thead><tbody>' +
    rows.map(function (r) {
      return "<tr><td><span class=\"method " + esc(r.method.toLowerCase()) + '">' + esc(r.method) + "</span></td>" +
        '<td class="mono">' + esc(r.path) + "</td>" +
        '<td class="muted">' + esc(r.summary) + "</td>" +
        '<td class="muted small">' + esc(r.tags) + "</td></tr>";
    }).join("") + "</tbody></table>";
}

/* ============================== actions ============================== */
function decideApproval(id, decision) {
  return api("POST", "/api/approvals/" + encodeURIComponent(id) + "/decide", { decision: decision })
    .then(function () {
      toast("Approval " + decision, "ok");
      return refreshPage();
    })
    .catch(toastErr);
}
function handleAction(action, el) {
  var id = el.getAttribute("data-id");
  var kind = el.getAttribute("data-kind");
  var op = el.getAttribute("data-op");
  switch (action) {
    case "close-modal":
      closeModal();
      break;
    case "dismiss-banner":
      state.bannerDismissed[id] = true;
      renderBanners();
      break;
    case "refresh":
      refreshPage();
      break;
    case "goto":
      navigate(id);
      break;
    case "new-project":
      openProjectModal(null);
      break;
    case "switch-project":
      closeModal();
      state.projectId = String(id);
      localStorage.setItem("rf_project", state.projectId);
      state.currentFile = "";
      state.fileContentCache = null;
      loadProjects().then(refreshPage).catch(toastErr);
      break;
    case "edit-project": {
      var proj = null;
      state.projects.forEach(function (p) { if (String(p.id) === String(id)) proj = p; });
      openProjectModal(proj);
      break;
    }
    case "delete-project":
      deleteProject(id);
      break;
    case "new-entity":
      openEntityModal(kind, null);
      break;
    case "edit-entity":
      openEntityModal(kind, findEntity(id));
      break;
    case "delete-entity":
      deleteEntity(kind, id);
      break;
    case "run-entity":
      openRunDialog(kind, id);
      break;
    case "entity-action":
      entityAction(kind, id, op);
      break;
    case "entity-verify":
      api("GET", projectPath(kind) + "/" + encodeURIComponent(id) + "/verify")
        .then(function (resp) { showJsonModal("Verify", resp); })
        .catch(toastErr);
      break;
    case "open-run":
      openRun(id);
      break;
    case "back-to-tasks":
      stopLogPolling();
      state.selectedRunId = null;
      navigate("tasks");
      break;
    case "run-op":
      runOp(id, op);
      break;
    case "log-bottom": {
      var viewer = $("#logViewer");
      if (viewer) viewer.scrollTop = viewer.scrollHeight;
      break;
    }
    case "approve":
      decideApproval(id, "approved");
      break;
    case "reject":
      decideApproval(id, "rejected");
      break;
    case "open-file":
      openFile(id);
      break;
    case "new-file":
      openModal("New file",
        '<div class="field"><label>Path</label><input type="text" name="path" required ' +
        'placeholder="playbooks/site.yml"></div>',
        "Create file",
        function (form) {
          var path = fieldVal(form, "path").trim();
          if (!path) throw new Error("Path is required.");
          state.currentFile = path;
          state.fileContentCache = "";
          drawFiles();
          var ta = $("#fileContent");
          if (ta) ta.focus();
          return Promise.resolve();
        });
      break;
    case "save-file":
      saveFile();
      break;
    case "delete-file":
      deleteFile();
      break;
    case "audit-search":
      loadAudit().catch(toastErr);
      break;
    case "audit-clear":
      if ($("#auditActor")) $("#auditActor").value = "";
      if ($("#auditAction")) $("#auditAction").value = "";
      if ($("#auditLimit")) $("#auditLimit").value = "100";
      loadAudit().catch(toastErr);
      break;
    case "new-user":
      openUserModal(null);
      break;
    case "edit-user":
      openUserModal(findById(state.users, id));
      break;
    case "delete-user": {
      var user = findById(state.users, id);
      confirmModal("Delete user " + (user ? user.username : "#" + id) + "?",
        "This permanently deletes the account. API tokens for it stop working.",
        "Delete user",
        function () {
          return api("DELETE", "/api/users/" + encodeURIComponent(id)).then(function () {
            toast("User deleted", "ok");
            return refreshPage();
          });
        });
      break;
    }
    case "new-role":
      openRoleModal(null);
      break;
    case "edit-role":
      openRoleModal(findById(state.roles, id));
      break;
    case "delete-role": {
      var role = findById(state.roles, id);
      confirmModal("Delete role " + (role ? role.name : "#" + id) + "?",
        "Users with this role lose its permissions.",
        "Delete role",
        function () {
          return api("DELETE", "/api/roles/" + encodeURIComponent(id)).then(function () {
            toast("Role deleted", "ok");
            return refreshPage();
          });
        });
      break;
    }
    case "new-token":
      openTokenModal();
      break;
    case "delete-token":
      confirmModal("Revoke this API token?",
        "Anything using this token will stop authenticating immediately.",
        "Revoke token",
        function () {
          return api("DELETE", "/api/tokens/" + encodeURIComponent(id)).then(function () {
            toast("Token revoked", "ok");
            return refreshPage();
          });
        });
      break;
    case "totp-setup":
      api("POST", "/api/auth/totp/setup", {}).then(function (resp) {
        var box = $("#totpResult");
        var codes = (resp && resp.recovery_codes) || [];
        if (box) {
          box.innerHTML = '<div class="mt"><div class="section-title">TOTP secret</div>' +
            '<div class="token-once">' + esc((resp && resp.secret) || "") + "</div>" +
            (resp && resp.otpauth_url
              ? '<p class="small muted mono" style="word-break:break-all">' + esc(resp.otpauth_url) + "</p>"
              : "") +
            (codes.length
              ? '<div class="section-title">Recovery codes (save these)</div><div class="token-once">' +
                codes.map(esc).join("<br>") + "</div>"
              : "") +
            '<p class="muted small">Now enter a code from your authenticator app and click "Enable with code".</p></div>';
        }
        toast("TOTP secret generated", "ok");
      }).catch(toastErr);
      break;
    case "totp-enable": {
      var code = $("#totpCode") ? $("#totpCode").value.trim() : "";
      if (!code) { toast("Enter the TOTP code first.", "err"); break; }
      api("POST", "/api/auth/totp/enable", { code: code }).then(function () {
        toast("TOTP enabled", "ok");
        return refreshPage();
      }).catch(toastErr);
      break;
    }
    case "acl-export-view":
      api("GET", "/api/acl/export").then(function (resp) {
        var box = $("#aclExport");
        if (box) box.innerHTML = '<pre class="json">' + esc(prettyJson(resp)) + "</pre>";
      }).catch(toastErr);
      break;
    case "save-settings": {
      var parsed;
      try {
        parsed = parseJsonField($("#settingsJson").value, "Settings");
      } catch (err) {
        toastErr(err);
        break;
      }
      api("PUT", "/api/settings", parsed).then(function () {
        toast("Settings saved", "ok");
        return loadCapabilities();
      }).catch(toastErr);
      break;
    }
    case "system-report":
      toolView("system-report");
      break;
    case "backup":
      el.disabled = true;
      api("POST", "/api/backup", {}).then(function (resp) {
        toast("Backup created", "ok");
        var box = $("#toolResult");
        if (box) {
          box.innerHTML = '<div class="section-title">Backup</div><pre class="json">' +
            esc(prettyJson(resp)) + "</pre>";
        }
      }).catch(toastErr).then(function () { el.disabled = false; });
      break;
    case "tool-view":
      toolView(id);
      break;
    default:
      break;
  }
}

/* ============================== wiring ============================== */
document.addEventListener("click", function (ev) {
  var el = ev.target.closest ? ev.target.closest("[data-action]") : null;
  if (!el) return;
  var action = el.getAttribute("data-action");
  if (el.tagName === "A" && action) ev.preventDefault();
  handleAction(action, el);
});
$all(".nav-item").forEach(function (btn) {
  btn.addEventListener("click", function () {
    navigate(btn.getAttribute("data-page"));
  });
});
$("#projectSelect").addEventListener("change", function (ev) {
  state.projectId = ev.target.value;
  localStorage.setItem("rf_project", state.projectId);
  state.currentFile = "";
  state.fileContentCache = null;
  state.selectedRunId = null;
  renderBanners();
  refreshPage();
});
$("#newProjectBtn").addEventListener("click", function () { openProjectModal(null); });
$("#manageProjectsBtn").addEventListener("click", function () { openManageProjects(); });
$("#refreshBtn").addEventListener("click", function () { refreshPage(); });
$("#logoutBtn").addEventListener("click", function () {
  api("POST", "/api/auth/logout", {}).catch(function () {}).then(function () {
    state.user = null;
    state.csrf = "";
    localStorage.removeItem("rf_csrf");
    stopLogPolling();
    showLogin();
    toast("Signed out", "ok");
  });
});
$("#modalOverlay").addEventListener("click", function (ev) {
  if (ev.target === ev.currentTarget) closeModal();
});
document.addEventListener("keydown", function (ev) {
  if (ev.key === "Escape") closeModal();
});
$("#loginForm").addEventListener("submit", function (ev) {
  ev.preventDefault();
  var btn = $("#loginBtn");
  var errBox = $("#loginError");
  errBox.classList.add("hidden");
  btn.disabled = true;
  btn.textContent = "Signing in…";
  var payload = {
    username: $("#loginUser").value.trim(),
    password: $("#loginPass").value,
    totp: $("#loginTotp").value.trim()
  };
  api("POST", "/api/auth/login", payload).then(function (resp) {
    state.user = resp && resp.user;
    if (resp && resp.csrf_token) {
      state.csrf = resp.csrf_token;
      localStorage.setItem("rf_csrf", state.csrf);
    }
    $("#loginPass").value = "";
    $("#loginTotp").value = "";
    return afterLogin();
  }).catch(function (err) {
    errBox.textContent = err.message || "Sign-in failed.";
    errBox.classList.remove("hidden");
  }).then(function () {
    btn.disabled = false;
    btn.textContent = "Sign in";
  });
});

boot();
</script>
</body>
</html>
"##;
