//! Windows Save As for an independent, runnable Basalt configuration.
use super::*;
use std::io::Write;
use std::os::windows::ffi::OsStringExt;
use windows_sys::Win32::{
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
    UI::Controls::Dialogs::*,
};

pub(crate) fn choose_path(owner: isize, open: bool) -> Result<Option<PathBuf>> {
    let mut buffer = vec![0u16; 32768];
    let name = "basalt-config.json".encode_utf16().collect::<Vec<_>>();
    buffer[..name.len()].copy_from_slice(&name);
    let title = if open {
        if crate::app::english() {
            "Open Basalt configuration\0"
        } else {
            "Ouvrir la configuration Basalt\0"
        }
    } else if crate::app::english() {
        "Export Basalt configuration\0"
    } else {
        "Exporter la configuration Basalt\0"
    }
    .encode_utf16()
    .collect::<Vec<_>>();
    let filter = if crate::app::english() {
        "Basalt configuration (*.json)\0*.json\0\0"
    } else {
        "Configuration Basalt (*.json)\0*.json\0\0"
    }
    .encode_utf16()
    .collect::<Vec<_>>();
    let ext = "json\0".encode_utf16().collect::<Vec<_>>();
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner as _,
        lpstrTitle: title.as_ptr(),
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrDefExt: ext.as_ptr(),
        Flags: OFN_EXPLORER
            | OFN_ENABLESIZING
            | (if open {
                OFN_FILEMUSTEXIST
            } else {
                OFN_OVERWRITEPROMPT
            })
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_NOTESTFILECREATE
            | OFN_HIDEREADONLY,
        ..Default::default()
    };
    // The dialog runs on its own worker thread. Keep all UTF-16 buffers alive
    // until the modal dialog returns, and distinguish Cancel from native errors.
    let (ok, code) = unsafe {
        let hr = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        ensure!(
            hr >= 0,
            "Initialisation du dialogue Windows impossible ({hr:#x})."
        );
        let ok = if open {
            GetOpenFileNameW(&mut ofn)
        } else {
            GetSaveFileNameW(&mut ofn)
        } != 0;
        let code = if ok { 0 } else { CommDlgExtendedError() };
        CoUninitialize();
        (ok, code)
    };
    ensure!(
        code == 0,
        "Impossible d’ouvrir la fenêtre d’export ({code:#x})."
    );
    if !ok {
        return Ok(None);
    }
    let n = buffer
        .iter()
        .position(|&x| x == 0)
        .context("Nom de fichier trop long")?;
    Ok(Some(std::ffi::OsString::from_wide(&buffer[..n]).into()))
}
fn prepare(saved: &Value, body: &Value) -> Result<(Value, Vec<u8>)> {
    let s = settings::with_draft(saved, body)?;
    settings::validate(&s)?;
    let config = advanced::absolute_config(&s)?;
    // Only the engine configuration is exported. Never copy credentials, API
    // key paths, presets or other control-panel state to a user-selected file.
    Ok((s, serde_json::to_vec_pretty(&config)?))
}
pub(crate) fn normalized(path: &Path) -> Result<String> {
    let p = std::path::absolute(path)?;
    let full = if p.try_exists()? {
        p.canonicalize()?
    } else {
        let Some(parent) = p.parent() else {
            bail!("Chemin invalide.")
        };
        parent
            .canonicalize()
            .unwrap_or_else(|_| parent.to_owned())
            .join(p.file_name().context("Nom manquant")?)
    };
    Ok(full.to_string_lossy().to_lowercase())
}
fn protect(path: &Path, saved: &Value, draft: &Value) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json")),
        "Choisis un fichier .json."
    );
    ensure!(
        !path.is_symlink(),
        "Choisis un fichier sans lien symbolique."
    );
    let name = path
        .file_name()
        .context("Nom de fichier manquant")?
        .to_string_lossy();
    ensure!(!name.contains(':'), "Nom de fichier invalide.");
    let dest = normalized(path)?;
    let mut files = vec![
        settings_file(),
        settings_file().with_file_name("last-run.json"),
        settings_file().with_file_name("settings.json"),
        settings_file().with_file_name("settings-ud.json"),
    ];
    for s in [saved, draft] {
        files.push(root(s).join(settings::CONFIG));
        if !string(s, "apiKeyFile").is_empty() {
            files.push(PathBuf::from(string(s, "apiKeyFile")))
        }
    }
    for file in files {
        ensure!(
            dest != normalized(&file)?,
            "Ce fichier est utilisé par le panneau ou par Basalt. Choisis un autre nom."
        );
    }
    Ok(())
}
fn save_to(
    saved: &Value,
    body: &Value,
    choose: impl FnOnce() -> Result<Option<PathBuf>>,
) -> Result<Value> {
    let (draft, bytes) = prepare(saved, body)?;
    let Some(path) = choose()? else {
        return Ok(json!({"cancelled":true}));
    };
    protect(&path, saved, &draft)?;
    let dir = path.parent().context("Dossier d’export introuvable")?;
    let temp = dir.join(format!(".basalt-export-{}.tmp", std::process::id()));
    let mut f = fs::File::create_new(&temp).context("Impossible de créer le fichier temporaire")?;
    let result = (|| -> Result<()> {
        f.write_all(&bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&temp, &path).context("Impossible d’enregistrer la configuration")?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result?;
    Ok(json!({"cancelled":false,"path":path}))
}
pub fn dialog(saved: &Value, body: &Value, owner: isize) -> Result<Value> {
    advanced::check(&settings::with_draft(saved, body)?)?;
    save_to(saved, body, || choose_path(owner, false))
}
pub fn cli(path: &Path) -> Result<()> {
    let saved = settings::read()?;
    advanced::check(&saved)?;
    let (_, bytes) = prepare(&saved, &json!({}))?;
    protect(path, &saved, &saved)?;
    fs::File::create_new(path)?.write_all(&bytes)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(name: &str, run: impl FnOnce(&Path, &Value)) {
        let dir = env::temp_dir().join(format!(
            "basalt-panel-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("bin")).unwrap();
        fs::create_dir(dir.join("models")).unwrap();
        fs::write(dir.join("bin/basalt.exe"), "").unwrap();
        fs::write(dir.join("models/Qwen4-35B-A3B-é.basalt"), "").unwrap();
        fs::write(dir.join("secret.json"), "faux-secret").unwrap();
        fs::write(dir.join(settings::CONFIG), "origine").unwrap();
        let mut s = settings::defaults();
        s["installDir"] = json!(&dir);
        s["apiKeyFile"] = json!(dir.join("secret.json"));
        s["models"] = json!(["Qwen4-35B-A3B-é.basalt"]);
        run(&dir, &s);
        assert_eq!(
            fs::read_to_string(dir.join(settings::CONFIG)).unwrap(),
            "origine"
        );
        assert_eq!(
            fs::read_to_string(dir.join("secret.json")).unwrap(),
            "faux-secret"
        );
        fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn draft_export_preserves_active_and_omits_secrets() {
        fixture("draft", |dir, s| {
            let path = dir.join("copie.json");
            fs::write(&path, "remplacer").unwrap();
            let reply = save_to(s, &json!({"maxContext":262144,"port":8090}), || {
                Ok(Some(path.clone()))
            })
            .unwrap();
            assert_eq!(reply["path"], json!(path));
            let out = fs::read_to_string(&path).unwrap();
            assert!(!out.contains("secret"));
            let c: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(c["models"][0]["max-context"], 262144);
            assert_eq!(c["server"]["port"], 8090);
            let model = Path::new(string(&c["models"][0], "model"));
            assert!(model.is_absolute() && model.is_file());
            assert_eq!(s["port"], 8082);
        })
    }
    #[test]
    fn cancel_or_invalid_draft_writes_nothing() {
        fixture("cancel", |dir, s| {
            let count = || fs::read_dir(dir).unwrap().count();
            let before = count();
            assert_eq!(
                save_to(s, &json!({}), || Ok(None)).unwrap()["cancelled"],
                true
            );
            assert!(
                save_to(s, &json!({"maxContext":null}), || panic!(
                    "invalid form showed dialog"
                ))
                .is_err()
            );
            assert!(
                save_to(s, &json!({"models":[]}), || panic!(
                    "empty form showed dialog"
                ))
                .is_err()
            );
            assert_eq!(before, count());
        })
    }
    #[test]
    fn active_paths_are_refused() {
        fixture("guard", |dir, s| {
            for p in [
                dir.join("BASALT-CONTROL-CONFIG.JSON"),
                dir.join("secret.json"),
                dir.join("bad.exe"),
            ] {
                assert!(save_to(s, &json!({}), || Ok(Some(p))).is_err());
            }
            assert!(protect(&settings_file(), s, s).is_err());
        })
    }
}
