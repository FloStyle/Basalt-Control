//! Offline snapshots of the client area using the production layout and CPU painter.
//! Set BASALT_SCREENSHOTS to an output directory and run
//! cargo test --release visual_snapshots -- --ignored
use super::*;
use crate::raster::Raster;
use std::io::{BufWriter, Write};

fn bitmap(path: &std::path::Path, width: usize, height: usize, pixels: &[u32]) -> Result<()> {
    // Uncompressed, bottom-up 24-bit BMP with rows padded to four-byte boundaries.
    let stride = (width * 3).next_multiple_of(4);
    let mut header = [0u8; 54];
    header[..2].copy_from_slice(b"BM");
    header[2..6].copy_from_slice(&((54 + stride * height) as u32).to_le_bytes());
    header[10] = 54;
    header[14] = 40;
    header[18..22].copy_from_slice(&(width as u32).to_le_bytes());
    header[22..26].copy_from_slice(&(height as u32).to_le_bytes());
    header[26] = 1;
    header[28] = 24;
    let mut out = BufWriter::new(std::fs::File::create(path)?);
    out.write_all(&header)?;
    let mut row = vec![0; stride];
    for line in pixels.chunks_exact(width).rev() {
        for (dst, src) in row.chunks_exact_mut(3).zip(line) {
            dst.copy_from_slice(&src.to_le_bytes()[..3]);
        }
        out.write_all(&row)?;
    }
    out.flush()?;
    Ok(())
}

#[test]
#[ignore = "Optional visual review. Set BASALT_SCREENSHOTS to save offline BMP files."]
fn visual_snapshots() -> Result<()> {
    let Some(dir) = std::env::var_os("BASALT_SCREENSHOTS").filter(|p| !p.is_empty()) else {
        return Ok(());
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir)?;
    for (width, height, percent, lang) in [
        (910, 540, 100, "fr"),
        (910, 540, 100, "en"),
        (1280, 720, 100, "fr"),
        (1920, 1080, 125, "en"),
        (1920, 1080, 150, "fr"),
        (2560, 1440, 150, "fr"),
        (3840, 2160, 200, "en"),
    ] {
        let scale = percent as f32 / 100.;
        let size = vec2(width as f32, height as f32) / scale;
        for mode in [
            "basics",
            "vision",
            "nano-vision",
            "advanced",
            "json",
            "overrides",
            "close",
            "harness",
        ] {
            let ctx = Gui::default();
            let mut app = tests::example(&ctx);
            app.en = lang == "en";
            app.advanced = matches!(mode, "advanced" | "json" | "close");
            app.state["apiEndpoint"] = json!("http://127.0.0.1:8082/v1");
            app.state["installDir"] = json!(r"C:\Basalt-Ada");
            app.draft["installDir"] = app.state["installDir"].clone();
            if matches!(mode, "vision" | "nano-vision") {
                let idx = if mode == "vision" { 3 } else { 4 };
                profile(&mut app.draft, &app.state["presets"][idx]);
            }
            if mode == "overrides" {
                let file = string(&app.state["presets"][0], "modelFile");
                app.draft["modelOverrides"][file] =
                    json!({"settings":{"max-context":262144,"vision":1}});
            }
            if mode == "json" || mode == "close" {
                let config = advanced::absolute_config(&app.draft)?;
                app.draft["upstreamJson"] = json!(serde_json::to_string_pretty(&config)?);
            }
            if mode == "close" {
                app.request_close();
            }
            if mode == "harness" {
                app.project_folder = Some(r"C:\Projects\Rust demo".into());
            }
            let before = app.draft.clone();
            let mut painter = Raster::default();
            let mut pixels = vec![0; width * height];
            // Let egui measure widgets and settle scroll bars before saving the frame.
            for frame in 0..3 {
                let mut raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    time: Some(frame as f64 * 0.25),
                    ..Default::default()
                };
                raw.viewports
                    .entry(egui::ViewportId::ROOT)
                    .or_default()
                    .native_pixels_per_point = Some(scale);
                let out = ctx.run(raw, |ctx| app.draw(ctx));
                assert_eq!(out.pixels_per_point, scale);
                assert!(app.task.is_none() && app.poll.is_none() && app.stopped());
                assert_eq!(app.draft, before);
                let meshes = ctx.tessellate(out.shapes, scale);
                painter.paint(
                    &mut pixels,
                    width,
                    height,
                    scale,
                    &meshes,
                    &out.textures_delta,
                );
            }
            assert!(pixels.iter().any(|&pixel| pixel != pixels[0]));
            let name = format!("{width}x{height}-{percent}-{lang}-{mode}.bmp");
            bitmap(&dir.join(name), width, height, &pixels)?;
        }
    }
    Ok(())
}
