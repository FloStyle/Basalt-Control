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
fn command(h: HANDLE) -> Option<String> {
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
        Some(
            String::from_utf16_lossy(chars)
                .replace('"', "")
                .replace('/', "\\")
                .to_lowercase(),
        )
    }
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
