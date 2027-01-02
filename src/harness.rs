//! Open the selected client only after verifying the local server and its saved configuration.
use super::*;
use std::os::windows::{ffi::OsStringExt, process::CommandExt};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::{Foundation::HWND, System::Com::*, UI::Shell::*};
use windows::core::HSTRING;

fn tr(en: &'static str, fr: &'static str) -> &'static str {
    if english() { en } else { fr }
}
pub fn pick_folder(owner: isize) -> Result<Option<PathBuf>> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    // Called on a fresh worker, with the launcher as the modal owner.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _apt = Apartment;
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetTitle(&HSTRING::from(tr(
            "Choose a project folder",
            "Choisir un dossier de projet",
        )))?;
        dialog.SetOptions(
            dialog.GetOptions()?
                | FOS_PICKFOLDERS
                | FOS_FORCEFILESYSTEM
                | FOS_PATHMUSTEXIST
                | FOS_DONTADDTORECENT,
        )?;
        if let Err(e) = dialog.Show(Some(HWND(owner as _))) {
            if e.code().0 as u32 == 0x800704c7 {
                return Ok(None);
            }
            return Err(e.into());
        }
        let p = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let folder = PathBuf::from(std::ffi::OsString::from_wide(p.as_wide()));
        CoTaskMemFree(Some(p.0.cast()));
        Ok(Some(folder))
    }
}
#[derive(Debug)]
struct Profile<'a> {
    alias: &'a str,
    effort: &'a str,
    ctx: u64,
    provider: &'static str,
    preset: &'static str,
}
fn profile(cfg: &Value) -> Result<Profile<'_>> {
    let bad = tr(
        "Select a saved Qwen4 xhigh or Nano low quick profile.",
        "Choisis un profil rapide enregistré Qwen4 xhigh ou Nano low.",
    );
    let m = &cfg["models"][0];
    ensure!(cfg["models"].as_array().is_some_and(|v| v.len() == 1), bad);
    let alias = string(m, "alias");
    let effort = string(m, "reasoning-effort");
    let ctx = m["max-context"].as_u64().unwrap_or_default();
    let file = Path::new(string(m, "model"))
        .file_name()
        .and_then(|x| x.to_str())
        .unwrap_or_default();
    let (provider, preset) = match (file, alias, ctx, effort) {
        ("Qwen4-35B-A3B-NVFP4.basalt", "Qwen4-35B-A3B-NVFP4", 524288, "xhigh") => {
            ("basalt", "basalt-qwen4-512k")
        }
        ("Qwen4-35B-A3B-NVFP4.basalt", "Qwen4-35B-A3B-NVFP4", 262144, "xhigh") => {
            ("basalt-256", "basalt-qwen4-256k")
        }
        ("Mistral-5-Nano-Preview-MXFP4.basalt", "nano", 262144, "low") => {
            ("basalt-nano", "basalt-nano-256k")
        }
        _ => bail!(bad),
    };
    Ok(Profile {
        alias,
        effort,
        ctx,
        provider,
        preset,
    })
}
fn path(key: &str) -> Result<PathBuf> {
    Ok(PathBuf::from(
        env::var_os(key).context("Windows profile unavailable")?,
    ))
}
fn location(key: &str, fallback: PathBuf) -> Result<PathBuf> {
    let candidate = env::var_os(key).map(PathBuf::from).unwrap_or(fallback);
    ensure!(
        candidate.is_absolute(),
        "{key}: absolute path required / chemin absolu requis"
    );
    Ok(candidate)
}
fn webui_home(s: &Value) -> Result<PathBuf> {
    location(
        "BASALT_WEBUI_HOME",
        root(s).parent().context("Open WebUI")?.join("open-webui"),
    )
}
fn dsh_home() -> Result<PathBuf> {
    location("BASALT_DSH_HOME", path("USERPROFILE")?.join(".dsh"))
}
fn claude(exe: &Path, folder: &Path, p: &Profile, url: &str, key: Option<String>) -> Result<()> {
    let home = settings_file().with_file_name("ClaudeCode");
    fs::create_dir_all(&home)?;
    let mut cmd = Command::new(exe);
    for (name, _) in env::vars_os() {
        let k = name.to_string_lossy().to_ascii_uppercase();
        if k.starts_with("ANTHROPIC_") || k.starts_with("CLAUDE") || k == "ELECTRON_RUN_AS_NODE" {
            cmd.env_remove(name);
        }
    }
    for k in [
        "ANTHROPIC_MODEL",
        "ANTHROPIC_DEFAULT_OPUS_MODEL",
        "ANTHROPIC_DEFAULT_SONNET_MODEL",
        "ANTHROPIC_DEFAULT_HAIKU_MODEL",
        "CLAUDE_CODE_SUBAGENT_MODEL",
    ] {
        cmd.env(k, p.alias);
    }
    cmd.current_dir(folder)
        .creation_flags(0x10)
        .env("CLAUDE_CONFIG_DIR", home)
        .env("ANTHROPIC_BASE_URL", url)
        .env("NO_PROXY", "localhost,127.0.0.1,::1")
        .env(
            "ANTHROPIC_API_KEY",
            key.unwrap_or_else(|| "local-basalt-placeholder".into()),
        )
        .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
        .env("CLAUDE_CODE_MAX_CONTEXT_TOKENS", p.ctx.to_string())
        .env("CLAUDE_CODE_EFFORT_LEVEL", p.effort)
        .args([
            "--bare",
            "--setting-sources",
            "user",
            "--strict-mcp-config",
            "--permission-mode",
            "acceptEdits",
            "--model",
            p.alias,
            "--effort",
            p.effort,
        ])
        .spawn()?;
    Ok(())
}
fn dsh(exe: &Path, folder: &Path, p: &Profile) -> Result<()> {
    let dir = dsh_home()?.join("basalt-control");
    fs::create_dir_all(&dir)?;
    let id = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    );
    let msg = json!({"id":id,"cwd":folder,"provider":p.provider,"model":p.alias,"reasoningEffort":p.effort});
    let tmp = dir.join(format!("{id}.tmp"));
    let request = dir.join("request.json");
    fs::write(&tmp, serde_json::to_vec(&msg)?)?;
    fs::rename(tmp, &request)?;
    let result = (|| -> Result<()> {
        Command::new(exe)
            .env_remove("ELECTRON_RUN_AS_NODE")
            .current_dir(exe.parent().unwrap())
            .spawn()?;
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(75) {
            if let Some(reply) = fs::read(dir.join("reply.json"))
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .filter(|v| v["id"] == id)
            {
                ensure!(reply["ok"] == true, "DSH : {}", string(&reply, "error"));
                return Ok(());
            }
            thread::sleep(Duration::from_millis(300));
        }
        bail!(tr(
            "DSH did not confirm the project. Restart DSH and check the focus plugin.",
            "DSH n’a pas confirmé le projet. Redémarre DSH et vérifie le module de sélection."
        ))
    })();
    if fs::read(&request)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .is_some_and(|v| v["id"] == id)
    {
        let _ = fs::remove_file(request);
    }
    result
}
fn prepare_webui(exe: &Path, folder: &Path, p: &Profile, url: &str) -> Result<String> {
    let root = exe
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .context("Open WebUI")?;
    let http = reqwest::blocking::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(2))
        .build()?;
    let ready = || {
        http.get("http://127.0.0.1:3000/api/version")
            .send()
            .and_then(|r| r.error_for_status()?.json::<Value>())
            .is_ok_and(|v| v["version"].is_string())
    };
    let terminal = || {
        let mut cmd = Command::new(exe);
        cmd.current_dir(root)
            .creation_flags(0x08000000)
            .args(["-I", "-c", include_str!("web_terminal.py")])
            .arg(folder)
            .arg(&p.preset);
        cmd
    };
    if !ready() {
        let prepared = terminal().arg("prepare").output()?;
        ensure!(
            prepared.status.success(),
            "{} {}",
            tr(
                "Check Open Terminal and the local machine connection.",
                "Vérifie Open Terminal et la connexion à la machine locale."
            ),
            String::from_utf8_lossy(&prepared.stderr)
                .lines()
                .last()
                .unwrap_or("")
        );

        let temp = root.join("data/cache/tmp");
        fs::create_dir_all(&temp)?;
        ensure!(
            root.join("data/webui.db").is_file() && root.join(".webui_secret_key").is_file(),
            tr(
                "Open WebUI profile storage not found.",
                "Données Open WebUI introuvables."
            )
        );
        let log = fs::File::create(root.join("data/cache/webui.log"))?;
        let mut child=Command::new(exe).current_dir(root).creation_flags(0x08000000)
            .stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log)
            .env("TEMP",&temp).env("TMP",&temp).env("DATABASE_URL","sqlite:///data/webui.db").env("PYTHON_DOTENV_DISABLED","1")
            .env("DATA_DIR",root.join("data")).env("HF_HOME",root.join(".hf-cache"))
            .env("SENTENCE_TRANSFORMERS_HOME",root.join(".hf-cache")).env("PORT","3000")
            .env("OPENAI_API_BASE_URL",format!("{url}/v1")).env("OPENAI_API_KEY","local")
            .env("ENABLE_OLLAMA_API","false").env("ENABLE_VERSION_UPDATE_CHECK","false")
            .args(["-I","-c",r#"import tempfile, os, pathlib
os.environ['WEBUI_SECRET_KEY']=pathlib.Path('.webui_secret_key').read_text(encoding='utf8').strip()
original=tempfile.mkdtemp
tempfile.mkdtemp=lambda suffix=None,prefix=None,dir=None:original(suffix,prefix,None if dir in ('/tmp',chr(92)+'tmp') else dir)
from open_webui import app
app(args=['serve','--host','127.0.0.1','--port','3000'])"#]).spawn()?;
        let start = Instant::now();
        while !ready() {
            ensure!(
                child.try_wait()?.is_none() && start.elapsed() < Duration::from_secs(150),
                tr(
                    "Open WebUI unavailable. Check data/cache/webui.log.",
                    "Open WebUI indisponible. Consulte data/cache/webui.log."
                )
            );
            thread::sleep(Duration::from_millis(800));
        }
    }
    let result = terminal().output()?;
    let name = std::str::from_utf8(&result.stdout)?.trim();
    ensure!(
        result.status.success()
            && name.starts_with("basalt-launch-")
            && name.ends_with(".html")
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-.".contains(&c)),
        "{} {}",
        tr(
            "Check Open Terminal and the local machine connection.",
            "Vérifie Open Terminal et la connexion à la machine locale."
        ),
        String::from_utf8_lossy(&result.stderr)
            .lines()
            .last()
            .unwrap_or("")
    );
    let page = format!("http://127.0.0.1:3000/static/{name}");
    ensure!(
        http.get(page)
            .send()?
            .error_for_status()?
            .text()?
            .contains("working_directory"),
        "Open WebUI /static"
    );
    let temporary = root
        .join(".venv/Lib/site-packages/open_webui/static")
        .join(name);
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(3600));
        let _ = fs::remove_file(temporary);
    });
    Ok(format!("http://localhost:3000/static/{name}"))
}
fn webui(exe: &Path, folder: &Path, p: &Profile, url: &str) -> Result<()> {
    let target = prepare_webui(exe, folder, p, url)?;
    Command::new(path("SystemRoot")?.join("explorer.exe"))
        .arg(target)
        .spawn()?;
    Ok(())
}
pub fn launch(s: &Value, b: &Value) -> Result<Value> {
    let folder = Path::new(string(b, "folder"));
    ensure!(
        folder.is_absolute() && folder.is_dir(),
        tr(
            "Project folder unavailable.",
            "Dossier du projet indisponible."
        )
    );
    ensure!(!upstream::active(s), "Mode guidé / Guided mode");
    settings::validate(s)?;
    let cfg = settings::config(s);
    let p = profile(&cfg)?;
    let client = string(b, "client");
    let url = network::url(s, false)?;
    let key = network::api_key(s)?;
    ensure!(
        url == "http://127.0.0.1:8082" && (key.is_none() || client == "claude"),
        tr(
            "Use the local profile on port 8082. Only Claude supports custom keys here.",
            "Utilise le profil local sur le port 8082. Seul Claude accepte une clé personnalisée ici."
        )
    );
    let home = path("USERPROFILE")?;
    let exe = match client {
        "claude" => location("BASALT_CLAUDE_EXE", home.join(".local/bin/claude.exe"))?,
        "dsh" => {
            ensure!(
                dsh_home()?
                    .join("profiles/desktop/node_modules/dsh-basalt-focus/package.json")
                    .is_file(),
                tr(
                    "DSH focus plugin missing.",
                    "Module de sélection DSH absent."
                )
            );
            location(
                "BASALT_DSH_EXE",
                path("LOCALAPPDATA")?.join("Programs/DeepSeek Harness/DeepSeek Harness.exe"),
            )?
        }
        "webui" => webui_home(s)?.join(".venv/Scripts/python.exe"),
        _ => bail!("Unknown client / Client inconnu"),
    };
    ensure!(
        exe.is_file(),
        "{} : {}",
        tr("Missing executable", "Exécutable absent"),
        exe.display()
    );
    if b["draft"].is_object() {
        let saved = app::handle("settings", &b["draft"], 0)?;
        ensure!(
            settings::config(&saved) == cfg,
            "Configuration changed / Configuration modifiée"
        );
    }
    ensure_ready(s, &cfg, &p)?;
    match client {
        "claude" => claude(&exe, folder, &p, &url, key)?,
        "dsh" => dsh(&exe, folder, &p)?,
        _ => webui(&exe, folder, &p, &url)?,
    }
    Ok(json!({}))
}
fn ensure_ready(s: &Value, cfg: &Value, p: &Profile) -> Result<()> {
    if process::find(root(s), false)?.is_empty() {
        app::start(s)?;
    }
    let running: Value = serde_json::from_slice(&fs::read(root(s).join(settings::CONFIG))?)?;
    ensure!(
        &running == cfg,
        tr(
            "Restart Basalt with the selected profile.",
            "Redémarre Basalt avec le profil choisi."
        )
    );
    let start = Instant::now();
    loop {
        if api(s, "/health", None).is_ok_and(|v| v["loaded"] == true)
            && api(s, "/v1/models", None).is_ok_and(|v| {
                v["data"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|m| m["id"] == p.alias))
            })
        {
            break;
        }
        ensure!(
            start.elapsed() < Duration::from_secs(180)
                && !process::find(root(s), false)?.is_empty(),
            tr(
                "Basalt did not load the expected model. Check the log.",
                "Basalt n’a pas chargé le modèle attendu. Consulte le journal."
            )
        );
        thread::sleep(Duration::from_millis(750));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_profiles() {
        let mut v = json!({"models":[{"model":"models/Qwen4-35B-A3B-NVFP4.basalt","alias":"Qwen4-35B-A3B-NVFP4","max-context":524288,"reasoning-effort":"xhigh"}]});
        assert_eq!(profile(&v).unwrap().provider, "basalt");
        v["models"][0]["max-context"] = json!(262144);
        assert_eq!(profile(&v).unwrap().provider, "basalt-256");
        v["models"][0]["reasoning-effort"] = json!("low");
        assert!(profile(&v).is_err());
        v["models"][0]["alias"] = json!("nano");
        v["models"][0]["model"] = json!("models/Mistral-5-Nano-Preview-MXFP4.basalt");
        assert_eq!(profile(&v).unwrap().provider, "basalt-nano");
    }

    #[test]
    fn installed_profiles() {
        let Ok(dir) = env::var("BASALT_HOME") else {
            return;
        };
        let mut s = settings::defaults();
        s["installDir"] = json!(dir);
        s["modelOverrides"]["Mistral-5-Nano-Preview-MXFP4.basalt"] = json!({"alias":"nano"});
        let ps = settings::merge(&s);
        for (i, key) in [
            "basalt",
            "basalt-256",
            "basalt-nano",
            "basalt-256",
            "basalt-nano",
        ]
        .iter()
        .enumerate()
        {
            settings::profile(&mut s, &ps[i]);
            let cfg = settings::config(&s);
            assert_eq!(profile(&cfg).unwrap().provider, *key);
            if root(&s)
                .join("models")
                .join(string(&ps[i], "modelFile"))
                .is_file()
            {
                advanced::check(&s).unwrap();
            }
        }
    }
    #[test]
    fn explicit_webui_smoke() {
        if env::var("BASALT_RUN_WEBUI_SMOKE").as_deref() != Ok("1") {
            return;
        }
        let s = settings::read().unwrap();
        let cfg = settings::config(&s);
        let profile = profile(&cfg).unwrap();
        let home = webui_home(&s).unwrap();
        let target = prepare_webui(
            &home.join(".venv/Scripts/python.exe"),
            &home.join("workspace"),
            &profile,
            "http://127.0.0.1:8082",
        )
        .unwrap();
        let file = target
            .strip_prefix("http://localhost:3000/static/")
            .unwrap();
        fs::remove_file(
            home.join(".venv/Lib/site-packages/open_webui/static")
                .join(file),
        )
        .unwrap();
    }
    #[test]
    fn explicit_local_smoke() {
        if env::var("BASALT_RUN_LOCAL_SMOKE").as_deref() != Ok("1") {
            return;
        }
        let s = settings::read().unwrap();
        let cfg = settings::config(&s);
        let p = profile(&cfg).unwrap();
        assert_eq!(p.provider, "basalt");
        assert!(process::find(root(&s), false).unwrap().is_empty());
        let res = ensure_ready(&s, &cfg, &p).and_then(|_| ensure_ready(&s, &cfg, &p));
        let stopped = app::handle("stop", &Value::Null, 0);
        res.unwrap();
        stopped.unwrap();
    }
}
