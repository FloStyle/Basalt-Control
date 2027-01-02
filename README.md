# Basalt Control

A native Windows x64 launcher for [Basalt-Ada](https://github.com/KurrynDev13/Basalt-Ada). Configure models, check settings and monitor RAM and VRAM in English or French.

**[Download BasaltControl.exe](https://github.com/FloStyle/Basalt-Control/releases/latest/download/BasaltControl.exe)** · [Release notes and checksums](https://github.com/FloStyle/Basalt-Control/releases/latest) · [Agent setup](#agent)

## Quick start

The launcher runs on its own. Inference requires Basalt-Ada and one compatible `.basalt` model. Starting from scratch? Give your coding agent the [Agent section](#agent).

1. Open `BasaltControl.exe`. Under **Advanced**, set **Basalt-Ada folder** to the folder containing `bin\basalt.exe` and select **Scan**.
2. Select your model or a matching profile. Review the context and RAM budget, then select **Check configuration**.
3. When ready, select **Start** or **Save and start**. Use **Copy API URL** to connect a client or **Web UI** to chat.

Opening or closing the launcher leaves the server state unchanged. **Ctrl+F** searches settings. **Ctrl+E** exports JSON.

## NemoChonk Nano 256K

Under **NemoChonk Nano**, choose **Text 256K · E2** for text or **Vision 256K** for text and images. The preset requires a Basalt-Ada build with `mistral5` and [Mistral-5-Nano-Preview-MXFP4.basalt](https://huggingface.co/jesdga/Mistral-5-Nano-Basalt) in `models\`. Scan after adding the pack. Check the configuration before starting.

E2 is a starting point for a 12 GiB Ada GPU with 32 GiB of system RAM. It uses FP8 KV on the GPU, a 16 GiB expert RAM budget, 384 MiB of VRAM reserve and 1,120 expert cache slots. Both presets disable speculation. The Vision preset enables the image encoder on demand. If the fixed cache does not fit, set **Expert cache** to `auto`. Changes stay local. Save under a new name to keep a separate variant.

For repeated questions, keep the same text session open and repeat the exact document followed by a short question on its own final line. E2 uses `prompt-cache-root = 128` to enable Mistral 5 document checkpoints. Verify reuse via `usage.prompt_tokens_details.cached_tokens`.

## Start harness

Choose a quick profile, select **Start harness**, pick a project folder and choose a client. Basalt Control checks the local server on port 8082 before opening the client. Only Claude Code supports a custom API key in this workflow.

| Profile | Model alias | Effort | DeepSeek Harness provider | Open WebUI preset ID |
| --- | --- | --- | --- | --- |
| Qwen4 512K | Qwen4-35B-A3B-NVFP4 | xhigh | basalt | basalt-qwen4-512k |
| Qwen4 256K | Qwen4-35B-A3B-NVFP4 | xhigh | basalt-256 | basalt-qwen4-256k |
| NemoChonk 256K | nano | low | basalt-nano | basalt-nano-256k |

Install only the clients you use. Overrides accept absolute paths. Restart the launcher after changing them.

- **Claude Code** opens in a separate console with its own local settings. Basalt Control starts new Claude Code sessions in `acceptEdits` mode. Claude Code automatically approves file edits within the selected project. Some shell commands still require confirmation. Override the per-user installation with `BASALT_CLAUDE_EXE`.
- **DeepSeek Harness** needs the [focus plugin](integrations/dsh-basalt-focus). Copy the plugin folder to `profiles/desktop/node_modules/` under the DSH home, merge the provided Cordis patch into the desktop profile, configure the providers above and restart DSH. Use `BASALT_DSH_EXE` and `BASALT_DSH_HOME` for custom locations. Both applications must see the same DSH home.
- **Open WebUI** needs a local installation with a Python `.venv`, `psutil`, `requests`, `data/webui.db` and `.webui_secret_key`. Set `BASALT_WEBUI_HOME` if the installation is outside the default sibling folder named `open-webui`. Create the presets above using the local OpenAI-compatible endpoint on port 8082 with the `/v1` suffix. Install Open Terminal with `uv tool install open-terminal` or set `BASALT_OPEN_TERMINAL_EXE`. Add an enabled machine at `http://127.0.0.1:8001` with a bearer key matching `.open_terminal_key` in the WebUI folder. Keep the key private.

Open Terminal starts before WebUI (port 3000). Sign in if prompted. Each new chat gets its own working directory. **Terminal commands run with your Windows account permissions and can access files outside the selected folder.** Closing the browser tab leaves the services running.

## Agent

Use this checklist to set up a Windows PC. Reuse compatible installations and models. Preserve local settings and ask before large downloads or driver changes. Leave the server stopped unless the user asks to start it.

1. **Check hardware.** [Basalt-Ada requirements](https://github.com/KurrynDev13/Basalt-Ada#requirements) include Windows 10 version 1903 or later (x64), an NVIDIA Ada Lovelace GPU such as an RTX 40 series card, and driver R580 or newer. Check available disk space, RAM and VRAM for the chosen model.
2. **Install the engine.** Extract the complete [Basalt-Ada Windows x64 release](https://github.com/KurrynDev13/Basalt-Ada/releases) into a writable folder. Keep the launcher separate if preferred. The prebuilt route needs no Rust compiler, Visual Studio or DeepSeek Harness.
3. **Install dependencies.** Install [uv](https://docs.astral.sh/uv/getting-started/installation/). Make the [cuBLAS 13 Windows x64 libraries](https://developer.download.nvidia.com/compute/cuda/redist/libcublas/windows-x86_64/) available on `PATH` or place `cublas64_13.dll` and `cublasLt64_13.dll` beside `bin\basalt.exe`. Run these commands in PowerShell from the extracted folder.

   ```powershell
   uv sync --locked
   .\bin\basalt.exe doctor
   ```

4. **Install one model.** Reuse a compatible pack in `models\` or choose a [supported model](https://github.com/KurrynDev13/Basalt-Ada/blob/main/docs/models/index.md). For the built-in Qwen 4 35B profiles, download [Qwen4 NVFP4 (34.4 GB)](https://huggingface.co/jesdga/Qwen4-35B-A3B-Basalt) with the following command. Keep the original filename.

   ```powershell
   uv tool run --from huggingface-hub hf download jesdga/Qwen4-35B-A3B-Basalt Qwen4-35B-A3B-NVFP4.basalt --local-dir models
   ```

5. **Verify and hand off.** Download the launcher above. Select the extracted folder, scan and check the configuration as described in [Quick start](#quick-start). Report the engine path, selected pack and any unresolved dependency errors. Keep credentials and local files private.

## Reference

### Quick profiles

| Model | Preset | Reasoning | KV cache | Expert RAM |
| --- | --- | --- | --- | --- |
| Qwen 4 35B NVFP4 | Text 512K (default) | xhigh | NVFP4 | 12 GiB |
| Qwen 4 35B NVFP4 | Text 256K | xhigh | NVFP4 | 12 GiB |
| Qwen 4 35B NVFP4 | Vision 256K | xhigh | NVFP4 | 12 GiB |
| NemoChonk Nano MXFP4 | Text 256K · E2 | low | FP8 | 16 GiB |
| NemoChonk Nano MXFP4 | Vision 256K | low | FP8 | 16 GiB |

On first launch, Basalt Control selects Qwen 4 35B Text 512K if installed, or Nano Text 256K if only Nano is available. Existing local settings take priority.

**Vision** accepts text and images using dynamic vision. Use a pack with an image encoder and a client that supports image input. Vision and Text share the same 256K client mapping for each model. **Text** disables the image encoder.

All five profiles reserve 384 MiB of VRAM and disable disk conversation caching. Qwen4 uses MTP 8 and a 1 GiB checkpoint pool. Enable thinking in your client and leave the reasoning effort unchanged to use xhigh. Nano uses the E2 settings above. Check available memory before starting.

Quick profiles select the matching model and restore its advanced options. Personal profiles keep the selected model. Other compatible packs remain available through manual configuration.



<details>
<summary>Settings and shortcuts</summary>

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

</details>

<details>
<summary>Local files</summary>

The launcher loads settings from `%LOCALAPPDATA%\BasaltControl\` for each Windows account.

| File | Purpose |
| --- | --- |
| `settings-qwen4.json` | Saved settings and personal profiles |
| `language.txt` | Interface language |
| `last-run.json` | Most recent session metrics |

If the settings file is missing, the launcher imports compatible values from the older `settings.json` in the same folder or generates defaults. It leaves the original intact. Existing settings take precedence over `BASALT_HOME`, the launcher folder and the fallback location `%LOCALAPPDATA%\Basalt-Ada`.

Starting the server writes `basalt-control-config.json` in the Basalt-Ada folder. The server log is `server-control.log` and the engine cache lives under `home\`. Keep settings, logs, keys, exports and model files out of version control.

</details>

<details>
<summary>Resource use during inference</summary>

The UI rasterizes on the CPU and presents a bitmap through Windows GDI. It creates no graphics context on the inference GPU. Windows may still use hardware acceleration for desktop composition.

The window redraws on demand, with a 25 FPS ceiling during interaction. The visible monitor checks active reading and generation every second, even without keyboard focus. It checks every two seconds while loading or ready. Minimizing the window pauses polling. A single external Basalt server started with a supported local configuration can be monitored in read-only mode on its own loopback port.

RAM and VRAM both show used capacity with free memory below. GPU readings come from the engine when available. On NVIDIA systems the launcher can query the first adapter through the optional system NVML library. Missing readings appear as a dash.

</details>

<details>
<summary>Build and test</summary>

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

</details>

## License

The interface was adapted from DSH Basalt Control. See the [MIT license](LICENSE) for attribution.
