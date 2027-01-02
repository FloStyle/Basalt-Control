use anyhow::{Result, ensure};
use std::path::Path;
use windows_sys::Win32::{
    Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE},
    System::{Diagnostics::ToolHelp::*, Threading::*},
};
struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationProcess(
        process: HANDLE,
        class: u32,
        buffer: *mut core::ffi::c_void,
        size: u32,
        returned: *mut u32,
    ) -> i32;
}
// Windows 10+ ProcessCommandLineInformation contains a UNICODE_STRING pointing into this same allocation.
fn raw_command(h: HANDLE) -> Option<String> {
    #[repr(C)]
    struct Header {
        len: u16,
        max: u16,
        ptr: *const u16,
    }
    let mut buffer = vec![0usize; 16384];
    let size = std::mem::size_of_val(buffer.as_slice());
    let mut used = 0;
    unsafe {
        if NtQueryInformationProcess(h, 60, buffer.as_mut_ptr().cast(), size as u32, &mut used) != 0
            || (used as usize) < std::mem::size_of::<Header>()
        {
            return None;
        }
        let hdr = &*buffer.as_ptr().cast::<Header>();
        let offset = (hdr.ptr as usize).checked_sub(buffer.as_ptr() as usize)?;
        if offset > size || offset % 2 != 0 || hdr.len as usize > size - offset || hdr.len % 2 != 0
        {
            return None;
        }
        let chars = std::slice::from_raw_parts(
            buffer.as_ptr().cast::<u16>().add(offset / 2),
            hdr.len as usize / 2,
        );
        String::from_utf16(chars).ok()
    }
}
fn command(h: HANDLE) -> Option<String> {
    Some(
        raw_command(h)?
            .replace('"', "")
            .replace('/', "\\")
            .to_lowercase(),
    )
}
fn belongs(exe: &str, cmd: &str, expected: &str) -> bool {
    if exe == expected {
        return cmd
            .strip_prefix(expected)
            .is_some_and(|tail| tail.split_whitespace().next() == Some("serve"));
    }
    exe.ends_with("\\python.exe")
        && cmd.contains(" -m serve.server ")
        && format!("{cmd} ").contains(&format!(" --engine-bin {expected} "))
}
pub struct Proc {
    pub pid: u32,
    pub started: u64,
    parent: u32,
    handle: Owned,
}
pub fn find(dir: &Path, kill: bool) -> Result<Vec<Proc>> {
    let expected = dir
        .join("bin\\basalt.exe")
        .to_string_lossy()
        .replace('/', "\\")
        .to_lowercase();
    let mut list = vec![];
    let mut engine = vec![];
    unsafe {
        let snap = Owned(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0));
        ensure!(
            snap.0 != INVALID_HANDLE_VALUE,
            "Lecture des processus impossible."
        );
        let mut row: PROCESSENTRY32W = std::mem::zeroed();
        row.dwSize = std::mem::size_of_val(&row) as u32;
        let mut ok = Process32FirstW(snap.0, &mut row);
        while ok != 0 {
            let item = row;
            ok = Process32NextW(snap.0, &mut row);
            let name = String::from_utf16_lossy(item.szExeFile.split(|&v| v == 0).next().unwrap())
                .to_lowercase();
            if name != "basalt.exe" && name != "python.exe" {
                continue;
            }
            let pid = item.th32ProcessID;
            let h = Owned(OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | if kill { PROCESS_TERMINATE } else { 0 },
                0,
                pid,
            ));
            if h.0.is_null() {
                continue;
            }
            let mut path = [0u16; 2048];
            let mut n = path.len() as u32;
            if QueryFullProcessImageNameW(h.0, 0, path.as_mut_ptr(), &mut n) == 0 {
                continue;
            }
            let exe = String::from_utf16_lossy(&path[..n as usize]).to_lowercase();
            if name == "basalt.exe" && exe != expected {
                continue;
            }
            let mut times: [FILETIME; 4] = std::mem::zeroed();
            if GetProcessTimes(
                h.0,
                &mut times[0],
                &mut times[1],
                &mut times[2],
                &mut times[3],
            ) == 0
            {
                continue;
            }
            let ticks = (times[0].dwHighDateTime as u64) << 32 | times[0].dwLowDateTime as u64;
            let p = Proc {
                pid,
                parent: item.th32ParentProcessID,
                started: (ticks / 10000).saturating_sub(11644473600000),
                handle: h,
            };
            let cmd = command(p.handle.0).unwrap_or_default();
            if belongs(&exe, &cmd, &expected) {
                list.push(p)
            } else if exe == expected {
                engine.push(p)
            }
        }
        for p in engine {
            if list
                .iter()
                .any(|a| a.pid == p.parent && a.started <= p.started)
            {
                list.push(p)
            }
        }
    }
    Ok(list)
}

// Only accept the unambiguous "serve --config FILE" form. Extra CLI options
// could override the listener, introduce credentials or choose another model.
fn config_path(cmd: &str) -> Option<std::path::PathBuf> {
    use windows::Win32::{
        Foundation::{HLOCAL, LocalFree},
        UI::Shell::CommandLineToArgvW,
    };
    use windows::core::PCWSTR;
    let wide: Vec<u16> = cmd.encode_utf16().chain([0]).collect();
    let mut count = 0;
    // CommandLineToArgvW returns a single allocation containing all arguments.
    // Copy the path before releasing the allocation, including on rejected input.
    unsafe {
        let args = CommandLineToArgvW(PCWSTR(wide.as_ptr()), &mut count);
        if args.is_null() {
            return None;
        }
        let path = (|| {
            if count != 4
                || (*args.add(1)).to_string().ok()? != "serve"
                || (*args.add(2)).to_string().ok()? != "--config"
            {
                return None;
            }
            Some(std::path::PathBuf::from((*args.add(3)).to_string().ok()?))
        })();
        let _ = LocalFree(Some(HLOCAL(args.cast())));
        path
    }
}

fn monitor_fields(cfg: &serde_json::Value) -> Option<serde_json::Value> {
    use serde_json::json;
    let srv = &cfg["server"];
    let port = srv["port"].as_u64()?;
    if !(1024..=65535).contains(&port)
        || srv["host"] != "127.0.0.1"
        || srv
            .as_object()?
            .keys()
            .any(|k| k.contains("key") || k.contains("auth"))
        || srv.get("web-port").is_some()
        || srv.get("web-host").is_some()
    {
        return None;
    }
    let models: Vec<_> = cfg["models"]
        .as_array()?
        .iter()
        .map(|m| json!({"alias":m["alias"].as_str()}))
        .collect();
    Some(json!({"server":{"host":"127.0.0.1","port":port},"models":models}))
}

// Windows keeps the "basalt serve" parent around while its Python server and
// engine children run. Distinct process trees must never be merged.
pub fn monitor_config_for(dir: &Path, procs: &[Proc]) -> Option<serde_json::Value> {
    use std::{
        io::Read,
        path::{Component, Prefix},
    };
    let mut roots = procs.iter().filter(|p| {
        !procs
            .iter()
            .any(|a| a.pid == p.parent && a.started <= p.started)
    });
    let first = roots.next()?;
    if roots.next().is_some() {
        return None;
    }
    let path = config_path(&raw_command(first.handle.0)?)?;
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return None;
    };
    if !matches!(prefix.kind(), Prefix::Disk(_))
        || !path.is_absolute()
        || !path.extension()?.eq_ignore_ascii_case("json")
        || path == dir.join(crate::settings::CONFIG)
        || path
            .to_string_lossy()
            .replace('/', "\\")
            .eq_ignore_ascii_case(
                &dir.join(crate::settings::CONFIG)
                    .to_string_lossy()
                    .replace('/', "\\"),
            )
        || path.is_symlink()
    {
        return None;
    }
    let f = std::fs::File::open(path).ok()?;
    const LIMIT: u64 = 1024 * 1024;
    let meta = f.metadata().ok()?;
    if !meta.is_file() || meta.len() > LIMIT {
        return None;
    }
    let mut bytes = vec![];
    f.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    let data = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes);
    monitor_fields(&serde_json::from_slice(data).ok()?)
}

pub fn monitor_config(dir: &Path) -> Option<serde_json::Value> {
    monitor_config_for(dir, &find(dir, false).ok()?)
}

#[test]
fn monitor_external_only() {
    use serde_json::json;
    let cmd = r#""basalt.exe" serve --config "test files\été.json""#;
    assert_eq!(config_path(cmd).unwrap(), Path::new(r"test files\été.json"));
    assert!(config_path(&format!("{cmd} --port 9999")).is_none());
    assert!(config_path(&format!("{cmd} --api-key-file token")).is_none());
    let mut cfg = json!({"server":{"host":"127.0.0.1","port":55123},"models":[{"alias":"nano","model":"private"}]});
    let info = monitor_fields(&cfg).unwrap();
    assert_eq!(info["server"]["port"], 55123);
    assert_eq!(info["models"], json!([{"alias":"nano"}]));
    for (field, value) in [
        ("port", json!(65536)),
        ("host", json!("0.0.0.0")),
        ("api-key-file", json!("x")),
        ("web-port", json!(8089)),
    ] {
        let previous = cfg.clone();
        cfg["server"][field] = value;
        assert!(monitor_fields(&cfg).is_none());
        cfg = previous;
    }
}
pub fn stop(dir: &Path) -> Result<()> {
    let list = find(dir, true)?;
    ensure!(
        !list.is_empty(),
        "Aucun serveur de cette installation n’a été identifié."
    );
    // Keep handles from identification to termination to avoid PID reuse.
    for p in list.iter().rev() {
        unsafe {
            TerminateProcess(p.handle.0, 0);
        }
    }
    for _ in 0..25 {
        if find(dir, false)?.is_empty() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    anyhow::bail!("Certains processus du serveur sont encore actifs.")
}
#[test]
fn own_command() {
    unsafe {
        assert!(
            command(GetCurrentProcess())
                .unwrap()
                .contains("basaltcontrol")
        )
    }
}
#[test]
fn match_only_servers() {
    let exe = r"c:\example\basalt-ada\bin\basalt.exe";
    assert!(belongs(exe, &format!("{exe} serve --config foo"), exe));
    assert!(!belongs(exe, &format!("{exe} doctor"), exe));
    assert!(belongs(
        r"c:\python.exe",
        &format!("python -m serve.server --engine-bin {exe} --config test"),
        exe
    ));
    assert!(!belongs(
        r"c:\python.exe",
        &format!("python -m serve.server --engine-bin {exe}.other --config test"),
        exe
    ));
}
