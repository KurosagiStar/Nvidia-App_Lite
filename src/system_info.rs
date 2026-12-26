use std::collections::{HashMap, HashSet};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Debug, Default)]
pub struct DriverSystemInfo {
    pub gpu_name: String,
    pub vram_total: String,
    pub dlss_summary: String,
}

impl DriverSystemInfo {
    pub fn fetch() -> Self {
        let mut info = Self {
            gpu_name: "NVIDIA GPU".into(),
            vram_total: "--".into(),
            dlss_summary: read_ngx_versions(),
        };

        if let Ok(out) = Command::new("nvidia-smi")
            .args([
                "--query-gpu=name,memory.total",
                "--format=csv,noheader,nounits",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some(line) = text.lines().next() {
                    let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
                    if parts.len() >= 2 {
                        info.gpu_name = parts[0].to_string();
                        info.vram_total = format!("{} MB VRAM", parts[1]);
                    }
                }
            }
        }

        info
    }
}

#[derive(Clone, Debug)]
pub struct UpdateCheckResult {
    #[allow(dead_code)]
    pub latest_version: Option<String>,
    pub download_url: Option<String>,
    pub message: String,
    pub update_available: bool,
}

pub fn check_latest_driver(installed_ver: &str) -> UpdateCheckResult {
    // Query NVIDIA official AjaxDriverService for latest Windows 11 64-bit Game Ready DCH driver (RTX desktop)
    let ps = r#"
$ErrorActionPreference = 'Stop'
$url = 'https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&psid=120&pfid=929&osID=135&languageCode=1033&beta=0&isWHQL=1&dltype=-1&dch=1&upCRD=0&qnf=0&sort1=1&numberOfResults=1'
$r = Invoke-RestMethod -Uri $url -TimeoutSec 8
$d = $r.IDS[0].downloadInfo
if ($d) { Write-Output "$($d.Version)|$($d.DownloadURL)" }
"#;

    let Ok(out) = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return UpdateCheckResult {
            latest_version: None,
            download_url: None,
            message: "No se pudo consultar el servidor de NVIDIA.".into(),
            update_available: false,
        };
    };

    if out.status.success() {
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if let Some((ver, url)) = text.split_once('|') {
            let latest = ver.trim().to_string();
            let dl = url.trim().to_string();
            let inst_f: f64 = installed_ver.trim().parse().unwrap_or(0.0);
            let latest_f: f64 = latest.parse().unwrap_or(0.0);
            let is_newer = latest_f > inst_f + 0.001;
            let msg = if is_newer {
                format!("Actualización disponible: v{latest} (instalada: v{installed_ver})")
            } else {
                format!("Controlador al día (v{installed_ver} — última: v{latest})")
            };
            return UpdateCheckResult {
                latest_version: Some(latest),
                download_url: if dl.is_empty() { None } else { Some(dl) },
                message: msg,
                update_available: is_newer,
            };
        }
    }

    UpdateCheckResult {
        latest_version: None,
        download_url: None,
        message: "No se pudo verificar actualizaciones (sin conexión o tiempo agotado).".into(),
        update_available: false,
    }
}

#[derive(Clone, Debug)]
pub struct CleanInstallOptions {
    pub driver_only: bool,
    pub include_hdaudio: bool,
    pub include_physx: bool,
    pub include_nvapp: bool,
    pub include_telemetry: bool,
    pub disable_mpo: bool,
    pub keep_settings: bool,
}

impl Default for CleanInstallOptions {
    fn default() -> Self {
        Self {
            driver_only: true,
            include_hdaudio: true,
            include_physx: true,
            include_nvapp: false,
            include_telemetry: false,
            disable_mpo: true,
            keep_settings: true,
        }
    }
}

/// Prepares a clean NVCleanstall-style staging folder from local C:\NVIDIA cache (or downloads
/// the official driver if `download_url` is provided and no local cache exists), strips unchecked
/// components + setup.cfg references, and launches NVIDIA's official setup.exe.
#[derive(Clone, Debug)]
pub enum DriverInstallProgress {
    Stage { label_es: String, label_en: String, pct: Option<f32> },
    Done { ok: bool, msg_es: String, msg_en: String },
}

/// Full managed driver update/reinstall pipeline:
/// 1. Uses local cache (if reinstall & available) or downloads official driver to %TEMP% with live progress.
/// 2. Extracts silently into %TEMP%\NvidiaAppLite_DriverStage\raw.
/// 3. Strips unselected components (NVIDIA App, Telemetry, HDAudio, PhysX, Container).
/// 4. Silently uninstalls previously installed NVIDIA packages that are no longer selected.
/// 5. Runs clean setup.exe (-passive -noreboot -noeula, + -clean if !keep_settings), waits, and deletes temp folder.
pub fn run_managed_driver_install(
    installed_ver: &str,
    download_url: Option<String>,
    use_local_cache: bool,
    opts: CleanInstallOptions,
    tx: std::sync::mpsc::Sender<DriverInstallProgress>,
) {
    let stage = std::env::temp_dir().join("NvidiaAppLite_DriverStage");
    let _ = std::fs::remove_dir_all(&stage);
    if let Err(e) = std::fs::create_dir_all(&stage) {
        let _ = tx.send(DriverInstallProgress::Done {
            ok: false,
            msg_es: format!("No se pudo crear carpeta temporal: {e}"),
            msg_en: format!("Could not create temp folder: {e}"),
        });
        return;
    }

    // 1. Locate local extracted installer if reinstall & cache exists
    let mut source_dir: Option<PathBuf> = None;
    if use_local_cache {
        let base = PathBuf::from(r"C:\NVIDIA\DisplayDriver").join(installed_ver.trim());
        if base.exists() {
            if let Some(setup) = find_setup_exe(&base, 3) {
                source_dir = setup.parent().map(|p| p.to_path_buf());
            }
        }
    }

    // 2. If no local cache (or updating to a new version), download & extract in %TEMP%
    if source_dir.is_none() {
        let Some(url) = download_url.filter(|u| !u.is_empty()) else {
            let _ = std::fs::remove_dir_all(&stage);
            let _ = tx.send(DriverInstallProgress::Done {
                ok: false,
                msg_es: "No hay URL de descarga. Pulsa 'Buscar actualización' primero.".into(),
                msg_en: "No download URL available. Click 'Check for updates' first.".into(),
            });
            return;
        };

        let installer_exe = stage.join("driver_installer.exe");
        let _ = tx.send(DriverInstallProgress::Stage {
            label_es: "Descargando controlador NVIDIA...".into(),
            label_en: "Downloading NVIDIA driver...".into(),
            pct: None,
        });

        // Native Windows curl.exe download (zero PowerShell dropper heuristics)
        let mut child = match Command::new("curl.exe")
            .args(["-L", "--fail", "--silent", "--show-error", "-o"])
            .arg(&installer_exe)
            .arg(&url)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&stage);
                let _ = tx.send(DriverInstallProgress::Done {
                    ok: false,
                    msg_es: format!("Error al iniciar descarga: {e}"),
                    msg_en: format!("Failed to start download: {e}"),
                });
                return;
            }
        };

        // Poll downloaded file size while curl runs
        let dl_ok = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.success(),
                Ok(None) => {
                    if let Ok(meta) = std::fs::metadata(&installer_exe) {
                        let mb = meta.len() as f64 / (1024.0 * 1024.0);
                        let _ = tx.send(DriverInstallProgress::Stage {
                            label_es: format!("Descargando driver... {mb:.1} MB"),
                            label_en: format!("Downloading driver... {mb:.1} MB"),
                            pct: None,
                        });
                    }
                    std::thread::sleep(std::time::Duration::from_millis(350));
                }
                Err(_) => break false,
            }
        };

        if !dl_ok || !installer_exe.exists() {
            let _ = std::fs::remove_dir_all(&stage);
            let _ = tx.send(DriverInstallProgress::Done {
                ok: false,
                msg_es: "No se pudo descargar el controlador de NVIDIA.".into(),
                msg_en: "Failed to download the NVIDIA driver.".into(),
            });
            return;
        }

        // Extract silently in pure Rust (supports NVIDIA 7-Zip SFX .exe without needing 7-Zip installed)
        let _ = tx.send(DriverInstallProgress::Stage {
            label_es: "Extrayendo paquetes del controlador...".into(),
            label_en: "Extracting driver packages...".into(),
            pct: None,
        });
        let raw_dir = stage.join("raw");
        let _ = std::fs::create_dir_all(&raw_dir);

        let seven_z = [
            PathBuf::from(r"C:\Program Files\7-Zip\7z.exe"),
            PathBuf::from(r"C:\Program Files (x86)\7-Zip\7z.exe"),
        ]
        .into_iter()
        .find(|p| p.exists());

        let extracted_ok = if let Some(sz) = seven_z {
            Command::new(&sz)
                .args(["x", "-y", &format!("-o{}", raw_dir.display()), &installer_exe.display().to_string()])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else {
            extract_nvidia_sfx_7z(&installer_exe, &raw_dir).is_ok()
        };

        let _ = std::fs::remove_file(&installer_exe);
        if !extracted_ok {
            let _ = std::fs::remove_dir_all(&stage);
            let _ = tx.send(DriverInstallProgress::Done {
                ok: false,
                msg_es: "No se pudo extraer el instalador del controlador.".into(),
                msg_en: "Failed to extract the driver installer.".into(),
            });
            return;
        }
        source_dir = find_setup_exe(&raw_dir, 2).and_then(|p| p.parent().map(|d| d.to_path_buf()));
    }

    let Some(src) = source_dir else {
        let _ = std::fs::remove_dir_all(&stage);
        let _ = tx.send(DriverInstallProgress::Done {
            ok: false,
            msg_es: "No se encontró setup.exe en el paquete del controlador.".into(),
            msg_en: "setup.exe was not found in the driver package.".into(),
        });
        return;
    };

    // 3. Copy only selected components into clean staging folder
    let _ = tx.send(DriverInstallProgress::Stage {
        label_es: "Filtrando componentes seleccionados...".into(),
        label_en: "Filtering selected components...".into(),
        pct: None,
    });

    let clean_dir = stage.join("clean");
    let _ = std::fs::create_dir_all(&clean_dir);

    let inc_hd = !opts.driver_only && opts.include_hdaudio;
    let inc_physx = !opts.driver_only && opts.include_physx;
    let inc_nvapp = !opts.driver_only && opts.include_nvapp;
    let inc_tel = !opts.driver_only && opts.include_telemetry;

    let mut keep_dirs: Vec<&str> = vec!["Display.Driver", "NVI2", "EULA", "ListDevices", "MSVCRT"];
    if inc_hd {
        keep_dirs.push("HDAudio");
    }
    if inc_physx {
        keep_dirs.push("PhysX");
    }
    if inc_nvapp {
        keep_dirs.push("NVApp");
        keep_dirs.push("GFExperience");
        keep_dirs.push("ShadowPlay");
    }

    if let Ok(entries) = std::fs::read_dir(&src) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(name) = p.file_name() {
                    let _ = std::fs::copy(&p, clean_dir.join(name));
                }
            } else if p.is_dir() {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if keep_dirs.iter().any(|k| k.eq_ignore_ascii_case(name)) {
                        copy_dir_recursive(&p, &clean_dir.join(name));
                    }
                }
            }
        }
    }

    // 3b. Clean setup.cfg XML (self-closing <file .../> and <sub-package .../> nodes only, preserving valid XML)
    let cfg_path = clean_dir.join("setup.cfg");
    if let Ok(cfg) = std::fs::read_to_string(&cfg_path) {
        let mut filtered = Vec::new();
        for line in cfg.lines() {
            let trimmed = line.trim();
            let low = trimmed.to_lowercase();
            let is_self_closing = trimmed.ends_with("/>");
            let drop_consent = low.contains("${{eulahtmlfile}}")
                || low.contains("${{functionalconsentfile}}")
                || low.contains("${{privacypolicyfile}}");
            let drop_pkg = is_self_closing && (
                (!inc_nvapp && (low.contains("nvapp") || low.contains("gfexperience") || low.contains("shadowplay") || low.contains("frameview") || low.contains("nvbackend")))
                || (!inc_tel && low.contains("nvtelemetry"))
                || (!inc_hd && low.contains("hdaudio"))
                || (!inc_physx && low.contains("physx"))
            );
            if !(drop_consent || drop_pkg) {
                filtered.push(line);
            }
        }
        let _ = std::fs::write(&cfg_path, filtered.join("\r\n"));
    }

    // 3c. Disable telemetry tasks in Display.Driver/DisplayDriver.nvi (never touching .inf/.cat WHQL signatures)
    if !inc_tel {
        let nvi_path = clean_dir.join("Display.Driver").join("DisplayDriver.nvi");
        if let Ok(nvi) = std::fs::read_to_string(&nvi_path) {
            let mut filtered = Vec::new();
            for line in nvi.lines() {
                let trimmed = line.trim();
                let low = trimmed.to_lowercase();
                let is_self_closing = trimmed.ends_with("/>");
                let is_tel = is_self_closing && (
                    low.contains("nvtmmon.exe")
                    || low.contains("nvtmrep.exe")
                    || low.contains("nvtelemetry64.dll")
                    || (low.contains("<addtask") && low.contains("telemetry"))
                );
                if !is_tel {
                    filtered.push(line);
                }
            }
            let _ = std::fs::write(&nvi_path, filtered.join("\r\n"));
        }
    }

    // 4. Silently uninstall previously installed NVIDIA components that are no longer wanted
    // Direct RunDll32 -> NVI2.DLL,UninstallPackage calls (avoids cmd.exe quote bugs & PowerShell).
    let nvi2_dll = PathBuf::from(r"C:\Program Files\NVIDIA Corporation\Installer2\InstallerCore\NVI2.DLL");
    let rundll = PathBuf::from(r"C:\Windows\SysWOW64\RunDll32.EXE");
    if nvi2_dll.exists() && rundll.exists() {
        let mut pkgs: Vec<&str> = Vec::new();
        if !inc_nvapp {
            pkgs.extend(["Display.NvApp", "Display.GFExperience", "FrameViewSdk"]);
        }
        if !inc_hd {
            pkgs.push("HDAudio.Driver");
        }
        if !inc_physx {
            pkgs.push("Display.PhysX");
        }
        if !pkgs.is_empty() {
            let _ = tx.send(DriverInstallProgress::Stage {
                label_es: "Desinstalando componentes que ya no se usarán...".into(),
                label_en: "Uninstalling unused NVIDIA components...".into(),
                pct: None,
            });
            let _ = Command::new("taskkill")
                .args(["/F", "/IM", "NVIDIA App.exe", "/IM", "NVIDIA Overlay.exe"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
            for pkg in pkgs {
                let raw = format!("\"{}\",UninstallPackage {} -silent -noreboot", nvi2_dll.display(), pkg);
                let _ = Command::new(&rundll)
                    .raw_arg(&raw)
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
            }
        }
    }

    // 5. Run clean setup.exe and wait for completion
    let _ = tx.send(DriverInstallProgress::Stage {
        label_es: "Instalando controlador NVIDIA limpio...".into(),
        label_en: "Installing clean NVIDIA driver...".into(),
        pct: None,
    });

    let setup_exe = clean_dir.join("setup.exe");
    let mut cmd = Command::new(&setup_exe);
    cmd.current_dir(&clean_dir);
    cmd.args(["-passive", "-noreboot", "-noeula"]);
    if !opts.keep_settings {
        cmd.arg("-clean");
    }
    let install_res = cmd.status();

    // 5b. Disable NVIDIA telemetry scheduled tasks & MPO when selected
    if !inc_tel {
        let _ = disable_nvidia_telemetry_tasks();
    }
    if opts.driver_only || opts.disable_mpo {
        let _ = set_mpo_disabled(true);
    }

    // 6. Clean up temporary staging folder
    let _ = std::fs::remove_dir_all(&stage);

    match install_res {
        Ok(s) if s.success() || s.code() == Some(3010) => {
            let needs_reboot = s.code() == Some(3010);
            let _ = tx.send(DriverInstallProgress::Done {
                ok: true,
                msg_es: if needs_reboot {
                    "Controlador instalado. Reinicia el PC para completar.".into()
                } else {
                    "Controlador instalado y archivos temporales eliminados.".into()
                },
                msg_en: if needs_reboot {
                    "Driver installed. Reboot PC to complete.".into()
                } else {
                    "Driver installed and temporary files cleaned up.".into()
                },
            });
        }
        Ok(s) => {
            let code = s.code().unwrap_or(-1);
            let _ = tx.send(DriverInstallProgress::Done {
                ok: false,
                msg_es: format!("El instalador finalizó con código {code}."),
                msg_en: format!("Installer exited with code {code}."),
            });
        }
        Err(e) => {
            let _ = tx.send(DriverInstallProgress::Done {
                ok: false,
                msg_es: format!("Error al iniciar setup.exe: {e}"),
                msg_en: format!("Failed to start setup.exe: {e}"),
            });
        }
    }
}

/// Checks whether Windows Multiplane Overlay (MPO) is disabled via DWM OverlayTestMode=5.
pub fn is_mpo_disabled() -> bool {
    let out = Command::new("reg.exe")
        .args(["query", r"HKLM\SOFTWARE\Microsoft\Windows\Dwm", "/v", "OverlayTestMode"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    if let Ok(o) = out {
        let text = String::from_utf8_lossy(&o.stdout).to_lowercase();
        return text.contains("0x5");
    }
    false
}

/// Enables or disables Windows Multiplane Overlay (MPO). Requires reboot to take effect.
pub fn set_mpo_disabled(disable: bool) -> Result<(), String> {
    let status = if disable {
        Command::new("reg.exe")
            .args([
                "add",
                r"HKLM\SOFTWARE\Microsoft\Windows\Dwm",
                "/v",
                "OverlayTestMode",
                "/t",
                "REG_DWORD",
                "/d",
                "5",
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
    } else {
        Command::new("reg.exe")
            .args([
                "delete",
                r"HKLM\SOFTWARE\Microsoft\Windows\Dwm",
                "/v",
                "OverlayTestMode",
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
    };
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("reg.exe exited with code {:?}", s.code())),
        Err(e) => Err(e.to_string()),
    }
}

/// Disables NVIDIA telemetry scheduled tasks (NvTmRep, NvTmMon, NvTmRepOnLogon) using schtasks.exe.
pub fn disable_nvidia_telemetry_tasks() -> usize {
    let Ok(out) = Command::new("schtasks.exe")
        .args(["/Query", "/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return 0;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut disabled = 0usize;
    for line in text.lines() {
        let Some(first) = line.split(',').next() else { continue };
        let name = first.trim().trim_matches('"');
        let low = name.to_lowercase();
        if low.contains("nvtmrep") || low.contains("nvtmmon") || low.contains("nvtelemetry") {
            if let Ok(s) = Command::new("schtasks.exe")
                .args(["/Change", "/TN", name, "/DISABLE"])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
            {
                if s.success() {
                    disabled += 1;
                }
            }
        }
    }
    disabled
}

struct OffsetFile {
    file: std::fs::File,
    base: u64,
    len: u64,
}

impl std::io::Read for OffsetFile {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.file.read(buf)
    }
}

impl std::io::Seek for OffsetFile {
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        use std::io::SeekFrom;
        let target = match pos {
            SeekFrom::Start(n) => self.base.saturating_add(n),
            SeekFrom::End(n) => (self.base as i64 + self.len as i64 + n).max(self.base as i64) as u64,
            SeekFrom::Current(n) => {
                let cur = self.file.stream_position()?;
                (cur as i64 + n).max(self.base as i64) as u64
            }
        };
        let actual = self.file.seek(SeekFrom::Start(target))?;
        Ok(actual.saturating_sub(self.base))
    }
}

/// Extracts an NVIDIA 7-Zip SFX .exe in pure Rust by locating the embedded 7z header.
fn extract_nvidia_sfx_7z(exe_path: &Path, out_dir: &Path) -> Result<(), String> {
    use std::io::{Read, Seek, SeekFrom};
    const MAGIC: [u8; 6] = [0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C];

    let mut file = std::fs::File::open(exe_path).map_err(|e| e.to_string())?;
    let total_len = file.metadata().map_err(|e| e.to_string())?.len();
    let scan_limit = total_len.min(4 * 1024 * 1024) as usize;
    let mut header_buf = vec![0u8; scan_limit];
    file.read_exact(&mut header_buf).map_err(|e| e.to_string())?;

    let offset = header_buf
        .windows(MAGIC.len())
        .position(|w| w == MAGIC)
        .ok_or_else(|| "7z header not found in SFX".to_string())? as u64;

    file.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    let archive_len = total_len - offset;
    let reader = OffsetFile { file, base: offset, len: archive_len };
    sevenz_rust::decompress(reader, out_dir).map_err(|e| e.to_string())
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    let _ = std::fs::create_dir_all(dst);
    let Ok(entries) = std::fs::read_dir(src) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        let target = dst.join(entry.file_name());
        if p.is_dir() {
            copy_dir_recursive(&p, &target);
        } else {
            let _ = std::fs::copy(&p, &target);
        }
    }
}

fn find_setup_exe(dir: &std::path::Path, depth: u8) -> Option<std::path::PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if name.eq_ignore_ascii_case("setup.exe") {
                    return Some(p);
                }
            }
        } else if p.is_dir() && depth > 0 {
            if let Some(found) = find_setup_exe(&p, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

/// Scans installed games & GPU apps on this PC (Steam, Epic, Games folders, custom dirs)
/// and returns unique `(lowercase_exe_name, full_path)` pairs.
pub fn scan_installed_executables(extra_dirs: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let mut exes = HashMap::<String, PathBuf>::new();
    let mut scan_roots = Vec::<PathBuf>::new();

    for d in extra_dirs {
        if d.exists() {
            scan_roots.push(d.clone());
        }
    }

    // 1. Steam library folders
    let steam_vdf_candidates = [
        r"C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf",
        r"C:\Program Files\Steam\steamapps\libraryfolders.vdf",
    ];
    for vdf in steam_vdf_candidates {
        if let Ok(text) = std::fs::read_to_string(vdf) {
            for line in text.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("\"path\"") {
                    let parts: Vec<&str> = trimmed.split('"').collect();
                    if parts.len() >= 4 {
                        let lib = parts[3].replace("\\\\", "\\");
                        scan_roots.push(PathBuf::from(lib).join("steamapps").join("common"));
                    }
                }
            }
        }
    }

    // 2. Common game & app roots across C..G drives
    for drive in ['C', 'D', 'E', 'F', 'G'] {
        for sub in [
            "Games",
            "Juegos",
            "SteamLibrary\\steamapps\\common",
            "Program Files\\Epic Games",
            "Riot Games",
            "XboxGames",
            "Program Files\\obs-studio\\bin\\64bit",
            "Program Files\\VideoLAN\\VLC",
            "Program Files\\Blender Foundation",
            "Program Files\\DAUM\\PotPlayer",
        ] {
            let p = PathBuf::from(format!("{drive}:\\{sub}"));
            if p.exists() {
                scan_roots.push(p);
            }
        }
    }

    // 3. Epic Games manifests
    let epic_dir = Path::new(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    if let Ok(entries) = std::fs::read_dir(epic_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("item") {
                if let Ok(text) = std::fs::read_to_string(&p) {
                    let mut install_loc = String::new();
                    let mut launch_exe = String::new();
                    for line in text.lines() {
                        if let Some(v) = extract_json_str(line, "InstallLocation") {
                            install_loc = v.replace("\\\\", "\\");
                        }
                        if let Some(v) = extract_json_str(line, "LaunchExecutable") {
                            launch_exe = v;
                        }
                    }
                    if !launch_exe.is_empty() {
                        let full = PathBuf::from(&install_loc).join(&launch_exe);
                        if let Some(name) = full.file_name().and_then(|n| n.to_str()) {
                            let lower = name.to_lowercase();
                            if lower.ends_with(".exe") {
                                exes.entry(lower).or_insert(full);
                            }
                        }
                    }
                }
            }
        }
    }

    // 4. Walk scan_roots up to depth 3
    for root in scan_roots {
        collect_exes(&root, 3, &mut exes);
    }

    exes.into_iter().collect()
}

fn extract_json_str(line: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let idx = line.find(&needle)?;
    let rest = &line[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after_colon = &rest[colon + 1..];
    let start = after_colon.find('"')?;
    let after = &after_colon[start + 1..];
    let end = after.find('"')?;
    Some(after[..end].to_string())
}

fn collect_exes(dir: &Path, depth: u8, out: &mut HashMap<String, PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                let lower = name.to_lowercase();
                if lower.ends_with(".exe")
                    && !lower.contains("unins")
                    && !lower.contains("crash")
                    && !lower.contains("setup")
                    && !lower.contains("redist")
                    && !lower.contains("vcredist")
                    && !lower.contains("dxsetup")
                    && !lower.contains("easyanticheat")
                    && !lower.contains("battleye")
                    && !lower.contains("ue4prereq")
                    && !lower.contains("ueprereq")
                {
                    out.entry(lower).or_insert(p);
                }
            }
        } else if p.is_dir() && depth > 0 {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                let lower = name.to_lowercase();
                if lower == "_commonredist" || lower == "redist" || lower == "directx" || lower == "crashreporter" {
                    continue;
                }
            }
            collect_exes(&p, depth - 1, out);
        }
    }
}

/// Extracts 24x24 RGBA icons for a batch of `(profile_name, exe_path)` pairs in one fast PowerShell call.
pub fn extract_program_icons_24(items: &[(String, PathBuf)]) -> HashMap<String, Vec<u8>> {
    let mut map = HashMap::new();
    if items.is_empty() {
        return map;
    }

    let list_file = std::env::temp_dir().join("nv_lite_icon_list.txt");
    let out_dir = std::env::temp_dir().join("nv_lite_icons");
    let _ = std::fs::create_dir_all(&out_dir);

    let mut lines = String::new();
    for (idx, (_, path)) in items.iter().enumerate() {
        if path.exists() {
            lines.push_str(&format!("{idx}|{}\r\n", path.display()));
        }
    }
    if lines.is_empty() || std::fs::write(&list_file, &lines).is_err() {
        return map;
    }

    let ps = format!(
        r#"
Add-Type -AssemblyName System.Drawing
$outDir = '{}'
foreach ($line in Get-Content '{}') {{
    $p = $line -split '\|', 2
    if ($p.Length -lt 2) {{ continue }}
    $idx = $p[0]; $exe = $p[1]
    try {{
        $ico = [System.Drawing.Icon]::ExtractAssociatedIcon($exe)
        if (-not $ico) {{ continue }}
        $bmp = $ico.ToBitmap()
        $dst = New-Object System.Drawing.Bitmap(24, 24, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $g = [System.Drawing.Graphics]::FromImage($dst)
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $g.DrawImage($bmp, 0, 0, 24, 24)
        $g.Dispose()
        $bytes = New-Object byte[] (24 * 24 * 4)
        $i = 0
        for ($y = 0; $y -lt 24; $y++) {{
            for ($x = 0; $x -lt 24; $x++) {{
                $c = $dst.GetPixel($x, $y)
                $bytes[$i++] = $c.R; $bytes[$i++] = $c.G; $bytes[$i++] = $c.B; $bytes[$i++] = $c.A
            }}
        }}
        [System.IO.File]::WriteAllBytes((Join-Path $outDir "$idx.rgba"), $bytes)
        $dst.Dispose(); $bmp.Dispose(); $ico.Dispose()
    }} catch {{}}
}}
"#,
        out_dir.display().to_string().replace('\'', "''"),
        list_file.display().to_string().replace('\'', "''"),
    );

    let _ = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    for (idx, (prof, _)) in items.iter().enumerate() {
        let f = out_dir.join(format!("{idx}.rgba"));
        if let Ok(bytes) = std::fs::read(&f) {
            if bytes.len() == 24 * 24 * 4 {
                map.insert(prof.clone(), bytes);
            }
        }
        let _ = std::fs::remove_file(&f);
    }
    let _ = std::fs::remove_file(&list_file);
    map
}

fn app_data_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("NvidiaAppLite");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn load_custom_game_dirs() -> Vec<PathBuf> {
    let f = app_data_dir().join("game_dirs.txt");
    let Ok(txt) = std::fs::read_to_string(f) else { return Vec::new() };
    txt.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(PathBuf::from)
        .collect()
}

pub fn save_custom_game_dirs(dirs: &[PathBuf]) {
    let f = app_data_dir().join("game_dirs.txt");
    let body: Vec<String> = dirs.iter().map(|p| p.display().to_string()).collect();
    let _ = std::fs::write(f, body.join("\r\n"));
}

pub fn pick_custom_game_folder() -> Option<PathBuf> {
    pick_folder_dialog("Selecciona una carpeta donde instalas juegos o programas")
}

pub fn dlss_cache_size_mb() -> f64 {
    let dir = app_data_dir().join("dlss");
    dir_size_bytes(&dir) as f64 / (1024.0 * 1024.0)
}

fn dir_size_bytes(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    let mut total = 0u64;
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            total += dir_size_bytes(&p);
        } else if let Ok(m) = p.metadata() {
            total += m.len();
        }
    }
    total
}

pub fn clear_dlss_cache() -> String {
    let dir = app_data_dir().join("dlss");
    if dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
        "Caché de DLLs DLSS eliminada.".into()
    } else {
        "La caché de DLLs DLSS ya estaba vacía.".into()
    }
}

pub fn open_dlss_cache_folder() {
    let dir = app_data_dir().join("dlss");
    let _ = std::fs::create_dir_all(&dir);
    let _ = Command::new("explorer").arg(&dir).spawn();
}

pub fn export_settings_file(entries: &[(u32, u32)]) -> String {
    let ps = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.SaveFileDialog; $d.Filter = 'NVIDIA App Lite Backup (*.nvlite)|*.nvlite'; $d.FileName = 'nvidia-lite-backup.nvlite'; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }";
    let Ok(out) = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return "No se pudo abrir el diálogo de guardado.".into();
    };
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() {
        return "Exportación cancelada.".into();
    }
    let mut content = String::from("# NVIDIA App Lite Settings Backup\r\n");
    for (id, val) in entries {
        content.push_str(&format!("0x{id:08X}=0x{val:08X}\r\n"));
    }
    match std::fs::write(&path, content) {
        Ok(_) => format!("Configuración exportada ({} ajustes).", entries.len()),
        Err(e) => format!("Error al exportar: {e}"),
    }
}

pub fn import_settings_file() -> Result<Vec<(u32, u32)>, String> {
    let ps = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'NVIDIA App Lite Backup (*.nvlite)|*.nvlite'; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }";
    let out = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Error: {e}"))?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() {
        return Err("Importación cancelada.".into());
    }
    let txt = std::fs::read_to_string(&path).map_err(|e| format!("Error leyendo archivo: {e}"))?;
    let mut pairs = Vec::new();
    for line in txt.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = l.split_once('=') {
            let id = u32::from_str_radix(k.trim().trim_start_matches("0x").trim_start_matches("0X"), 16);
            let val = u32::from_str_radix(v.trim().trim_start_matches("0x").trim_start_matches("0X"), 16);
            if let (Ok(id), Ok(val)) = (id, val) {
                pairs.push((id, val));
            }
        }
    }
    Ok(pairs)
}

#[allow(dead_code)]
fn _keep_hashset_import(_: HashSet<String>) {}

#[derive(Clone, Debug)]
pub struct DlssCatalogEntry {
    pub kind: String, // "dlss", "dlss_d", "dlss_g"
    pub version: String,
    pub download_url: String,
    pub is_downloaded: bool,
}

pub fn dlss_dll_filename(kind: &str) -> &'static str {
    match kind {
        "dlss_d" => "nvngx_dlssd.dll",
        "dlss_g" => "nvngx_dlssg.dll",
        _ => "nvngx_dlss.dll",
    }
}

pub fn dlss_local_dll_path(kind: &str, version: &str) -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("NvidiaAppLite")
        .join("dlss")
        .join(kind)
        .join(version)
        .join(dlss_dll_filename(kind))
}

/// Fetches the latest 5 versions for DLSS-SR, DLSS-RR, and DLSS-FG from DLSS Swapper's public manifest.
pub fn fetch_dlss_manifest() -> Result<Vec<DlssCatalogEntry>, String> {
    let ps = r#"
$ErrorActionPreference = 'Stop'
$m = Invoke-RestMethod -Uri 'https://raw.githubusercontent.com/beeradmoore/dlss-swapper-manifest-builder/main/manifest.json' -TimeoutSec 12
foreach ($k in @('dlss','dlss_d','dlss_g')) {
    $arr = $m.$k | Where-Object { -not $_.is_dev_file -and $_.download_url } | Sort-Object { $_.version_number } -Descending | Select-Object -First 5
    foreach ($item in $arr) {
        Write-Output "$k|$($item.version)|$($item.download_url)"
    }
}
"#;
    let out = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Error ejecutando PowerShell: {e}"))?;

    if !out.status.success() {
        return Err("No se pudo descargar el manifiesto de versiones DLSS.".into());
    }

    let text = String::from_utf8_lossy(&out.stdout);
    let mut entries = Vec::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split('|').collect();
        if parts.len() >= 3 {
            let kind = parts[0].trim().to_string();
            let version = parts[1].trim().to_string();
            let url = parts[2].trim().to_string();
            let is_downloaded = dlss_local_dll_path(&kind, &version).exists();
            entries.push(DlssCatalogEntry {
                kind,
                version,
                download_url: url,
                is_downloaded,
            });
        }
    }

    if entries.is_empty() {
        return Err("El manifiesto no devolvió versiones DLSS.".into());
    }
    Ok(entries)
}

pub fn download_dlss_version(kind: &str, version: &str, url: &str) -> Result<String, String> {
    let dll_path = dlss_local_dll_path(kind, version);
    let target_dir = dll_path.parent().ok_or("Ruta inválida")?;
    let _ = std::fs::create_dir_all(target_dir);
    let zip_path = target_dir.join("dlss.zip");

    let ps = format!(
        "$ErrorActionPreference='Stop'; Invoke-WebRequest -Uri '{}' -OutFile '{}' -TimeoutSec 30; Expand-Archive -Path '{}' -DestinationPath '{}' -Force; Remove-Item '{}' -Force",
        url.replace('\'', "''"),
        zip_path.display().to_string().replace('\'', "''"),
        zip_path.display().to_string().replace('\'', "''"),
        target_dir.display().to_string().replace('\'', "''"),
        zip_path.display().to_string().replace('\'', "''"),
    );

    let out = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Error al descargar: {e}"))?;

    if !out.status.success() {
        return Err(format!("Error descargando v{version}."));
    }

    if dll_path.exists() {
        Ok(format!("DLSS v{version} descargado."))
    } else {
        Err(format!("Descargado, pero no se encontró {}.", dlss_dll_filename(kind)))
    }
}

pub fn apply_dlss_dll_auto_or_pick(kind: &str, version: &str, known_exe: Option<&Path>) -> String {
    let local_dll = dlss_local_dll_path(kind, version);
    if !local_dll.exists() {
        return "Primero descarga esa versión de DLL.".into();
    }

    let dll_name = dlss_dll_filename(kind);

    // 1. Try automatic lookup from known installed exe path (check exe dir + up to 2 parent dirs)
    if let Some(exe_path) = known_exe {
        let mut dir = exe_path.parent();
        for _ in 0..3 {
            if let Some(d) = dir {
                if let Some(target_dll) = find_file_recursive(d, dll_name, 4) {
                    let bak = target_dll.with_extension("dll.bak");
                    if !bak.exists() {
                        let _ = std::fs::copy(&target_dll, &bak);
                    }
                    return match std::fs::copy(&local_dll, &target_dll) {
                        Ok(_) => format!("Aplicado {dll_name} v{version} automáticamente (backup .bak)."),
                        Err(e) => format!("Error al copiar DLL: {e}"),
                    };
                }
                dir = d.parent();
            }
        }
    }

    // 2. Fallback: let user pick the game folder
    let Some(folder) = pick_folder_dialog("Selecciona la carpeta del juego para aplicar el DLL DLSS") else {
        return "Operación cancelada.".into();
    };

    let Some(target_dll) = find_file_recursive(&folder, dll_name, 5) else {
        return format!("No se encontró {dll_name} en la carpeta seleccionada.");
    };

    let bak = target_dll.with_extension("dll.bak");
    if !bak.exists() {
        let _ = std::fs::copy(&target_dll, &bak);
    }

    match std::fs::copy(&local_dll, &target_dll) {
        Ok(_) => format!("Aplicado {dll_name} v{version} (backup .bak creado)."),
        Err(e) => format!("Error al copiar DLL: {e}"),
    }
}

pub fn try_restore_dlss_bak_for_exe(kind: &str, known_exe: &Path) -> Option<String> {
    let bak_name = format!("{}.bak", dlss_dll_filename(kind));
    let mut dir = known_exe.parent();
    for _ in 0..3 {
        if let Some(d) = dir {
            if let Some(bak_path) = find_file_recursive(d, &bak_name, 4) {
                let orig_path = bak_path.with_extension("");
                if std::fs::copy(&bak_path, &orig_path).is_ok() {
                    let _ = std::fs::remove_file(&bak_path);
                    return Some(format!("Restaurado {} original del juego.", dlss_dll_filename(kind)));
                }
            }
            dir = d.parent();
        }
    }
    None
}

fn pick_folder_dialog(title: &str) -> Option<PathBuf> {
    let ps = format!(
        "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description = '{}'; if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.SelectedPath }}",
        title.replace('\'', "''")
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() { None } else { Some(PathBuf::from(path)) }
}

fn find_file_recursive(dir: &Path, filename: &str, depth: u8) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if name.eq_ignore_ascii_case(filename) {
                    return Some(p);
                }
            }
        } else if p.is_dir() && depth > 0 {
            if let Some(found) = find_file_recursive(&p, filename, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

#[derive(Clone, Debug, Default)]
pub struct DlssVersions {
    pub sr: String,
    pub rr: String,
    pub fg: String,
}

pub fn read_dlss_versions() -> DlssVersions {
    let mut v = DlssVersions {
        sr: "310.x".into(),
        rr: "310.x".into(),
        fg: "310.x".into(),
    };
    let path = r"C:\ProgramData\NVIDIA\NGX\models\nvngx_config.txt";
    let Ok(content) = std::fs::read_to_string(path) else {
        return v;
    };

    let mut section = String::new();
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_lowercase();
        } else if let Some((k, val)) = line.split_once('=') {
            if k.trim().eq_ignore_ascii_case("app_E658700") {
                let ver = val.trim().to_string();
                if section.contains("dlssd") {
                    v.rr = ver;
                } else if section.contains("dlssg") {
                    v.fg = ver;
                } else if section.contains("dlss") {
                    v.sr = ver;
                }
            }
        }
    }
    v
}

fn read_ngx_versions() -> String {
    let v = read_dlss_versions();
    format!("DLSS-SR: {}   •   DLSS-RR: {}   •   DLSS-FG: {}", v.sr, v.rr, v.fg)
}
