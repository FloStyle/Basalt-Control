use super::*;
use settings::*;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Duration;

pub fn settings_file() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("BasaltControl")
        .join("settings-qwen4.json")
}
pub fn string<'a>(s: &'a Value, k: &str) -> &'a str {
    s[k].as_str().unwrap_or_default()
}
pub fn root(s: &Value) -> &Path {
    Path::new(string(s, "installDir"))
}
pub fn write_backup(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("Dossier manquant")?;
    fs::create_dir_all(parent)?;
    let name = path.file_name().unwrap().to_string_lossy();
    let tmp = parent.join(format!("{name}.{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&tmp)?;
    let res = (|| -> Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        if path.exists() {
            ensure!(!path.is_symlink(), "Lien symbolique refusé.");
            let existing = fs::read(path)?;
            if existing == bytes {
                return Ok(());
            }
            let backup = parent.join(format!("{name}.bak-basalt-control"));
            ensure!(!backup.is_symlink(), "Lien de sauvegarde refusé.");
            fs::write(backup, existing)?;
        }
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if tmp.exists() {
        let _ = fs::remove_file(tmp);
    }
    res
}
pub fn api(s: &Value, path: &str, body: Option<Value>) -> Result<Value, String> {
    fn perform(s: &Value, path: &str, body: Option<Value>) -> Result<Value> {
        static CLIENT: std::sync::OnceLock<reqwest::blocking::Client> = std::sync::OnceLock::new();
        let http = CLIENT.get_or_init(|| {
            reqwest::blocking::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(1))
                .build()
                .unwrap()
        });
        let url = format!("{}{path}", network::url(s, network::control_route(path))?);
        let mut req = match body {
            Some(v) => {
                http.post(url)
                    .json(&v)
                    .timeout(Duration::from_secs(if path == "/v1/unload" {
                        8
                    } else {
                        600
                    }))
            }
            None => http.get(url).timeout(Duration::from_millis(2200)),
        };
        let key = string(s, "apiKeyFile");
        if !key.is_empty() {
            req = req.bearer_auth(fs::read_to_string(key)?.trim())
        }
        let response = req.send()?;
        ensure!(
            response.status().is_success(),
            "Réponse HTTP {}",
            response.status()
        );
        Ok(response.json()?)
    }
    perform(s, path, body).map_err(|e| e.to_string())
}
fn base(s: &Value) -> Result<String> {
    network::url(s, false)
}
fn start(s: &Value) -> Result<Value> {
    advanced::check(s)?;
    let dir = root(s);
    ensure!(
        process::find(dir, false)?.is_empty(),
        "Cette installation est déjà active."
    );
    let check = std::net::TcpListener::bind(network::endpoint(s, false)?)
        .context("Le port demandé est déjà utilisé")?;
    let cfg = dir.join(CONFIG);
    let home = dir.join("home");
    fs::create_dir_all(&home)?;
    let exe = dir.join("bin\\basalt.exe");
    let log_file = dir.join("server-control.log");
    if log_file.exists() {
        fs::copy(&log_file, dir.join("server-control.log.bak-basalt-control"))?;
    }
    write_backup(&cfg, &serde_json::to_vec_pretty(&config(s))?)?;
    let log = fs::File::create(&log_file)?;
    let mut cmd = Command::new(exe);
    cmd.current_dir(dir)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env_remove("ELECTRON_RUN_AS_NODE")
        .args(["serve", "--config"])
        .arg(&cfg)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    let key = string(s, "apiKeyFile");
    if !key.is_empty() {
        cmd.arg("--api-key-file").arg(key);
    }
    drop(check);
    let mut child = cmd.spawn().context("Impossible de lancer basalt.exe")?;
    std::thread::sleep(Duration::from_millis(700));
    if let Some(code) = child.try_wait()? {
        bail!("Basalt s’est arrêté ({code}). Consulte le journal server-control.log.")
    }
    Ok(json!({"pid":child.id()}))
}
fn status(mut s: Value) -> Result<Value> {
    let procs = process::find(root(&s), false)?;
    let summary = metrics::metrics(&s, !procs.is_empty());
    let runtime = if upstream::active(&s) {
        upstream::effective(&s).unwrap_or_default()
    } else {
        s.clone()
    };
    s["webDisabled"] = json!(runtime["extra"]["server"]["no-ui"] == true);
    s["traceEnabled"] = json!(
        runtime["extra"]["engine"]["trace-ring"].is_number()
            || runtime["extra"]["engine"]["trace-ring"] == true
            || runtime["extra"]["server"]["debug"] == true
    );
    s["apiEndpoint"] = json!(
        network::endpoint(&runtime, false)
            .ok()
            .map(|addr| format!("http://{addr}/v1"))
    );
    s["pids"] = json!(procs.iter().map(|p| p.pid).collect::<Vec<_>>());
    s["startedAt"] = json!(procs.iter().map(|p| p.started).min());
    s["available"] = json!(available(root(&s)));
    s["configFile"] = json!(root(&s).join(CONFIG));
    s["command"] = json!(format!(
        r"bin\basalt.exe serve --config {CONFIG}{}",
        if string(&s, "apiKeyFile").is_empty() {
            String::new()
        } else {
            format!(" --api-key-file \"{}\"", string(&s, "apiKeyFile"))
        }
    ));
    apply_presets(&mut s);
    s.as_object_mut()
        .unwrap()
        .extend(summary.as_object().unwrap().clone());
    Ok(s)
}
pub fn english() -> bool {
    fs::read_to_string(settings_file().with_file_name("language.txt"))
        .is_ok_and(|s| s.trim() == "en")
}
pub fn handle(a: &str, b: &Value, owner: isize) -> Result<Value> {
    if a == "language" {
        let lang = string(b, "lang");
        ensure!(matches!(lang, "fr" | "en"), "FR / EN");
        write_backup(
            &settings_file().with_file_name("language.txt"),
            lang.as_bytes(),
        )?;
        return Ok(json!({"lang":lang}));
    }
    let mut s = read()?;
    match a {
        "status" => status(s),
        "import" => {
            let Some(path) = export_config::choose_path(owner, true)? else {
                return Ok(json!({"cancelled":true}));
            };
            Ok(json!({"raw":upstream::import(&path)?}))
        }
        "export" => export_config::dialog(&s, b, owner),
        "check" => {
            advanced::check(&with_draft(&s, b)?)?;
            Ok(json!({"valid":true}))
        }
        "scan" => {
            ensure!(root(b).is_absolute(), "Chemin absolu requis.");
            Ok(json!({"available":available(root(b))}))
        }
        "settings" | "presets" => {
            if a == "settings" {
                ensure!(
                    process::find(root(&s), false)?.is_empty(),
                    "Arrête le serveur avant de modifier les réglages."
                );
                s = with_draft(&s, b)?;
                advanced::check(&s)?;
                ensure!(
                    process::find(root(&s), false)?.is_empty(),
                    "Un serveur tourne déjà dans ce dossier."
                );
            } else {
                if b["action"] == "save" {
                    advanced::check(&with_draft(&s, b)?)?;
                }
                edit_preset(&mut s, b)?
            }
            write_backup(&settings_file(), &serde_json::to_vec_pretty(&s)?)?;
            apply_presets(&mut s);
            Ok(s)
        }
        "start" => start(&s),
        "stop" => {
            let cfg = config(&s);
            if !process::find(root(&s), false)?.is_empty() {
                for row in cfg["models"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|x| x.get("model").is_some())
                {
                    if cfg["engine"]["expert-profile-save"].is_string()
                        || row["expert-profile-save"].is_string()
                    {
                        // Allow an idle engine to persist its learned placement before termination.
                        let body = row
                            .get("alias")
                            .map(|a| json!({"model":a}))
                            .unwrap_or_else(|| json!({}));
                        let _ = api(&s, "/v1/unload", Some(body));
                    }
                }
            }
            process::stop(root(&s))?;
            Ok(json!({}))
        }
        "copy" => {
            arboard::Clipboard::new()?.set_text(format!("{}/v1", base(&s)?))?;
            Ok(json!({}))
        }
        "trace" => {
            ensure!(
                !process::find(root(&s), false)?.is_empty(),
                "Serveur inactif."
            );
            api(&s, "/v1/trace", Some(json!({}))).map_err(|e| anyhow::anyhow!("{e}"))
        }
        "open" => {
            ensure!(
                (if upstream::active(&s) {
                    upstream::effective(&s)?["extra"]["server"]["no-ui"] != true
                } else {
                    s["extra"]["server"]["no-ui"] != true
                }),
                "Interface web désactivée."
            );
            let explorer = PathBuf::from(env::var_os("SystemRoot").context("Windows introuvable")?)
                .join("explorer.exe");
            Command::new(explorer)
                .arg(format!("{}/", network::url(&s, true)?))
                .spawn()?;
            Ok(json!({}))
        }
        "load" => {
            let model = string(b, "model");
            ensure!(
                config(&s)["models"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|m| m["alias"]
                        .as_str()
                        .or_else(|| Path::new(string(m, "model")).file_stem()?.to_str())
                        == Some(model)),
                "Modèle inconnu."
            );
            ensure!(
                !process::find(root(&s), false)?.is_empty(),
                "Serveur inactif."
            );
            api(&s, "/v1/load", Some(json!({"model":model})))
                .map_err(|e| anyhow::anyhow!("Chargement refusé. {e}"))
        }
        _ => bail!("Action non reconnue."),
    }
}

#[cfg(test)]
mod independent {
    use super::*;
    #[test]
    fn private_state() {
        let local = PathBuf::from(env::var_os("LOCALAPPDATA").unwrap());
        assert_eq!(
            settings_file(),
            local.join("BasaltControl").join("settings-qwen4.json")
        );
        assert_eq!(CONFIG, "basalt-control-config.json");
    }
}
