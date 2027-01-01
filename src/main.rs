#![windows_subsystem = "windows"]
#![allow(non_snake_case)]
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    thread,
};
mod advanced;
mod app;
mod export_config;
mod metrics;
mod process;
mod settings;
use app::*;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::ControlFlow,
    platform::windows::{IconExtWindows, WindowExtWindows},
    window::{Icon, WindowBuilder},
};
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

fn main() {
    if env::args_os()
        .nth(1)
        .is_some_and(|x| x == "--export-config")
    {
        let Some(p) = env::args_os().nth(2) else {
            std::process::exit(2)
        };
        if export_config::cli(Path::new(&p)).is_err() {
            std::process::exit(1)
        }
        return;
    }
    let check = env::args_os().nth(1).is_some_and(|x| x == "--self-test");
    if let Err(e) = run(check) {
        if check {
            std::process::exit(2)
        }
        let msg = format!("Basalt Control — {e:#}\0")
            .encode_utf16()
            .collect::<Vec<_>>();
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                msg.as_ptr(),
                std::ptr::null(),
                16,
            );
        }
    }
}
fn script_json(input: &str) -> String {
    input
        .trim_start_matches('\u{feff}')
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
}

fn run(check: bool) -> Result<()> {
    env::var_os("LOCALAPPDATA").filter(|p| !p.is_empty()).context("Dossier Windows manquant")?;
    settings::initialize()?;
    let event_loop = tao::event_loop::EventLoopBuilder::<String>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("Basalt Control")
        .with_visible(!check)
        .with_window_icon(Icon::from_resource(32512, None).ok())
        .with_inner_size(LogicalSize::new(1220., 830.))
        .with_min_inner_size(LogicalSize::new(760., 520.))
        .build(&event_loop)?;
    let local = PathBuf::from(env::var_os("LOCALAPPDATA").context("Dossier Windows manquant")?)
        .join("BasaltControl/WebView2");
    let mut context = WebContext::new(Some(local));
    let proxy = event_loop.create_proxy();
    if check {
        let timeout = proxy.clone();
        thread::spawn(move || {
            thread::sleep(std::time::Duration::from_secs(20));
            let _ = timeout.send_event("TIMEOUT".into());
        });
    }
    let (tx, rx) = std::sync::mpsc::channel::<Value>();
    let owner = window.hwnd();
    thread::spawn(move || {
        for req in rx {
            let a = string(&req, "action").to_owned();
            let proxy = proxy.clone();
            let loading = a == "load";
            let task = move || {
                let result = std::panic::catch_unwind(|| handle(&a, &req["body"], owner))
                    .unwrap_or_else(|_| {
                        Err(anyhow::anyhow!("Erreur dans les données du serveur."))
                    });
                let reply = match result {
                    Ok(data) => json!({"action":a,"ok":true,"data":data}),
                    Err(e) => json!({"action":a,"ok":false,"error":format!("{e:#}")}),
                };
                let _ = proxy.send_event(reply.to_string());
            };
            if loading {
                thread::spawn(task);
            } else {
                task()
            }
        }
    });
    let first = std::cell::Cell::new(true);
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_html(
            include_str!("ui.html")
                .replace("__I18N__", include_str!("i18n.js"))
                .replace("__LANG__", if english() { "en" } else { "fr" })
                .replace("__ENGLISH__", &script_json(include_str!("english.json")))
                .replace("__ERRORS__", &script_json(include_str!("messages-en.json")))
                .replace("__CATALOG__", &script_json(include_str!("catalog.json")))
                .replace("__AIDE__", &script_json(include_str!("aide.json"))),
        )
        .with_navigation_handler(move |s| {
            first.replace(false) && (s == "about:blank" || s.starts_with("data:text/html"))
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |message| {
            if let Ok(data) = serde_json::from_str::<Value>(message.body()) {
                if check && data["action"] == "verified" {
                    std::process::exit(0)
                }
                if check && data["action"] != "status" {
                    std::process::exit(3)
                }
                let _ = tx.send(data);
            }
        })
        .build(&window)?;
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            Event::UserEvent(json) => {
                if check && json=="TIMEOUT" { std::process::exit(4) }
                if check && serde_json::from_str::<Value>(&json).unwrap()["ok"]!=true{std::process::exit(5)}
                let _ = view.evaluate_script(&format!(
                    "window.receive(JSON.parse({}));{}",
                    serde_json::to_string(&json).unwrap(), if check { r#"if (!document.getElementById('layout').hidden && ['Arrêté','Stopped'].includes(document.getElementById('state').textContent) && document.getElementById('f-maxContext')) window.ipc.postMessage(JSON.stringify({action:'verified'}));"# } else { "" }
                ));
            }
            _ => {}
        }
        let _ = &window;
    })
}
