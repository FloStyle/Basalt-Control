//! Event-driven Win32 presentation. softbuffer uses a CPU bitmap and GDI BitBlt.
use crate::{desktop, raster::Raster};
use anyhow::Result;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    num::NonZeroU32,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::{Icon, Window, WindowId},
};

struct View {
    window: Arc<Window>,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    ctx: egui::Context,
    input: egui_winit::State,
    app: desktop::Launcher,
    raster: Raster,
    next: Option<Instant>,
    last: Instant,
    hidden: bool,
}
fn native_error(e: impl std::fmt::Display) -> anyhow::Error {
    anyhow::anyhow!("{e}")
}
impl View {
    fn create(active: &ActiveEventLoop, wake: EventLoopProxy<()>) -> Result<Self> {
        let icon = desktop::icon();
        let attributes = Window::default_attributes()
            .with_title("Basalt Control")
            .with_window_icon(Some(Icon::from_rgba(icon.rgba, icon.width, icon.height)?))
            .with_theme(Some(winit::window::Theme::Dark))
            .with_inner_size(LogicalSize::new(1220., 830.))
            .with_min_inner_size(LogicalSize::new(910., 540.));
        let attributes = if let Some(display) = active.primary_monitor() {
            let size = display.size().to_logical::<f64>(display.scale_factor());
            attributes.with_maximized(size.height < 920. || size.width < 1240.)
        } else {
            attributes
        };
        let window = Arc::new(active.create_window(attributes)?);
        let RawWindowHandle::Win32(win) = window.window_handle()?.as_raw() else {
            anyhow::bail!("Expected a Windows desktop window")
        };
        let display = softbuffer::Context::new(window.clone()).map_err(native_error)?;
        let surface = softbuffer::Surface::new(&display, window.clone()).map_err(native_error)?;
        let ctx = egui::Context::default();
        let input = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        let app = desktop::Launcher::new(&ctx, win.hwnd.get());
        // In-frame requests are included in viewport_output. Only worker completions
        // need to wake a sleeping event loop from outside the UI thread.
        let ui_thread = std::thread::current().id();
        ctx.set_request_repaint_callback(move |_| {
            if std::thread::current().id() != ui_thread {
                let _ = wake.send_event(());
            }
        });
        Ok(Self {
            window,
            surface,
            ctx,
            input,
            app,
            raster: Default::default(),
            next: Some(Instant::now()),
            last: Instant::now() - Duration::from_secs(1),
            hidden: false,
        })
    }
    fn schedule(&mut self, when: Instant) {
        if self.hidden || self.window.is_minimized() == Some(true) {
            self.next = None;
            return;
        }
        let when = when.max(self.last + Duration::from_millis(40));
        self.next = Some(self.next.map_or(when, |old| old.min(when)));
    }
    fn paint(&mut self) -> Result<()> {
        self.next = None;
        let size = self.window.inner_size();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(());
        };
        if self.hidden || self.window.is_minimized() == Some(true) {
            return Ok(());
        }
        self.last = Instant::now();
        let mut raw = self.input.take_egui_input(&self.window);
        egui_winit::update_viewport_info(
            raw.viewports.entry(egui::ViewportId::ROOT).or_default(),
            &self.ctx,
            &self.window,
            false,
        );
        self.app.poll(&self.ctx, self.window.has_focus());
        let out = self.ctx.run(raw, |ctx| self.app.draw(ctx));
        self.input
            .handle_platform_output(&self.window, out.platform_output);
        let ppp = out.pixels_per_point;
        let meshes = self.ctx.tessellate(out.shapes, ppp);
        self.surface.resize(width, height).map_err(native_error)?;
        let mut buffer = self.surface.buffer_mut().map_err(native_error)?;
        self.raster.paint(
            &mut buffer,
            size.width as usize,
            size.height as usize,
            ppp,
            &meshes,
            &out.textures_delta,
        );
        buffer.present().map_err(native_error)?;
        if let Some(next) = self
            .last
            .checked_add(out.viewport_output[&egui::ViewportId::ROOT].repaint_delay)
        {
            self.schedule(next)
        }
        Ok(())
    }
}
struct App {
    view: Option<View>,
    wake: EventLoopProxy<()>,
    err: Option<anyhow::Error>,
}
impl ApplicationHandler<()> for App {
    fn resumed(&mut self, active: &ActiveEventLoop) {
        if self.view.is_none() {
            match View::create(active, self.wake.clone()) {
                Ok(v) => self.view = Some(v),
                Err(e) => {
                    self.err = Some(e);
                    active.exit()
                }
            }
        }
    }
    fn user_event(&mut self, _: &ActiveEventLoop, _: ()) {
        if let Some(v) = &mut self.view {
            v.schedule(Instant::now())
        }
    }
    fn window_event(&mut self, _active: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(v) = &mut self.view else { return };
        match event {
            WindowEvent::CloseRequested => {
                v.app.request_close();
                v.hidden = false;
                if v.window.is_minimized() == Some(true) {
                    v.window.set_minimized(false);
                }
                v.schedule(Instant::now());
                return;
            }
            WindowEvent::Occluded(hidden) => {
                v.hidden = hidden;
                if hidden {
                    v.next = None;
                } else {
                    v.schedule(Instant::now());
                }
            }
            WindowEvent::RedrawRequested => {
                v.schedule(Instant::now());
                return;
            }
            _ => {}
        }
        let result = v.input.on_window_event(&v.window, &event);
        if result.repaint || matches!(event, WindowEvent::Focused(_) | WindowEvent::Resized(_)) {
            v.schedule(Instant::now());
        }
    }
    fn about_to_wait(&mut self, active: &ActiveEventLoop) {
        let Some(v) = &mut self.view else { return };
        if v.next.is_some_and(|t| t <= Instant::now())
            && let Err(e) = v.paint()
        {
            self.err = Some(e);
            active.exit();
            return;
        }
        if v.app.exit_ready {
            active.exit();
            return;
        }
        if v.hidden || v.window.is_minimized() == Some(true) {
            v.next = None;
            active.set_control_flow(ControlFlow::Wait);
            return;
        }
        let focused = v.window.has_focus();
        if v.app.deadline(focused).is_some_and(|t| t <= Instant::now()) {
            v.app.poll(&v.ctx, focused);
        }
        let wake = v.next.into_iter().chain(v.app.deadline(focused)).min();
        active.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}
pub fn run() -> Result<()> {
    let event_loop = EventLoop::<()>::with_user_event().build()?;
    let mut app = App {
        view: None,
        wake: event_loop.create_proxy(),
        err: None,
    };
    event_loop.run_app(&mut app)?;
    if let Some(e) = app.err {
        return Err(e);
    }
    Ok(())
}
