//! Read-only Basalt monitor.
use regex::Regex;
use serde_json::{Value as V, json};
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

fn ram() -> V {
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: m is initialized, writable, and dwLength describes the entire buffer.
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return V::Null;
    }
    json!({"freeMiB":m.ullAvailPhys >> 20, "totalMiB":m.ullTotalPhys >> 20})
}

fn gpu(metrics: &V) -> V {
    let g = &metrics["hardware"]["gpus"][0];
    if let (Some(used), Some(total)) = (g["mem_used"].as_u64(), g["mem_total"].as_u64()) {
        return json!({"usedMiB":used >> 20, "totalMiB":total >> 20, "utilPct":g["util"]});
    }
    // Optional NVIDIA telemetry. No external process, graphics or CUDA context.
    nvml_memory().unwrap_or(V::Null)
}

fn nvml_memory() -> Option<V> {
    use libloading::os::windows::{LOAD_LIBRARY_SEARCH_SYSTEM32, Library};
    use std::ffi::c_void;
    #[repr(C)]
    #[derive(Default)]
    struct Memory {
        total: u64,
        free: u64,
        used: u64,
    }
    type Device = *mut c_void;
    type Init = unsafe extern "C" fn() -> i32;
    type ByIndex = unsafe extern "C" fn(u32, *mut Device) -> i32;
    type Info = unsafe extern "C" fn(Device, *mut Memory) -> i32;
    static LIB: LazyLock<Option<Library>> = LazyLock::new(|| {
        // Only allow the driver's system copy, never a DLL from the working directory.
        unsafe { Library::load_with_flags("nvml.dll", LOAD_LIBRARY_SEARCH_SYSTEM32).ok() }
    });
    let lib = LIB.as_ref()?;
    // Signatures and repr(C) layout follow nvml.h. Resolve everything before
    // initializing, then balance every successful initialization with shutdown.
    let mut memory = Memory::default();
    let mut device = std::ptr::null_mut();
    unsafe {
        let init = lib.get::<Init>(b"nvmlInit_v2").ok()?;
        let shutdown = lib.get::<Init>(b"nvmlShutdown").ok()?;
        let by_index = lib.get::<ByIndex>(b"nvmlDeviceGetHandleByIndex_v2").ok()?;
        let read = lib.get::<Info>(b"nvmlDeviceGetMemoryInfo").ok()?;
        if init() != 0 {
            return None;
        }
        let ok =
            by_index(0, &mut device) == 0 && !device.is_null() && read(device, &mut memory) == 0;
        shutdown();
        if !ok || memory.used > memory.total || memory.free > memory.total {
            return None;
        }
    }
    Some(json!({"totalMiB":memory.total>>20,"usedMiB":memory.used>>20,"freeMiB":memory.free>>20}))
}

fn log_path(root: &Path) -> PathBuf {
    root.join("server-control.log")
}

// Keep startup warnings as well as current activity without reading multi-GB logs.
fn log_ends(path: &Path) -> std::io::Result<String> {
    let mut f = File::open(path)?;
    let n = f.metadata()?.len();
    const LIMIT: u64 = 65536;
    let mut buf = Vec::new();
    if n > 2 * LIMIT {
        (&mut f).take(LIMIT).read_to_end(&mut buf)?;
        buf.push(b'\n');
        f.seek(SeekFrom::Start(n - LIMIT))?;
        f.take(LIMIT).read_to_end(&mut buf)?;
    } else {
        f.take(n).read_to_end(&mut buf)?;
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn warnings(log: &str) -> (Vec<V>, V) {
    static WARNING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:(\d\d-\d\d \d\d:\d\d:\d\d) )?(?:\[server\]|basalt(?: serve)?:)\s+warning:\s*(.+)$").unwrap()
    });
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+(?:\.\d+)?").unwrap());
    static CUT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"--resident-budget-gib ([\d.]+)(?: is more than the RAM has room for .*: |: limiting the RAM copy target to )([\d.]+) GiB\b").unwrap()
    });
    let mut grouped = std::collections::HashMap::<String, (usize, V)>::new();
    let mut cut = V::Null;
    for (i, line) in log.lines().enumerate() {
        let Some(m) = WARNING.captures(line.trim()) else {
            continue;
        };
        let text = m[2].replace('\u{fffd}', "·");
        if let Some(c) = CUT.captures(&text) {
            cut = json!({"askedGib":c[1].parse::<f64>().ok(),"usedGib":c[2].parse::<f64>().ok()});
        }
        let key = NUMBER.replace_all(&text, "#").into_owned();
        let count = grouped
            .get(&key)
            .and_then(|v| v.1["count"].as_u64())
            .unwrap_or(0)
            + 1;
        grouped.insert(
            key,
            (
                i,
                json!({"text":text,"time":m.get(1).map(|v|v.as_str()),"count":count}),
            ),
        );
    }
    let mut out: Vec<_> = grouped.into_values().collect();
    out.sort_unstable_by_key(|v| v.0);
    (out.into_iter().map(|v| v.1).collect(), cut)
}

fn ratio(n: f64, d: f64) -> Option<f64> {
    (d > 0.0).then(|| n / d)
}
fn num(v: &V) -> f64 {
    v.as_f64().unwrap_or_default()
}
fn rows(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

// A read is reported every few seconds, while generation has a separate rate.
// Never treat a completed request or a stale server log as current activity.
fn log_activity(log: &str) -> V {
    static READ: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\[server\] s\d+ read\s+pp=\d+(?:/\d+)?(?: ([\d.]+)t/s)? \d+s$").unwrap()
    });
    for line in log.lines().rev().take(12).map(str::trim) {
        if line.contains(" done ")
            || line.contains("model unloaded")
            || line.contains("planning weight allocation")
        {
            break;
        }
        if let Some(m) = READ.captures(line) {
            let speed = m.get(1).and_then(|v| v.as_str().parse::<f64>().ok());
            return json!({"state":"reading","prefillTokPerSec":speed});
        }
        if line.starts_with("[server] live |") {
            let speed = line
                .rsplit_once("| total ")
                .and_then(|(_, s)| s.strip_suffix("t/s")?.parse::<f64>().ok());
            return json!({"state":"generating","tokPerSec":speed});
        }
    }
    V::Null
}

fn activity(l: &V, slots: &V, fresh_log: &str) -> V {
    // Basalt returns tok_s=null during prefill. Keep this separate from
    // prefill_tok_s_mean, which can retain its previous value during decode.
    if l.is_object() {
        return json!({"state":l["state"],"phase":l["phase"],"tokPerSec":l["tok_s"],
            "prefillTokPerSec":l["prefill_tok_s_mean"],"queued":num(&l["queued"])});
    }
    if let Some(slots) = slots.as_array() {
        let active = slots.iter().filter(|v| v["is_processing"] == true);
        if active.clone().any(|v| v["state"] == "decoding") {
            return json!({"state":"generating","tokPerSec":active.map(|v| num(&v["tok_s"])).sum::<f64>()});
        }
        if active.clone().any(|v| v["state"] == "prefill") {
            return json!({"state":"reading","prefillTokPerSec":log_activity(fresh_log)["prefillTokPerSec"]});
        }
        return json!({"state":"idle"});
    }
    log_activity(fresh_log)
}

fn log_requests(log: &str) -> (Vec<V>, V) {
    static DONE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\bs(\d+) done\s+pp=(\d+)/(\d+)c\s+([\d.]+)s\s+(?:(\d+)t/s\s+)?tg=(\d+)\s+([\d.]+)t/s(.*)$").unwrap()
    });
    let (mut count, mut generated, mut time, mut fresh, mut read, mut cached) =
        (0, 0., 0., 0., 0., 0.);
    let mut recent = Vec::new();
    for line in log.lines().rev() {
        let Some(m) = DONE.captures(line) else {
            continue;
        };
        let val = |i| {
            m.get(i)
                .and_then(|v| v.as_str().parse::<f64>().ok())
                .unwrap_or_default()
        };
        count += 1;
        generated += val(6);
        time += ratio(val(6), val(7)).unwrap_or_default();
        fresh += val(2) - val(3);
        cached += val(3);
        read += val(4);
        if recent.len() >= 5 {
            continue;
        }
        let field = |key: &str| m[8].split_whitespace().find_map(|s| s.strip_prefix(key));
        let opt =
            |key: &str| field(key).and_then(|v| v.trim_end_matches(['%', 's']).parse::<f64>().ok());
        recent.push(json!({"slot":val(1),"promptTokens":val(2),"cached":val(3),"promptSecs":val(4),
            "promptTokPerSec":m.get(5).map(|_|val(5)).or_else(||ratio(val(2)-val(3),val(4))),"output":val(6),"tokPerSec":val(7),"acceptance":opt("acc="),
            "tokPerStep":opt("dl="),"ttft":opt("ttft="),"hit":opt("hit="),"end":field("end="),"at":null}));
    }
    (
        recent,
        if count > 0 {
            json!({"requests":count,"genTokens":generated,"avgGenTokPerSec":ratio(generated,time),
        "cachedTokens":cached,"promptTokens":fresh+cached,"avgPromptTokPerSec":ratio(fresh,read)})
        } else {
            V::Null
        },
    )
}

fn totals(reqs: &[V]) -> V {
    if reqs.is_empty() {
        return V::Null;
    }
    let sum = |key: &str| reqs.iter().map(|r| num(&r[key])).sum::<f64>();
    let secs = reqs
        .iter()
        .map(|r| ratio(num(&r["output_tokens"]), num(&r["decode_tok_s"])).unwrap_or_default())
        .sum();
    json!({"requests":reqs.len(),"genTokens":sum("output_tokens"),"promptTokens":sum("prompt_tokens"),
        "cachedTokens":sum("reused"),"avgGenTokPerSec":ratio(sum("output_tokens"),secs),
        "avgPromptTokPerSec":ratio(sum("prompt_tokens")-sum("reused"),sum("prompt_ms")/1000.),
        "draftAcceptance":ratio(sum("drafts_accepted"),sum("drafts_offered"))})
}

fn recent(reqs: &[V]) -> Vec<V> {
    // Basalt 0.12 supplies request start and duration. Prefer its actual completion time to a polling estimate.
    reqs.iter().take(5).map(|r|{
        let secs=num(&r["prompt_ms"])/1000.;
        let at=r["time"].as_f64().map(|t|((t+num(&r["duration_s"]))*1000.) as u64);
        json!({"slot":r["slot"],"promptTokens":r["prompt_tokens"],"cached":r["reused"],"promptSecs":secs,
            "promptTokPerSec":ratio(num(&r["prompt_tokens"])-num(&r["reused"]),secs),
            "output":r["output_tokens"],"tokPerSec":r["decode_tok_s"],
            "acceptance":ratio(100.*num(&r["drafts_accepted"]),num(&r["drafts_offered"])),
            "tokPerStep":r["draft_len"],"ttft":r["ttft_s"],"hit":r["hit_rate"].as_f64().map(|v|v*100.),
            "end":r["finish"],"at":at})
    }).collect()
}

fn last_run(engine: &V, running: bool) -> V {
    static CACHE: Mutex<Option<(PathBuf, u64, V)>> = Mutex::new(None);
    let file = crate::settings_file().with_file_name("last-run.json");
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if cache.as_ref().is_some_and(|c| c.0 != file) {
        *cache = None;
    }
    let (path, saved, old) = cache.get_or_insert_with(|| {
        let old = fs::read(&file)
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or(V::Null);
        (file, 0, old)
    });
    if running && !engine.is_null() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        *old = json!({"engine":engine,"at":now});
        if now.saturating_sub(*saved) >= 30000 {
            *saved = now;
            let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
            if fs::write(&tmp, old.to_string()).is_ok() {
                let _ = fs::rename(tmp, path);
            }
        }
    }
    old.clone()
}

pub fn metrics(s: &V, running: bool) -> V {
    let get = |path: &str| crate::api(s, path, None).unwrap_or(V::Null);
    let (health, slots, metrics, list) = if running {
        std::thread::scope(|scope| {
            let h = scope.spawn(|| get("/health"));
            let a = scope.spawn(|| get("/slots"));
            let l = scope.spawn(|| get("/v1/models"));
            let m = get("/metrics");
            (
                h.join().unwrap_or_default(),
                a.join().unwrap_or_default(),
                m,
                l.join().unwrap_or_default(),
            )
        })
    } else {
        Default::default()
    };
    let served: Vec<_> = rows(&list["data"])
        .iter()
        .map(|m| {
            let st = &m["status"];
            json!({"id":m["id"],"status":st["value"].as_str().or(st.as_str()),"error":st["error"]})
        })
        .collect();
    let loaded = health["loaded"] == true || served.iter().any(|m| m["status"] == "loaded");
    let loading = health["loading"] == true;
    let state = if !health.is_null() && loaded && !loading {
        "ready"
    } else if running || loading {
        "loading"
    } else {
        "stopped"
    };
    let slot_list:Vec<_>=rows(&slots).iter().map(|v|json!({
        "id":v["id"],"state":v["state"],"processing":v["is_processing"]==true,"nCtx":v["n_ctx"],
        "ctxUsed":num(&v["ctx_used"]),"promptTokens":num(&v["prompt_tokens"]),"prefillDone":num(&v["prefill_done"]),
        "reused":num(&v["reused"]),"generated":num(&v["generated"]),"maxTokens":v["max_tokens"],
        "tokPerSec":v["tok_s"],"draftLen":v["draft_len"],"hit":v["hit"]
    })).collect();
    let e = &metrics["engine"];
    let l = &metrics["live"];
    let engine = if e.is_object() {
        json!({"version":e["version"],"kv":e["kv"],"spec":e["spec"],
        "context":e["max_context"].as_u64().or(e["context"].as_u64()),"expertCacheMiB":e["expert_cache_mib"],
        "ramExpertsMiB":e["ram_experts_mib"],"vramFreeMiB":e["vram_free_mib"],
        "spilledExperts":num(&e["spill"]["experts"]),"totalExperts":e["expert_total"].as_u64().or(e["spill"]["total"].as_u64())})
    } else {
        V::Null
    };
    let external = s["externalMonitor"] == true;
    let root = Path::new(s["installDir"].as_str().unwrap_or_default());
    let mut path = if external {
        PathBuf::new()
    } else {
        log_path(root)
    };
    let mut log = if external {
        String::new()
    } else {
        log_ends(&path).unwrap_or_default()
    };
    // The server normally relays engine output. Consult its own log only if the server stream is empty.
    if !external && !path.exists() {
        if let Ok(files) = fs::read_dir(root.join(r"home\.cache\basalt")) {
            if let Some(engine_path) = files
                .flatten()
                .map(|e| e.path().join("engine.log"))
                .filter(|p| p.is_file())
                .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
            {
                log = log_ends(&engine_path).unwrap_or_default();
                path = engine_path;
            }
        }
    }
    let fresh = running
        && !external
        && !l.is_object()
        && path
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age.as_secs() < 10);
    let live = activity(l, &slots, if fresh { &log } else { "" });
    let (warn, cut) = warnings(&log);
    let (history, run) = log_requests(&log);
    let reqs = rows(&metrics["requests"]);
    let mut tail: Vec<_> = log
        .lines()
        .rev()
        .filter(|v| !v.trim().is_empty())
        .take(60)
        .collect();
    tail.reverse();
    json!({"state":state,"loaded":loaded,"loading":loading,"model":health["model"].as_str().or(e["model"].as_str()),
        "served":served,"engine":engine,"live":live,"totals":totals(reqs),"slots":slot_list,"gpu":gpu(&metrics),
        "ram":ram(),"warnings":warn,"residentCut":cut,"recent":if reqs.is_empty(){history}else{recent(reqs)},
        "runTotals":run,"lastRun":last_run(&engine,!external && running && loaded),"log":tail,"logFile":path})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vision_read_decode_and_reuse() {
        let read = "[server] s1 read  pp=76800/257488 13397t/s 6s";
        let decode = "[server] live | s1 tg=89/1536 122.3t/s | total 122t/s";
        let done = "[server] s1 done  pp=257486/257438c 0.6s  tg=344 146.7t/s acc=77% dl=4.1  ttft=0.6s  end=stop";
        let l = json!({"state":"reading","tok_s":null,"prefill_tok_s_mean":13396.8});
        let current = activity(&l, &V::Null, decode);
        assert_eq!(current["state"], "reading");
        assert_eq!(current["prefillTokPerSec"], 13396.8);
        assert!(current["tokPerSec"].is_null());
        assert_eq!(
            activity(&V::Null, &V::Null, read)["prefillTokPerSec"],
            13397.
        );
        assert_eq!(activity(&V::Null, &V::Null, decode)["tokPerSec"], 122.);
        assert!(log_activity(&format!("{read}\n{decode}\n{done}")).is_null());
        let (recent, totals) = log_requests(done);
        assert_eq!(recent[0]["promptTokPerSec"], 80.);
        assert_eq!(totals["cachedTokens"], 257438.);
    }
    #[test]
    fn slots_override_log_without_metrics() {
        let log = "[server] s1 read  pp=35746/260090 2319t/s 16s";
        let mut slots = json!([{"is_processing":true,"state":"prefill","tok_s":0.0}]);
        assert_eq!(activity(&V::Null, &slots, log)["prefillTokPerSec"], 2319.);
        slots[0]["state"] = json!("decoding");
        slots[0]["tok_s"] = json!(24.7);
        assert_eq!(activity(&V::Null, &slots, log)["tokPerSec"], 24.7);
        slots[0]["is_processing"] = json!(false);
        assert_eq!(activity(&V::Null, &slots, log)["state"], "idle");
    }
    #[test]
    fn completed_requests() {
        let (r, t) = log_requests(
            "[server] s1 done  pp=27/0c 0.5s  tg=2 45.7t/s  ttft=0.5s  end=stop  hit=63.3%  pcie=0.0%  ssd=29.2%\n[server] s2 done  pp=552/4c 0.5s 1096t/s tg=7 86.9t/s acc=18% dl=2.2  ttft=0.8s  end=stop",
        );
        assert_eq!(r[0]["acceptance"], 18.0);
        assert_eq!(r[1]["hit"], 63.3);
        assert_eq!(t["avgPromptTokPerSec"], 575.0);
        assert_eq!(t["genTokens"], 9.0);
    }
    #[test]
    fn grouping() {
        let (w, c) = warnings(
            "[server] warning: RAM low: 2010 MiB\n01-01 15:43:17 basalt serve: warning: RAM low: 1222 MiB\n[server] warning: --resident-budget-gib 8 is more than the RAM has room for now: 5.2 GiB",
        );
        assert_eq!(w.len(), 2);
        assert_eq!(w[0]["count"], 2);
        assert_eq!(c["usedGib"], 5.2);
        let (_, cut) = warnings(
            "[server] warning: --resident-budget-gib 6.00: limiting the RAM copy target to 2.7 GiB to leave the RAM floor free",
        );
        assert_eq!(cut["usedGib"], 2.7);
    }
    #[test]
    fn weighted_totals() {
        let r = json!([{"output_tokens":20,"decode_tok_s":10,"drafts_accepted":1,"drafts_offered":4},{"output_tokens":80,"decode_tok_s":40}]);
        let t = totals(rows(&r));
        assert_eq!(t["avgGenTokPerSec"], 25.0);
        assert_eq!(t["draftAcceptance"], 0.25);
        assert!(t["avgPromptTokPerSec"].is_null());
    }
}
