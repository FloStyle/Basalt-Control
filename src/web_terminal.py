"""Executed with the local WebUI interpreter in isolated mode."""
from importlib.util import find_spec
import json
import os
from pathlib import Path
import secrets
import sqlite3
import subprocess
import sys
import time

import psutil
import requests

root = Path.cwd()
folder = Path(sys.argv[1]).resolve(strict=True)
model = sys.argv[2]
base = "http://127.0.0.1:8001"
key_file = root / ".open_terminal_key"
key = key_file.read_text(encoding="utf-8-sig").strip()
db = sqlite3.connect((root / "data/webui.db").as_uri() + "?mode=ro", uri=True)
try:
    row = db.execute("SELECT value FROM config WHERE key='machines.connections'").fetchone()
    machines = json.loads(row[0]) if row else []
    machine_id = next((m["id"] for m in machines if m.get("id") and m.get("enabled", True)
                       and m.get("url", "").rstrip("/") == base and m.get("key") == key), None)
    if not key or not machine_id:
        raise RuntimeError("Check the local Open Terminal connection on port 8001")
finally:
    db.close()

def terminal_executable():
    override = os.getenv("BASALT_OPEN_TERMINAL_EXE")
    if override:
        candidates = [Path(override)]
    else:
        # Windows GUI sessions can have a stale PATH after installing a uv tool.
        dirs = [Path(os.environ[k]) for k in ("UV_TOOL_BIN_DIR", "XDG_BIN_HOME") if os.getenv(k)]
        dirs.append(Path.home() / ".local" / "bin")
        # Ignore relative PATH entries and any executable under the selected project.
        dirs.extend(d for d in map(Path, os.get_exec_path())
                    if d.is_absolute() and not d.resolve().is_relative_to(folder))
        candidates = [d / "open-terminal.exe" for d in dirs]
    for candidate in candidates:
        if candidate.is_absolute() and candidate.is_file():
            return candidate.resolve()
    raise FileNotFoundError("Set BASALT_OPEN_TERMINAL_EXE to the full Open Terminal executable path")


exe = terminal_executable()


def listening():
    for conn in psutil.net_connections(kind="tcp"):
        if conn.status != "LISTEN" or conn.laddr.port != 8001:
            continue
        # Stop walking as soon as the console launcher is found. Its own
        # parent can be the short-lived preparation process from a prior launch.
        if conn.laddr.ip == "127.0.0.1" and conn.pid:
            try:
                proc = psutil.Process(conn.pid)
                for _ in range(4):
                    if proc is None:
                        break
                    if Path(proc.exe()).resolve() == exe:
                        return True
                    proc = proc.parent()
            except psutil.NoSuchProcess:
                pass
        raise RuntimeError("Port 8001 occupied / occupé")
    return False

child = None
if not listening():
    env = {k:v for k,v in os.environ.items() if not k.startswith("OPEN_TERMINAL_")}
    env.update(OPEN_TERMINAL_API_KEY_FILE=str(key_file), OPEN_TERMINAL_ENABLE_BROWSER="false",
               OPEN_TERMINAL_ENABLE_AGENTS="false", OPEN_TERMINAL_ENABLE_DESKTOP="false",
               PYTHONUTF8="1", PYTHONSAFEPATH="1", PYTHON_DOTENV_DISABLED="1")
    work = root / "workspace"
    env["PATH"] = os.pathsep.join([str(work / ".venv/Scripts"), str(work / "bin"),
                                   *(p for p in os.get_exec_path() if Path(p).is_absolute()
                                     and not Path(p).resolve().is_relative_to(folder))])
    # Keep a neutral default for other chats. WebUI supplies the project per session.
    cache = root / "data" / "cache"
    cache.mkdir(parents=True, exist_ok=True)
    with (cache / "open-terminal.log").open("ab") as log:
        child = subprocess.Popen([exe, "run", "--isolated", "--host", "127.0.0.1", "--port", "8001",
                                  "--cwd", work if work.is_dir() else root],
                                 stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                                 env=env, creationflags=subprocess.CREATE_NO_WINDOW)
    for _ in range(100):
        if child.poll() is not None:
            raise RuntimeError("See data/cache/open-terminal.log")
        if listening():
            break
        time.sleep(.25)
    else:
        raise TimeoutError("Open Terminal")

if sys.argv[3:] == ["prepare"]:
    sys.exit(0)

session = requests.Session()
session.trust_env = False
session.headers.update({"Authorization":"Bearer " + key, "X-Session-Id":secrets.token_hex(16)})
for method, params in [("POST", {"json":{"path":str(folder)}}), ("GET", {})]:
    response = session.request(method, base + "/files/cwd", timeout=5, allow_redirects=False, **params)
    if response.status_code != 200 or not folder.samefile(response.json()["cwd"]):
        raise RuntimeError("Open Terminal /files/cwd")

# A random same-origin page uses the browser's regular login and the native chat API.
# Never put tokens or project paths in the URL or interpolate unescaped HTML.
static = Path(find_spec("open_webui").origin).parent / "static"
for old in static.glob("basalt-launch-*.html"):
    if time.time() - old.stat().st_mtime > 3600:
        old.unlink(missing_ok=True)
page = static / ("basalt-launch-" + secrets.token_hex(24) + ".html")
chat = dict(title=folder.name or "New Chat", models=[model], machine_id=machine_id,
            working_directory=str(folder), params={}, history=dict(messages={},currentId=None),
            messages=[], files=[], tags=[], timestamp=int(time.time()*1000))
html = """<!doctype html><meta charset=utf-8><title>Basalt Control</title>
<body style="background:#222;color:#eee;font:18px system-ui;padding:3em">Open WebUI…
<script>
(async () => {
 const chat = CHAT_DATA;
 if (Date.now()-chat.timestamp>3600000) throw Error('Relancez / Launch again');
 const headers={'Content-Type':'application/json'};
 if(localStorage.token) headers.Authorization='Bearer '+localStorage.token;
 const r=await fetch('/api/v1/chats/new',{method:'POST',headers,body:JSON.stringify({chat})});
 if(r.status===401 || r.status===403){
   location.replace('/auth?redirect='+encodeURIComponent(location.pathname)); return;
 }
 if(!r.ok) throw Error('Open WebUI HTTP '+r.status);
 const result=await r.json();
 if(!result?.id) throw Error('Chat unavailable / Chat indisponible');
 location.replace('/c/'+encodeURIComponent(result.id));
})().catch(e=>document.body.textContent=e.message);
</script>"""
page.write_text(html.replace("CHAT_DATA",json.dumps(chat).replace("<",r"\u003c")),encoding="utf8")
print(page.name)
