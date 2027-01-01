# Basalt Control

A standalone Windows launcher for Basalt-Ada, built with Rust and egui. Choose a model or a Qwen4 quick profile, tune memory use, validate the configuration and monitor local inference from one window. Opening or closing the launcher leaves the server running or stopped as it was.

The interface starts in English for new users. Select **FR** or **EN** in the toolbar to switch languages. The launcher remembers your choice for your Windows account.

## Quick start

The native launcher runs on Windows x64. It uses no browser engine, HTML or JavaScript. The release build links the MSVC runtime statically. To run inference, you need a working Basalt-Ada installation and at least one `.basalt` model. Install the engine and models separately. DeepSeek Harness is optional and its profiles are never read or synchronized.

1. [Build the launcher](#build-and-test) and place `BasaltControl.exe` in the Basalt-Ada folder containing `bin\basalt.exe` and `models\`. Alternatively, set `BASALT_HOME` to that folder before the first launch.
2. Open the launcher. If the model list is empty, go to **Advanced**, set **Basalt-Ada folder** and select **Scan**.
3. Choose a profile. Review the context window and RAM budget under **Basics**. Hover over a setting or its control for help.
4. Select **Advanced → Check configuration** to validate without saving or starting the server.
5. Select **Save and start** (or **Start** when the current settings are already saved) to apply changes and start inference. Once the server is ready, use **Copy API URL** for your client or **Web UI** to open Basalt’s web interface.

**Stop** interrupts active requests after confirmation. Other clients connected to the same server are affected.

## Resource use during inference

The UI rasterizes on the CPU and presents a bitmap through Windows GDI. It creates no graphics context on the inference GPU. Windows may still use hardware acceleration for desktop composition.

The window redraws on demand, with a 25 FPS ceiling during interaction. While focused, the launcher polls every five seconds during inference, every two seconds while loading and every fifteen seconds while stopped. Background and minimized windows suspend periodic monitoring.

RAM and VRAM both show used capacity with free memory below. GPU readings come from the engine when available. On NVIDIA systems the launcher can query the first adapter through the optional system NVML library. Missing readings appear as a dash.

## Qwen4 profiles

| Bundle | Context window | KV cache |
| --- | --- | --- |
| Official Basalt | 256K or 512K | NVFP4 |
| UD v3.5 | 256K or 512K | NVFP4 |
| UD v3.5 | 256K | K8V5 |

On a fresh installation, the launcher selects **Official Basalt 512K · NVFP4** if it finds `Qwen4-35B-A3B-NVFP4.basalt`. All five profiles use MTP with eight draft tokens, dynamic vision and an 8 GiB expert RAM budget. Adjust the budget to fit your system.

Quick profiles select the matching model and restore the profile’s advanced options. Personal profiles keep the selected model. Use **Other profiles** for personal profiles and the UD K8V5 variant.

## Settings and shortcuts

**Advanced** exposes 167 catalogued model, engine and server options. Leave a field empty to use the engine default or click the reset arrow to clear an override. The **Customized** filter shows options you have changed.

Four shortcuts group expert placement and persistence, adapters and control vectors, diagnostics and performance, and networking and web UI. The built-in profiles leave diagnostics unset. Use separate output files for each pack. In guided mode, include `{model}` in a shared placement output path to generate one filename per model. File-specific overrides follow the selected pack across profile changes.

### Native Basalt JSON

Under **Advanced**, choose **Edit as JSON** to copy the guided configuration or **Import JSON** to open a trusted Basalt v2 file. JSON mode takes precedence over guided settings. Returning to guided mode discards JSON edits after confirmation. Export first to keep a copy. Imported config-relative paths are resolved from the source directory. Newly typed relative paths use the Basalt installation directory. Comments are removed on export.

The searchable English and French reference covers all 229 settings in the Basalt-Ada schema at `f0a841c90` (47 server, 33 model, 149 engine). This measures configuration coverage. CLI-only operations, platform restrictions, compiled architectures, model capabilities and runtime behavior are separate. Check configurations with the installed engine before starting. Some settings can run external programs or expose files. Keep credentials in a separate API key file. The launcher requires a local IP or localhost, ports 1024–65535 and a nonempty key file for non-loopback listeners.

Run `python tools/check_upstream.py path/to/basalt_config.schema.json` against a new upstream checkout to detect missing options or translations. Add `--csv coverage.csv` for the detailed report.

| Shortcut | Action |
| --- | --- |
| Ctrl+F | Search advanced settings |
| Ctrl+E | Export the engine configuration as JSON |
| Esc | Dismiss a confirmation dialog |

When the server is stopped, export includes unsaved changes. The export omits the API key and its file path. Review absolute model paths and custom values before sharing the file.

## Local files

The launcher loads settings from `%LOCALAPPDATA%\BasaltControl\` for each Windows account.

| File | Purpose |
| --- | --- |
| `settings-qwen4.json` | Saved settings and personal profiles |
| `language.txt` | Interface language |
| `last-run.json` | Most recent session metrics |

If the settings file is missing, the launcher imports compatible values from the older `settings.json` in the same folder or generates defaults. It leaves the original intact. Existing settings take precedence over `BASALT_HOME`, the launcher folder and the fallback location `%LOCALAPPDATA%\Basalt-Ada`.

Starting the server writes `basalt-control-config.json` in the Basalt-Ada folder. The server log is `server-control.log` and the engine cache lives under `home\`. Keep settings, logs, keys, exports and model files out of version control.

## Build and test

Install the Rust MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK. Run these commands in PowerShell from the repository root.

```powershell
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=/build -C target-feature=+crt-static"
cargo test --release --locked
cargo build --release --locked
```

The executable is `target\x86_64-pc-windows-msvc\release\BasaltControl.exe`. With the server stopped, run the headless native UI smoke test.

```powershell
.\target\x86_64-pc-windows-msvc\release\BasaltControl.exe --self-test
```

To export saved settings without starting the server, supply a new destination file. The command refuses to overwrite an existing file.

```powershell
.\target\x86_64-pc-windows-msvc\release\BasaltControl.exe --export-config "$env:TEMP\basalt-export.json"
```

Before publishing a Windows release, inspect the binary for local build paths, especially if Cargo or the checkout lives outside your Windows profile. Attach the verified executable to the release. Use a public or GitHub noreply email for commits.

## License

The interface was adapted from DSH Basalt Control. See the [MIT license](LICENSE) for attribution.
