#![windows_subsystem = "windows"]

mod catalog;
mod i18n;
mod nvapi;
mod system_info;
mod ui_glass;

use catalog::{option_label_for, Category, ControlKind, SettingDef, ESSENTIAL_SETTINGS};
use eframe::egui::{self, Color32};
use i18n::{load_lang, save_lang, tr, Lang};
use nvapi::{NvApiClient, GLOBAL_PROFILE_LABEL};
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver};
use system_info::{
    apply_dlss_dll_auto_or_pick, check_latest_driver, clear_dlss_cache, disable_nvidia_telemetry_tasks,
    dlss_cache_size_mb, download_dlss_version, export_settings_file, extract_program_icons_24,
    fetch_dlss_manifest, import_settings_file, is_mpo_disabled, load_custom_game_dirs,
    open_dlss_cache_folder, pick_custom_game_folder, read_dlss_versions, run_managed_driver_install,
    save_custom_game_dirs, scan_installed_executables, set_mpo_disabled, try_restore_dlss_bak_for_exe,
    CleanInstallOptions, DlssCatalogEntry, DlssVersions, DriverInstallProgress, DriverSystemInfo,
    UpdateCheckResult,
};
use ui_glass::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Graphics,
    Driver,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GraphicsTab {
    Program,
    Global,
}

struct SettingState {
    original: u32,
    current: u32,
    is_user_defined: bool,
}

impl SettingState {
    fn is_modified(&self) -> bool {
        self.current != self.original
    }
}

struct NvidiaAppLite {
    nvapi: Option<NvApiClient>,
    nvapi_error: Option<String>,
    section: Section,
    graphics_tab: GraphicsTab,
    category: Category,
    profiles: Vec<String>,
    installed_profiles: Vec<String>,
    program_exe_paths: HashMap<String, std::path::PathBuf>,
    custom_game_dirs: Vec<std::path::PathBuf>,
    scan_rx: Option<Receiver<Vec<(String, std::path::PathBuf)>>>,
    program_icons: HashMap<String, egui::TextureHandle>,
    icon_rx: Option<Receiver<HashMap<String, Vec<u8>>>>,
    show_all_profiles: bool,
    profile_search: String,
    current_profile: String,
    last_program_profile: String,
    setting_search: String,
    states: HashMap<u32, SettingState>,
    dlss_versions: DlssVersions,
    driver_info: Option<DriverSystemInfo>,
    update_result: Option<UpdateCheckResult>,
    update_rx: Option<Receiver<UpdateCheckResult>>,
    checking_update: bool,
    show_clean_installer: bool,
    show_reboot_modal: bool,
    driver_install_is_update: bool,
    clean_opts: CleanInstallOptions,
    driver_install_rx: Option<Receiver<DriverInstallProgress>>,
    driver_install_status: Option<(String, Option<f32>)>,
    dlss_catalog: Vec<DlssCatalogEntry>,
    dlss_manifest_rx: Option<Receiver<Result<Vec<DlssCatalogEntry>, String>>>,
    dlss_selected_ver: HashMap<u32, String>,
    dlss_apply_rx: Option<Receiver<(u32, String, Result<String, String>)>>,
    dlss_downloading_label: Option<String>,
    status_toast: Option<(String, bool, f64)>,
    dwm_applied: bool,
    lang: Lang,
    mpo_disabled: bool,
}

impl NvidiaAppLite {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_fluent_style(&cc.egui_ctx);

        let mut app = Self {
            nvapi: None,
            nvapi_error: None,
            section: Section::Graphics,
            graphics_tab: GraphicsTab::Global,
            category: Category::All,
            profiles: vec![GLOBAL_PROFILE_LABEL.to_string()],
            installed_profiles: Vec::new(),
            program_exe_paths: HashMap::new(),
            custom_game_dirs: load_custom_game_dirs(),
            scan_rx: None,
            program_icons: HashMap::new(),
            icon_rx: None,
            show_all_profiles: false,
            profile_search: String::new(),
            current_profile: GLOBAL_PROFILE_LABEL.to_string(),
            last_program_profile: String::new(),
            setting_search: String::new(),
            states: HashMap::new(),
            dlss_versions: read_dlss_versions(),
            driver_info: None,
            update_result: None,
            update_rx: None,
            checking_update: false,
            show_clean_installer: false,
            show_reboot_modal: false,
            driver_install_is_update: false,
            clean_opts: CleanInstallOptions::default(),
            driver_install_rx: None,
            driver_install_status: None,
            dlss_catalog: Vec::new(),
            dlss_manifest_rx: None,
            dlss_selected_ver: HashMap::new(),
            dlss_apply_rx: None,
            dlss_downloading_label: None,
            status_toast: None,
            dwm_applied: false,
            lang: load_lang(),
            mpo_disabled: is_mpo_disabled(),
        };

        match NvApiClient::init() {
            Ok(client) => {
                app.profiles = client.list_profile_names();
                app.nvapi = Some(client);
                app.rescan_installed_programs();
                app.load_current_profile();
            }
            Err(err) => {
                app.nvapi_error = Some(err);
                for def in ESSENTIAL_SETTINGS {
                    app.states.insert(
                        def.id,
                        SettingState {
                            original: def.default_value,
                            current: def.default_value,
                            is_user_defined: false,
                        },
                    );
                }
            }
        }

        app.start_dlss_manifest_fetch();
        app
    }

    fn rescan_installed_programs(&mut self) {
        let extra = self.custom_game_dirs.clone();
        let (tx, rx) = mpsc::channel();
        self.scan_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(scan_installed_executables(&extra));
        });
    }

    fn finish_program_scan(&mut self, scanned: Vec<(String, std::path::PathBuf)>) {
        let Some(ref client) = self.nvapi else { return };
        let mut found = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut icon_jobs: Vec<(String, std::path::PathBuf)> = Vec::new();
        self.program_exe_paths.clear();

        for (exe, full_path) in scanned {
            if let Some(prof) = client.find_profile_by_exe(&exe) {
                if seen.insert(prof.to_lowercase()) {
                    self.program_exe_paths.insert(prof.clone(), full_path.clone());
                    icon_jobs.push((prof.clone(), full_path));
                    found.push(prof);
                }
            }
        }
        found.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
        if self.last_program_profile.is_empty() {
            if let Some(first_prog) = found.first().or_else(|| self.profiles.iter().find(|p| p.as_str() != GLOBAL_PROFILE_LABEL)) {
                self.last_program_profile = first_prog.clone();
            }
        }
        self.installed_profiles = found;

        if !icon_jobs.is_empty() {
            let (tx, rx) = mpsc::channel();
            self.icon_rx = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(extract_program_icons_24(&icon_jobs));
            });
        }
    }

    fn load_current_profile(&mut self) {
        self.states.clear();
        let Some(ref client) = self.nvapi else { return };
        for def in ESSENTIAL_SETTINGS {
            if def.id == catalog::ANISO_SETTING_ID {
                let mode = client.read_dword_setting(&self.current_profile, catalog::ANISO_MODE_ID);
                let lvl = client.read_dword_setting(&self.current_profile, catalog::ANISO_SETTING_ID);
                let val = if mode.value.unwrap_or(0) == 0 {
                    catalog::ANISO_APP_CONTROLLED
                } else {
                    lvl.value.unwrap_or(1)
                };
                self.states.insert(
                    def.id,
                    SettingState {
                        original: val,
                        current: val,
                        is_user_defined: mode.is_user_defined || lvl.is_user_defined,
                    },
                );
                continue;
            }
            let read = client.read_dword_setting(&self.current_profile, def.id);
            let val = read.value.unwrap_or(def.default_value);
            self.states.insert(
                def.id,
                SettingState {
                    original: val,
                    current: val,
                    is_user_defined: read.is_user_defined,
                },
            );
        }
    }

    fn pending_count(&self) -> usize {
        self.states.values().filter(|s| s.is_modified()).count() + self.dlss_selected_ver.len()
    }

    fn apply_changes(&mut self, now: f64) {
        // 1. Handle any pending DLSS version downloads selected in dropdowns
        if let Some((&setting_id, ver)) = self.dlss_selected_ver.iter().next() {
            let ver = ver.clone();
            let kind = match setting_id {
                0x10E41E02 => "dlss_d",
                0x10E41E03 => "dlss_g",
                _ => "dlss",
            };
            if let Some(entry) = self.dlss_catalog.iter().find(|e| e.kind == kind && e.version == ver).cloned() {
                if !entry.is_downloaded {
                    let prefix = tr(self.lang, "Descargando DLSS v", "Downloading DLSS v");
                    self.dlss_downloading_label = Some(format!("{prefix}{}...", entry.version));
                    let (tx, rx) = mpsc::channel();
                    self.dlss_apply_rx = Some(rx);
                    std::thread::spawn(move || {
                        let res = download_dlss_version(&entry.kind, &entry.version, &entry.download_url);
                        let _ = tx.send((setting_id, entry.version, res));
                    });
                    return;
                } else {
                    let known = self.program_exe_paths.get(&self.current_profile).map(|p| p.as_path());
                    let msg = apply_dlss_dll_auto_or_pick(kind, &ver, known);
                    self.dlss_selected_ver.remove(&setting_id);
                    self.status_toast = Some((msg, false, now));
                }
            } else {
                self.dlss_selected_ver.remove(&setting_id);
            }
        }

        // 2. Apply NVAPI DWORD changes
        let mut changes: Vec<(u32, u32)> = Vec::new();
        for (&id, s) in &self.states {
            if !s.is_modified() {
                continue;
            }
            if id == catalog::ANISO_SETTING_ID {
                if s.current == catalog::ANISO_APP_CONTROLLED {
                    changes.push((catalog::ANISO_MODE_ID, 0));
                    changes.push((catalog::ANISO_SETTING_ID, 1));
                } else {
                    changes.push((catalog::ANISO_MODE_ID, 1));
                    changes.push((catalog::ANISO_SETTING_ID, s.current));
                }
            } else {
                changes.push((id, s.current));
            }
        }

        if changes.is_empty() {
            return;
        }

        let Some(ref client) = self.nvapi else {
            self.status_toast = Some((tr(self.lang, "NVAPI no inicializado.", "NVAPI not initialized.").into(), true, now));
            return;
        };

        match client.apply_dword_changes(&self.current_profile, &changes) {
            Ok(()) => {
                // Auto-restore .bak DLL if user switched back to "Predeterminada (del juego)" on a known game
                if let Some(exe_path) = self.program_exe_paths.get(&self.current_profile).cloned() {
                    for &(id, val) in &changes {
                        if val == 0 && (id == 0x10E41E01 || id == 0x10E41E02 || id == 0x10E41E03) {
                            let kind = match id {
                                0x10E41E02 => "dlss_d",
                                0x10E41E03 => "dlss_g",
                                _ => "dlss",
                            };
                            if let Some(restored_msg) = try_restore_dlss_bak_for_exe(kind, &exe_path) {
                                self.status_toast = Some((restored_msg, false, now));
                            }
                        }
                    }
                }
                self.load_current_profile();
                if self.status_toast.is_none() {
                    let msg = match self.lang {
                        Lang::Es => format!("{} cambio(s) aplicados al driver.", changes.len()),
                        Lang::En => format!("{} change(s) applied to driver.", changes.len()),
                    };
                    self.status_toast = Some((msg, false, now));
                }
            }
            Err(e) => {
                self.status_toast = Some((e, true, now));
            }
        }
    }

    fn reset_single_setting(&mut self, id: u32, now: f64) {
        if let Some(st) = self.states.get_mut(&id) {
            if st.is_modified() {
                st.current = st.original;
                return;
            }
        }
        if let Some(ref client) = self.nvapi {
            match client.reset_setting(&self.current_profile, id) {
                Ok(()) => {
                    self.load_current_profile();
                    self.status_toast = Some((
                        tr(self.lang, "Ajuste restaurado a predeterminado.", "Setting restored to default.").into(),
                        false,
                        now,
                    ));
                }
                Err(e) => {
                    self.status_toast = Some((e, true, now));
                }
            }
        }
    }

    fn count_for(&self, cat: Category) -> usize {
        if cat == Category::All {
            ESSENTIAL_SETTINGS.len()
        } else {
            ESSENTIAL_SETTINGS.iter().filter(|s| s.category == cat).count()
        }
    }

    fn render_sidebar(&mut self, ctx: &egui::Context, _now: f64) {
        egui::SidePanel::left("lite_sidebar")
            .resizable(false)
            .exact_width(92.0)
            .frame(
                egui::Frame::none()
                    .fill(SIDEBAR_BOT)
                    .stroke(egui::Stroke::new(1.0_f32, OUTLINE_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(8.0, 14.0)),
            )
            .show(ctx, |ui| {
                // Subtle sidebar vertical gradient
                let panel_rect = ui.max_rect().expand2(egui::vec2(8.0, 14.0));
                paint_gradient_rect(ui.painter(), panel_rect, SIDEBAR_TOP, SIDEBAR_TOP, SIDEBAR_BOT, SIDEBAR_BOT);

                ui.add_space(6.0);

                if fluent_sidebar_nav(ui, tr(self.lang, "Gráficos", "Graphics"), NavIcon::Graphics, self.section == Section::Graphics).clicked() {
                    self.section = Section::Graphics;
                }
                ui.add_space(8.0);
                if fluent_sidebar_nav(ui, tr(self.lang, "Controlador", "Driver"), NavIcon::Driver, self.section == Section::Driver).clicked() {
                    self.section = Section::Driver;
                    if self.driver_info.is_none() {
                        self.driver_info = Some(DriverSystemInfo::fetch());
                    }
                }
                ui.add_space(8.0);
                if fluent_sidebar_nav(ui, tr(self.lang, "Ajustes", "Settings"), NavIcon::Settings, self.section == Section::Settings).clicked() {
                    self.section = Section::Settings;
                }

                // Bottom compact driver version
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    let drv_text = self
                        .nvapi
                        .as_ref()
                        .map(|c| format!("v{}", c.driver_version))
                        .unwrap_or_else(|| tr(self.lang, "Sin NVAPI", "No NVAPI").into());
                    ui.label(egui::RichText::new(drv_text).size(10.5).color(TEXT_SECONDARY));
                });
            });
    }

    fn render_graphics(&mut self, ui: &mut egui::Ui, now: f64) {
        let lang = self.lang;
        // Clean Header: "Gráficos" + actions + underline tabs (Programa / Global)
        egui::Frame::none()
            .stroke(egui::Stroke::new(1.0_f32, OUTLINE_SUBTLE))
            .inner_margin(egui::Margin { left: 28.0, right: 28.0, top: 16.0, bottom: 0.0 })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_min_height(36.0);
                    ui.label(egui::RichText::new(tr(lang, "Gráficos", "Graphics")).size(22.0).strong().color(TEXT_PRIMARY));

                    with_right_align(ui, |ui| {
                        let pending = self.pending_count();
                        if fluent_primary_button_enabled(ui, tr(lang, "Aplicar", "Apply"), pending > 0).clicked() {
                            self.apply_changes(now);
                        }
                        if pending > 0 {
                            ui.add_space(4.0);
                            if fluent_glass_button(ui, tr(lang, "Descartar", "Discard"), false).clicked() {
                                self.dlss_selected_ver.clear();
                                self.load_current_profile();
                            }
                        }
                        ui.add_space(6.0);
                        if fluent_glass_button(ui, "↺", false).on_hover_text(tr(lang, "Restaurar perfil a valores NVIDIA", "Restore profile to NVIDIA defaults")).clicked() {
                            if let Some(ref client) = self.nvapi {
                                match client.restore_profile_defaults(&self.current_profile) {
                                    Ok(()) => {
                                        self.load_current_profile();
                                        self.status_toast = Some((tr(lang, "Perfil restaurado a valores NVIDIA.", "Profile restored to NVIDIA defaults.").into(), false, now));
                                    }
                                    Err(e) => self.status_toast = Some((e, true, now)),
                                }
                            }
                        }
                        ui.add_space(6.0);
                        ui.add_sized(
                            [190.0, 34.0],
                            egui::TextEdit::singleline(&mut self.setting_search)
                                .hint_text(tr(lang, "Buscar ajuste...", "Search setting..."))
                                .margin(egui::Margin::symmetric(10.0, 8.0)),
                        );
                    });
                });

                ui.add_space(10.0);

                // Underline Tabs: Configuración de programa | Configuración global
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if fluent_underline_tab(ui, tr(lang, "Configuración de programa", "Program settings"), self.graphics_tab == GraphicsTab::Program).clicked() {
                        if self.graphics_tab != GraphicsTab::Program {
                            self.graphics_tab = GraphicsTab::Program;
                            if !self.last_program_profile.is_empty() {
                                self.current_profile = self.last_program_profile.clone();
                                self.load_current_profile();
                            }
                        }
                    }
                    if fluent_underline_tab(ui, tr(lang, "Configuración global", "Global settings"), self.graphics_tab == GraphicsTab::Global).clicked() {
                        if self.graphics_tab != GraphicsTab::Global {
                            self.graphics_tab = GraphicsTab::Global;
                            self.current_profile = GLOBAL_PROFILE_LABEL.to_string();
                            self.load_current_profile();
                        }
                    }
                });
            });

        // Body: optional left program list (Program tab) + right settings area
        if self.graphics_tab == GraphicsTab::Program {
            egui::SidePanel::left("programs_list_panel")
                .resizable(false)
                .exact_width(230.0)
                .frame(
                    egui::Frame::none()
                        .fill(SIDEBAR_BOT)
                        .stroke(egui::Stroke::new(1.0_f32, OUTLINE_SUBTLE))
                        .inner_margin(egui::Margin::symmetric(12.0, 12.0)),
                )
                .show_inside(ui, |ui| {
                    let source_list: &[String] = if self.show_all_profiles {
                        &self.profiles
                    } else {
                        &self.installed_profiles
                    };
                    let prog_count = if self.show_all_profiles {
                        self.profiles.len().saturating_sub(1)
                    } else {
                        self.installed_profiles.len()
                    };

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{prog_count} {}", tr(lang, "Programas", "Programs")))
                                .size(12.0)
                                .strong()
                                .color(TEXT_SECONDARY),
                        );
                        with_right_align(ui, |ui| {
                            let toggle_lbl = if self.show_all_profiles {
                                tr(lang, "Ver instalados", "Show installed")
                            } else {
                                tr(lang, "Ver todos", "Show all")
                            };
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new(toggle_lbl).size(11.0).color(NV_GREEN))
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(egui::Stroke::NONE),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.show_all_profiles = !self.show_all_profiles;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.add_sized(
                        [ui.available_width(), 32.0],
                        egui::TextEdit::singleline(&mut self.profile_search)
                            .hint_text(tr(lang, "Buscar programa...", "Search program..."))
                            .margin(egui::Margin::symmetric(10.0, 6.0)),
                    );
                    ui.add_space(8.0);

                    let q = self.profile_search.trim().to_lowercase();
                    let mut picked: Option<String> = None;

                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let mut shown = 0usize;
                            for p in source_list {
                                if p == GLOBAL_PROFILE_LABEL {
                                    continue;
                                }
                                if !q.is_empty() && !p.to_lowercase().contains(&q) {
                                    continue;
                                }
                                let active = self.current_profile == *p;
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(ui.available_width(), 34.0),
                                    egui::Sense::click(),
                                );
                                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                if ui.is_rect_visible(rect) {
                                    let bg = if active {
                                        Color32::from_rgb(0x22, 0x27, 0x33)
                                    } else if resp.hovered() {
                                        Color32::from_rgb(0x1B, 0x1F, 0x29)
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    ui.painter().rect_filled(rect, egui::Rounding::same(7.0), bg);
                                    if active {
                                        let bar = egui::Rect::from_min_size(
                                            egui::pos2(rect.left() + 2.0, rect.top() + 7.0),
                                            egui::vec2(3.0, rect.height() - 14.0),
                                        );
                                        ui.painter().rect_filled(bar, egui::Rounding::same(1.5), NV_GREEN);
                                    }
                                    let icon_rect = egui::Rect::from_min_size(
                                        egui::pos2(rect.left() + 10.0, rect.center().y - 10.0),
                                        egui::vec2(20.0, 20.0),
                                    );
                                    if let Some(tex) = self.program_icons.get(p) {
                                        ui.painter().image(
                                            tex.id(),
                                            icon_rect,
                                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                    } else {
                                        ui.painter().rect_filled(icon_rect, egui::Rounding::same(4.0), CONTROL_BG_HOVER);
                                        ui.painter().circle_filled(icon_rect.center(), 4.0, TEXT_MUTED);
                                    }
                                    ui.painter().text(
                                        egui::pos2(rect.left() + 38.0, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        p,
                                        egui::FontId::proportional(12.5),
                                        if active || resp.hovered() { TEXT_PRIMARY } else { TEXT_SECONDARY },
                                    );
                                }
                                if resp.clicked() && !active {
                                    picked = Some(p.clone());
                                }
                                shown += 1;
                                if shown >= 150 {
                                    ui.add_space(6.0);
                                    ui.label(
                                        egui::RichText::new(tr(lang, "Escribe para filtrar más...", "Type to filter more..."))
                                            .size(11.0)
                                            .color(TEXT_SECONDARY),
                                    );
                                    break;
                                }
                            }
                        });

                    if let Some(new_prof) = picked {
                        self.last_program_profile = new_prof.clone();
                        self.current_profile = new_prof;
                        self.load_current_profile();
                    }
                });
        }

        ui.add_space(12.0);

        // Selected program title banner when in Program tab
        if self.graphics_tab == GraphicsTab::Program {
            egui::Frame::none()
                .inner_margin(egui::Margin::symmetric(24.0, 0.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if let Some(tex) = self.program_icons.get(&self.current_profile) {
                            ui.image((tex.id(), egui::vec2(22.0, 22.0)));
                            ui.add_space(4.0);
                        }
                        ui.label(
                            egui::RichText::new(&self.current_profile)
                                .size(15.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                    });
                });
            ui.add_space(8.0);
        }

        // Centered Horizontal Category Pill Bar (pixel-exact centering)
        let cats = [
            Category::All,
            Category::Performance,
            Category::Dlss,
            Category::Quality,
            Category::System,
        ];
        let mut est_bar_w = 8.0_f32; // inner frame padding (4*2)
        for (idx, cat) in cats.iter().enumerate() {
            let txt = format!("{}  {}", cat.label(lang), self.count_for(*cat));
            let g = ui.painter().layout_no_wrap(txt, egui::FontId::proportional(12.5), TEXT_PRIMARY);
            est_bar_w += g.size().x + 28.0;
            if idx > 0 {
                est_bar_w += 4.0;
            }
        }
        let side_pad = ((ui.available_width() - est_bar_w) * 0.5).max(12.0);
        ui.horizontal(|ui| {
            ui.add_space(side_pad);
            egui::Frame::none()
                .fill(WELL_BG)
                .stroke(egui::Stroke::new(1.0_f32, OUTLINE_DARK))
                .rounding(egui::Rounding::same(11.0))
                .inner_margin(egui::Margin::same(4.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for cat in cats {
                            let count = self.count_for(cat);
                            if fluent_horizontal_tab(ui, cat.label(lang), count, self.category == cat).clicked() {
                                self.category = cat;
                            }
                        }
                    });
                });
        });

        ui.add_space(10.0);

        // Error banner if NVAPI unavailable
        if let Some(ref err) = self.nvapi_error {
            egui::Frame::none()
                .inner_margin(egui::Margin::symmetric(24.0, 0.0))
                .show(ui, |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(0x2B, 0x14, 0x16))
                        .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(0x9E, 0x32, 0x36)))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(err).color(TEXT_PRIMARY).size(12.0));
                        });
                });
            ui.add_space(8.0);
        }

        // Scrollable Essential Cards
        let query = self.setting_search.trim().to_lowercase();
        let mut reset_req: Option<u32> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::none()
                    .inner_margin(egui::Margin::symmetric(24.0, 6.0))
                    .show(ui, |ui| {
                        for def in ESSENTIAL_SETTINGS {
                            if self.category != Category::All && def.category != self.category {
                                continue;
                            }
                            if !query.is_empty()
                                && !def.title_for(lang).to_lowercase().contains(&query)
                                && !def.desc_for(lang).to_lowercase().contains(&query)
                            {
                                continue;
                            }

                            self.render_setting_card(ui, def, &mut reset_req);
                            ui.add_space(6.0);
                        }
                        ui.add_space(18.0);
                    });
            });

        if let Some(id) = reset_req {
            self.dlss_selected_ver.remove(&id);
            self.reset_single_setting(id, now);
        }
    }

    fn start_dlss_manifest_fetch(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.dlss_manifest_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(fetch_dlss_manifest());
        });
    }

    fn poll_dlss_background_tasks(&mut self, now: f64) {
        if let Some(ref rx) = self.dlss_manifest_rx {
            if let Ok(res) = rx.try_recv() {
                if let Ok(list) = res {
                    self.dlss_catalog = list;
                }
                self.dlss_manifest_rx = None;
            }
        }

        if let Some(ref rx) = self.dlss_apply_rx {
            if let Ok((setting_id, ver, res)) = rx.try_recv() {
                self.dlss_downloading_label = None;
                self.dlss_apply_rx = None;
                let kind = match setting_id {
                    0x10E41E02 => "dlss_d",
                    0x10E41E03 => "dlss_g",
                    _ => "dlss",
                };
                match res {
                    Ok(_) => {
                        for item in &mut self.dlss_catalog {
                            if item.kind == kind && item.version == ver {
                                item.is_downloaded = true;
                            }
                        }
                        let known = self.program_exe_paths.get(&self.current_profile).map(|p| p.as_path());
                        let msg = apply_dlss_dll_auto_or_pick(kind, &ver, known);
                        self.dlss_selected_ver.remove(&setting_id);
                        self.status_toast = Some((msg, false, now));
                    }
                    Err(e) => {
                        self.status_toast = Some((e, true, now));
                    }
                }
            }
        }
    }

    fn render_setting_card(&mut self, ui: &mut egui::Ui, def: &SettingDef, reset_req: &mut Option<u32>) {
        let lang = self.lang;
        let Some(state) = self.states.get_mut(&def.id) else { return };
        let modified = state.is_modified();
        let user_def = state.is_user_defined;

        show_gradient_card(ui, modified, |ui| {
            ui.horizontal(|ui| {
                // Left: Title + badge + description
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 340.0).max(260.0));
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(def.title_for(lang)).size(13.5).strong().color(TEXT_PRIMARY));
                        if modified || user_def {
                            ui.add_space(6.0);
                            let badge = if modified {
                                tr(lang, "Pendiente", "Pending")
                            } else {
                                tr(lang, "Personalizado", "Custom")
                            };
                            egui::Frame::none()
                                .fill(Color32::from_rgb(0x1D, 0x2C, 0x16))
                                .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(0x3E, 0x66, 0x10)))
                                .rounding(egui::Rounding::same(5.0))
                                .inner_margin(egui::Margin::symmetric(7.0, 1.5))
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new(badge).size(10.0).strong().color(NV_GREEN));
                                });
                        }
                    });
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(def.desc_for(lang)).size(11.5).color(TEXT_MUTED));
                });

                // Right: Control + Reset
                with_right_align(ui, |ui| {
                    if modified || user_def {
                        if fluent_glass_button(ui, "↺", false).on_hover_text(tr(lang, "Restaurar valor", "Restore default")).clicked() {
                            *reset_req = Some(def.id);
                        }
                        ui.add_space(6.0);
                    }

                    match def.kind {
                        ControlKind::Toggle => {
                            let mut on = state.current != 0;
                            if fluent_toggle(ui, &mut on).changed() {
                                state.current = if on { 1 } else { 0 };
                            }
                        }
                        ControlKind::Segmented => {
                            fluent_segmented(ui, &mut state.current, def.options, lang);
                        }
                        ControlKind::Dropdown => {
                            if def.id == 0x10E41E01 || def.id == 0x10E41E02 || def.id == 0x10E41E03 {
                                let (kind, ver) = match def.id {
                                    0x10E41E01 => ("dlss", &self.dlss_versions.sr),
                                    0x10E41E02 => ("dlss_d", &self.dlss_versions.rr),
                                    _ => ("dlss_g", &self.dlss_versions.fg),
                                };
                                let global_prefix = tr(lang, "Driver global", "Global driver");
                                let latest_lbl = if def.id == 0x10E41E03 {
                                    format!("{global_prefix} (v{ver})")
                                } else {
                                    format!("{global_prefix} (v{ver} • Transformer)")
                                };
                                let game_default_lbl = tr(lang, "Predeterminada (del juego)", "Default (game)");
                                let selected_custom = self.dlss_selected_ver.get(&def.id).cloned();
                                let cur_label = if let Some(ref custom_v) = selected_custom {
                                    format!("v{custom_v} (DLL)")
                                } else if state.current == 0 {
                                    game_default_lbl.to_string()
                                } else {
                                    latest_lbl.clone()
                                };

                                let catalog_items: Vec<DlssCatalogEntry> = self
                                    .dlss_catalog
                                    .iter()
                                    .filter(|e| e.kind == kind)
                                    .cloned()
                                    .collect();

                                egui::ComboBox::from_id_salt(egui::Id::new(("dd_dlss", def.id)))
                                    .width(260.0)
                                    .selected_text(egui::RichText::new(&cur_label).size(12.5).color(TEXT_PRIMARY))
                                    .show_ui(ui, |ui| {
                                        ui.spacing_mut().item_spacing.y = 3.0;
                                        for (val, lbl) in [(0u32, game_default_lbl), (1u32, latest_lbl.as_str())] {
                                            let is_sel = selected_custom.is_none() && state.current == val;
                                            if ui
                                                .selectable_label(
                                                    is_sel,
                                                    egui::RichText::new(lbl)
                                                        .size(12.5)
                                                        .color(if is_sel { NV_GREEN } else { TEXT_PRIMARY }),
                                                )
                                                .clicked()
                                            {
                                                self.dlss_selected_ver.remove(&def.id);
                                                state.current = val;
                                            }
                                        }

                                        if !catalog_items.is_empty() {
                                            ui.separator();
                                            let norm_driver = ver.trim_end_matches(".0");
                                            let installed_tag = tr(lang, "Instalado", "Installed");
                                            for entry in &catalog_items {
                                                let is_driver_ver = entry.version.trim_end_matches(".0") == norm_driver;
                                                let already_have = entry.is_downloaded || is_driver_ver;
                                                let is_sel = selected_custom.as_deref() == Some(entry.version.as_str())
                                                    || (is_driver_ver && selected_custom.is_none() && state.current == 1);
                                                let icon = if already_have { "•" } else { "↓" };
                                                let row_lbl = if is_driver_ver {
                                                    format!("{icon}  v{} ({installed_tag})", entry.version)
                                                } else if entry.is_downloaded {
                                                    format!("{icon}  v{} (Local)", entry.version)
                                                } else {
                                                    format!("{icon}  v{}", entry.version)
                                                };
                                                let color = if is_sel {
                                                    NV_GREEN
                                                } else if already_have {
                                                    TEXT_PRIMARY
                                                } else {
                                                    TEXT_SECONDARY
                                                };
                                                if ui
                                                    .selectable_label(is_sel, egui::RichText::new(row_lbl).size(12.5).color(color))
                                                    .clicked()
                                                {
                                                    if is_driver_ver {
                                                        self.dlss_selected_ver.remove(&def.id);
                                                        state.current = 1;
                                                    } else {
                                                        self.dlss_selected_ver.insert(def.id, entry.version.clone());
                                                    }
                                                }
                                            }
                                        }
                                    });
                            } else {
                                let cur_label = option_label_for(def, state.current, lang);
                                fluent_dropdown(
                                    ui,
                                    egui::Id::new(("dd", def.id)),
                                    &mut state.current,
                                    &cur_label,
                                    def.options,
                                    lang,
                                );
                            }
                        }
                    }
                });
            });
        });
    }

    fn start_update_check(&mut self) {
        if self.checking_update {
            return;
        }
        let installed = self
            .nvapi
            .as_ref()
            .map(|c| c.driver_version.clone())
            .unwrap_or_else(|| "0".into());
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        self.checking_update = true;
        std::thread::spawn(move || {
            let res = check_latest_driver(&installed);
            let _ = tx.send(res);
        });
    }

    fn render_driver(&mut self, ui: &mut egui::Ui, now: f64) {
        if let Some(ref rx) = self.update_rx {
            if let Ok(res) = rx.try_recv() {
                self.status_toast = Some((res.message.clone(), false, now));
                self.update_result = Some(res);
                self.checking_update = false;
                self.update_rx = None;
            }
        }

        if self.driver_info.is_none() {
            self.driver_info = Some(DriverSystemInfo::fetch());
        }
        let info = self.driver_info.clone().unwrap_or_default();
        let installed_ver = self
            .nvapi
            .as_ref()
            .map(|c| c.driver_version.clone())
            .unwrap_or_else(|| "--".into());
        let branch = self
            .nvapi
            .as_ref()
            .map(|c| c.driver_branch.clone())
            .unwrap_or_default();

        let lang = self.lang;
        // Clean Header: "Controlador" + Buscar actualización + Reinstalar
        egui::Frame::none()
            .stroke(egui::Stroke::new(1.0_f32, OUTLINE_SUBTLE))
            .inner_margin(egui::Margin::symmetric(28.0, 16.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_min_height(36.0);
                    ui.label(egui::RichText::new(tr(lang, "Controlador", "Driver")).size(22.0).strong().color(TEXT_PRIMARY));

                    with_right_align(ui, |ui| {
                        let check_label = if self.checking_update {
                            tr(lang, "Buscando...", "Checking...")
                        } else {
                            tr(lang, "Buscar actualización", "Check for updates")
                        };
                        if fluent_primary_button(ui, check_label).clicked() {
                            self.start_update_check();
                        }
                        ui.add_space(6.0);
                        if fluent_glass_button(ui, tr(lang, "Reinstalar", "Reinstall"), false).clicked() {
                            self.driver_install_is_update = false;
                            self.show_clean_installer = !self.show_clean_installer;
                        }
                        ui.add_space(6.0);
                        if fluent_glass_button(ui, "↺", false).on_hover_text(tr(lang, "Actualizar información", "Refresh info")).clicked() {
                            if let Some(ref client) = self.nvapi {
                                let _ = client.reload();
                                self.load_current_profile();
                            }
                            self.driver_info = Some(DriverSystemInfo::fetch());
                            self.status_toast = Some((tr(lang, "Información del controlador actualizada.", "Driver info refreshed.").into(), false, now));
                        }
                    });
                });
            });

        // Single unified, well-aligned Driver Card
        egui::Frame::none()
            .inner_margin(egui::Margin::symmetric(28.0, 20.0))
            .show(ui, |ui| {
                let has_update = self.update_result.as_ref().map(|u| u.update_available).unwrap_or(false);
                show_gradient_card(ui, has_update, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(tr(lang, "CONTROLADOR INSTALADO", "INSTALLED DRIVER")).size(10.0).strong().color(NV_GREEN));
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(format!("{} {installed_ver}", tr(lang, "Versión", "Version")))
                                    .size(22.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.add_space(3.0);
                            ui.label(
                                egui::RichText::new(format!("{}  •  {}", info.gpu_name, info.vram_total))
                                    .size(12.5)
                                    .color(TEXT_MUTED),
                            );
                        });

                        with_right_align(ui, |ui| {
                            if let Some(ref upd) = self.update_result.clone() {
                                if upd.update_available && upd.download_url.is_some() {
                                    let ver_str = upd.latest_version.as_deref().unwrap_or("?");
                                    let btn_lbl = match lang {
                                        Lang::Es => format!("Actualizar a v{ver_str}"),
                                        Lang::En => format!("Update to v{ver_str}"),
                                    };
                                    if fluent_primary_button(ui, &btn_lbl).clicked() {
                                        self.driver_install_is_update = true;
                                        self.show_clean_installer = true;
                                    }
                                    ui.add_space(10.0);
                                    egui::Frame::none()
                                        .fill(Color32::from_rgb(0x1D, 0x2C, 0x16))
                                        .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(0x3E, 0x66, 0x10)))
                                        .rounding(egui::Rounding::same(6.0))
                                        .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                                        .show(ui, |ui| {
                                            let badge_txt = match lang {
                                                Lang::Es => format!("Disponible: v{ver_str}"),
                                                Lang::En => format!("Available: v{ver_str}"),
                                            };
                                            ui.label(egui::RichText::new(badge_txt).size(11.5).strong().color(NV_GREEN));
                                        });
                                } else if !upd.update_available {
                                    ui.label(
                                        egui::RichText::new(tr(lang, "Al día", "Up to date"))
                                            .size(12.0)
                                            .color(NV_GREEN),
                                    );
                                }
                            }
                        });
                    });

                    ui.add_space(14.0);
                    let sep_rect = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover()).0;
                    ui.painter().rect_filled(sep_rect, egui::Rounding::ZERO, OUTLINE_SUBTLE);
                    ui.add_space(12.0);

                    // Clean 2-column aligned details
                    egui::Grid::new("driver_details_grid")
                        .num_columns(2)
                        .spacing([24.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(tr(lang, "Rama", "Branch")).size(12.0).color(TEXT_MUTED));
                            ui.label(
                                egui::RichText::new(if branch.is_empty() { "--" } else { &branch })
                                    .size(12.0)
                                    .color(TEXT_PRIMARY),
                            );
                            ui.end_row();

                            ui.label(egui::RichText::new(tr(lang, "Modelos DLSS", "DLSS Models")).size(12.0).color(TEXT_MUTED));
                            ui.label(egui::RichText::new(&info.dlss_summary).size(12.0).color(TEXT_PRIMARY));
                            ui.end_row();
                        });
                });
            });

        // Centered Modal Popup for Clean Install / Reinstall
        if self.show_clean_installer {
            if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
                self.show_clean_installer = false;
            }
            let screen = ui.ctx().screen_rect();
            egui::Area::new(egui::Id::new("clean_install_scrim"))
                .fixed_pos(screen.min)
                .order(egui::Order::Middle)
                .show(ui.ctx(), |ui| {
                    let (_, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                    ui.painter().rect_filled(screen, egui::Rounding::ZERO, Color32::from_black_alpha(150));
                    if resp.clicked() {
                        self.show_clean_installer = false;
                    }
                });

            egui::Area::new(egui::Id::new("clean_install_modal"))
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(0x16, 0x1A, 0x23))
                        .stroke(egui::Stroke::new(1.0_f32, OUTLINE_DARK_HOVER))
                        .rounding(egui::Rounding::same(12.0))
                        .shadow(egui::epaint::Shadow {
                            offset: egui::vec2(0.0, 12.0),
                            blur: 32.0,
                            spread: 0.0,
                            color: Color32::from_black_alpha(190),
                        })
                        .inner_margin(egui::Margin::symmetric(24.0, 20.0))
                        .show(ui, |ui| {
                            ui.set_min_size(egui::vec2(440.0, 405.0));
                            ui.set_max_size(egui::vec2(440.0, 405.0));
                            ui.label(egui::RichText::new(tr(lang, "Instalación / Reinstalación", "Install / Reinstall")).size(17.0).strong().color(TEXT_PRIMARY));
                            ui.add_space(12.0);

                            // Mode selector: Solo driver | Personalizado
                            let mut mode_val: u32 = if self.clean_opts.driver_only { 0 } else { 1 };
                            let mode_opts = [
                                catalog::SettingOption { label: "Solo driver", label_en: "Driver only", value: 0 },
                                catalog::SettingOption { label: "Personalizado", label_en: "Custom", value: 1 },
                            ];
                            if fluent_segmented(ui, &mut mode_val, &mode_opts, lang) {
                                self.clean_opts.driver_only = mode_val == 0;
                            }

                            ui.add_space(10.0);

                            let locked_mode = self.clean_opts.driver_only;
                            let grey_lbl = Color32::from_rgb(0x60, 0x68, 0x76);

                            egui::Grid::new("clean_install_unified_grid")
                                .num_columns(2)
                                .spacing([28.0, 9.0])
                                .show(ui, |ui| {
                                    // 1. Display.Driver (always ON, locked in both modes)
                                    ui.label(egui::RichText::new("Display.Driver").size(12.5).color(grey_lbl));
                                    ui.add_enabled_ui(false, |ui| {
                                        let mut always_on = true;
                                        fluent_toggle(ui, &mut always_on);
                                    });
                                    ui.end_row();

                                    // 2. HDMI / DisplayPort Audio
                                    let row_col = if locked_mode { grey_lbl } else { TEXT_PRIMARY };
                                    ui.label(egui::RichText::new(tr(lang, "Audio HDMI / DisplayPort", "HDMI / DisplayPort Audio")).size(12.5).color(row_col));
                                    ui.add_enabled_ui(!locked_mode, |ui| {
                                        let mut v = if locked_mode { false } else { self.clean_opts.include_hdaudio };
                                        if fluent_toggle(ui, &mut v).changed() && !locked_mode {
                                            self.clean_opts.include_hdaudio = v;
                                        }
                                    });
                                    ui.end_row();

                                    // 3. PhysX
                                    ui.label(egui::RichText::new("PhysX System Software").size(12.5).color(row_col));
                                    ui.add_enabled_ui(!locked_mode, |ui| {
                                        let mut v = if locked_mode { false } else { self.clean_opts.include_physx };
                                        if fluent_toggle(ui, &mut v).changed() && !locked_mode {
                                            self.clean_opts.include_physx = v;
                                        }
                                    });
                                    ui.end_row();

                                    // 4. NVIDIA App / Overlay
                                    ui.label(egui::RichText::new("NVIDIA App / Overlay").size(12.5).color(row_col));
                                    ui.add_enabled_ui(!locked_mode, |ui| {
                                        let mut v = if locked_mode { false } else { self.clean_opts.include_nvapp };
                                        if fluent_toggle(ui, &mut v).changed() && !locked_mode {
                                            self.clean_opts.include_nvapp = v;
                                        }
                                    });
                                    ui.end_row();

                                    // 5. Telemetry
                                    ui.label(egui::RichText::new(tr(lang, "Telemetría NVIDIA", "NVIDIA Telemetry")).size(12.5).color(row_col));
                                    ui.add_enabled_ui(!locked_mode, |ui| {
                                        let mut v = if locked_mode { false } else { self.clean_opts.include_telemetry };
                                        if fluent_toggle(ui, &mut v).changed() && !locked_mode {
                                            self.clean_opts.include_telemetry = v;
                                        }
                                    });
                                    ui.end_row();

                                    // 6. MPO (Multiplane Overlay): OFF = disabled (locked OFF in Driver-only, toggleable in Custom)
                                    ui.label(egui::RichText::new("MPO (Multiplane Overlay)").size(12.5).color(row_col));
                                    ui.add_enabled_ui(!locked_mode, |ui| {
                                        let mut mpo_on = if locked_mode { false } else { !self.clean_opts.disable_mpo };
                                        if fluent_toggle(ui, &mut mpo_on).changed() && !locked_mode {
                                            self.clean_opts.disable_mpo = !mpo_on;
                                        }
                                    });
                                    ui.end_row();

                                    // 7. Keep my settings (always interactive)
                                    ui.label(egui::RichText::new(tr(lang, "Conservar mis ajustes", "Keep my settings")).size(12.5).color(TEXT_PRIMARY));
                                    fluent_toggle(ui, &mut self.clean_opts.keep_settings);
                                    ui.end_row();
                                });

                            ui.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), |ui| {
                                ui.horizontal(|ui| {
                                    if fluent_primary_button(ui, tr(lang, "Iniciar instalación", "Start installation")).clicked() {
                                        let dl = self.update_result.as_ref().and_then(|r| r.download_url.clone());
                                        let ver_owned = installed_ver.clone();
                                        let use_cache = !self.driver_install_is_update;
                                        let opts_copy = self.clean_opts.clone();
                                        let (tx, rx) = mpsc::channel();
                                        self.driver_install_rx = Some(rx);
                                        self.driver_install_status = Some((
                                            tr(lang, "Preparando instalación...", "Preparing installation...").into(),
                                            None,
                                        ));
                                        std::thread::spawn(move || {
                                            run_managed_driver_install(&ver_owned, dl, use_cache, opts_copy, tx);
                                        });
                                        self.show_clean_installer = false;
                                    }
                                    ui.add_space(6.0);
                                    if fluent_glass_button(ui, tr(lang, "Cancelar", "Cancel"), false).clicked() {
                                        self.show_clean_installer = false;
                                    }
                                });
                            });
                        });
                });
        }
    }
    fn render_settings(&mut self, ui: &mut egui::Ui, now: f64) {
        let lang = self.lang;
        egui::Frame::none()
            .stroke(egui::Stroke::new(1.0_f32, OUTLINE_SUBTLE))
            .inner_margin(egui::Margin::symmetric(28.0, 16.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.set_min_height(36.0);
                    ui.label(egui::RichText::new(tr(lang, "Ajustes", "Settings")).size(22.0).strong().color(TEXT_PRIMARY));
                });
            });

        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Frame::none()
                .inner_margin(egui::Margin::symmetric(28.0, 20.0))
                .show(ui, |ui| {
                    // 0. Language
                    show_gradient_card(ui, false, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(tr(lang, "IDIOMA", "LANGUAGE")).size(10.0).strong().color(NV_GREEN));
                                ui.add_space(3.0);
                                ui.label(
                                    egui::RichText::new(tr(lang, "Cambia el idioma de la interfaz al instante.", "Switch interface language instantly."))
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                            });
                            with_right_align(ui, |ui| {
                                let mut lang_val: u32 = if self.lang == Lang::Es { 0 } else { 1 };
                                let lang_opts = [
                                    catalog::SettingOption { label: "Español", label_en: "Español", value: 0 },
                                    catalog::SettingOption { label: "English", label_en: "English", value: 1 },
                                ];
                                if fluent_segmented(ui, &mut lang_val, &lang_opts, lang) {
                                    self.lang = if lang_val == 0 { Lang::Es } else { Lang::En };
                                    save_lang(self.lang);
                                }
                            });
                        });
                    });

                    ui.add_space(10.0);

                    // 1. Custom Game Folders
                    show_gradient_card(ui, false, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(tr(lang, "CARPETAS DE JUEGOS", "GAME FOLDERS")).size(10.0).strong().color(NV_GREEN));
                                ui.add_space(3.0);
                                ui.label(
                                    egui::RichText::new(tr(
                                        lang,
                                        "Rutas extra donde detectar programas instalados (además de Steam, Epic y Games).",
                                        "Extra paths to detect installed programs (in addition to Steam, Epic, and Games).",
                                    ))
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                            });
                            with_right_align(ui, |ui| {
                                if fluent_primary_button(ui, tr(lang, "Agregar carpeta...", "Add folder...")).clicked() {
                                    if let Some(dir) = pick_custom_game_folder() {
                                        if !self.custom_game_dirs.contains(&dir) {
                                            self.custom_game_dirs.push(dir);
                                            save_custom_game_dirs(&self.custom_game_dirs);
                                            self.rescan_installed_programs();
                                            self.status_toast = Some((
                                                tr(lang, "Carpeta agregada y programas actualizados.", "Folder added and programs refreshed.").into(),
                                                false,
                                                now,
                                            ));
                                        }
                                    }
                                }
                                ui.add_space(6.0);
                                if fluent_glass_button(ui, tr(lang, "Re-escanear", "Rescan"), false).clicked() {
                                    self.rescan_installed_programs();
                                    let msg = match lang {
                                        Lang::Es => format!("{} programas detectados.", self.installed_profiles.len()),
                                        Lang::En => format!("{} programs detected.", self.installed_profiles.len()),
                                    };
                                    self.status_toast = Some((msg, false, now));
                                }
                            });
                        });

                        if !self.custom_game_dirs.is_empty() {
                            ui.add_space(10.0);
                            let mut remove_idx: Option<usize> = None;
                            for (idx, dir) in self.custom_game_dirs.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(dir.display().to_string()).size(12.0).color(TEXT_PRIMARY));
                                    with_right_align(ui, |ui| {
                                        if fluent_glass_button(ui, tr(lang, "Quitar", "Remove"), false).clicked() {
                                            remove_idx = Some(idx);
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                            }
                            if let Some(i) = remove_idx {
                                self.custom_game_dirs.remove(i);
                                save_custom_game_dirs(&self.custom_game_dirs);
                                self.rescan_installed_programs();
                            }
                        }
                    });

                    ui.add_space(10.0);

                    // 2. Backup / Restore Config
                    show_gradient_card(ui, false, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(tr(lang, "COPIA DE SEGURIDAD", "BACKUP & RESTORE")).size(10.0).strong().color(NV_GREEN));
                                ui.add_space(3.0);
                                ui.label(
                                    egui::RichText::new(tr(
                                        lang,
                                        "Exporta o importa tus ajustes esenciales del perfil actual (.nvlite).",
                                        "Export or import essential settings for the current profile (.nvlite).",
                                    ))
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                            });
                            with_right_align(ui, |ui| {
                                if fluent_glass_button(ui, tr(lang, "Importar...", "Import..."), false).clicked() {
                                    match import_settings_file() {
                                        Ok(pairs) => {
                                            for (id, val) in &pairs {
                                                if let Some(st) = self.states.get_mut(id) {
                                                    st.current = *val;
                                                }
                                            }
                                            let msg = match lang {
                                                Lang::Es => format!("{} ajustes cargados. Pulsa Aplicar en Gráficos.", pairs.len()),
                                                Lang::En => format!("{} settings loaded. Click Apply in Graphics.", pairs.len()),
                                            };
                                            self.status_toast = Some((msg, false, now));
                                        }
                                        Err(e) => self.status_toast = Some((e, true, now)),
                                    }
                                }
                                ui.add_space(6.0);
                                if fluent_primary_button(ui, tr(lang, "Exportar...", "Export...")).clicked() {
                                    let entries: Vec<(u32, u32)> = self.states.iter().map(|(&id, s)| (id, s.current)).collect();
                                    let msg = export_settings_file(&entries);
                                    self.status_toast = Some((msg, false, now));
                                }
                            });
                        });
                    });

                    ui.add_space(10.0);

                    // 3. DLSS DLL Cache
                    show_gradient_card(ui, false, |ui| {
                        let mb = dlss_cache_size_mb();
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(tr(lang, "CACHÉ DE DLLs DLSS", "DLSS DLL CACHE")).size(10.0).strong().color(NV_GREEN));
                                ui.add_space(3.0);
                                let size_txt = match lang {
                                    Lang::Es => format!("Espacio ocupado en local: {mb:.1} MB"),
                                    Lang::En => format!("Local disk space used: {mb:.1} MB"),
                                };
                                ui.label(
                                    egui::RichText::new(size_txt)
                                        .size(12.0)
                                        .color(TEXT_MUTED),
                                );
                            });
                            with_right_align(ui, |ui| {
                                if fluent_glass_button(ui, tr(lang, "Limpiar caché", "Clear cache"), false).clicked() {
                                    let msg = clear_dlss_cache();
                                    for item in &mut self.dlss_catalog {
                                        item.is_downloaded = false;
                                    }
                                    self.status_toast = Some((msg, false, now));
                                }
                                ui.add_space(6.0);
                                if fluent_glass_button(ui, tr(lang, "Abrir carpeta", "Open folder"), false).clicked() {
                                    open_dlss_cache_folder();
                                }
                            });
                        });
                    });

                    ui.add_space(10.0);

                    // 4. System Tweaks (MPO + Telemetry Tasks)
                    show_gradient_card(ui, false, |ui| {
                        ui.label(egui::RichText::new(tr(lang, "TWEAKS DEL SISTEMA", "SYSTEM TWEAKS")).size(10.0).strong().color(NV_GREEN));
                        ui.add_space(8.0);

                        // MPO (Multiplane Overlay): OFF = disabled (OverlayTestMode=5), ON = default enabled
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new("MPO (Multiplane Overlay)").size(12.5).strong().color(TEXT_PRIMARY));
                                ui.label(
                                    egui::RichText::new(tr(
                                        lang,
                                        "Desactivarlo (OFF) evita parpadeos, pantallas negras y stuttering en navegadores y juegos (requiere reinicio).",
                                        "Turning it OFF prevents flickering, black screens, and stuttering in browsers and games (reboot required).",
                                    ))
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                            });
                            with_right_align(ui, |ui| {
                                let mut mpo_on = !self.mpo_disabled;
                                if fluent_toggle(ui, &mut mpo_on).changed() {
                                    let disable = !mpo_on;
                                    match set_mpo_disabled(disable) {
                                        Ok(()) => {
                                            self.mpo_disabled = disable;
                                            let msg = if disable {
                                                tr(lang, "MPO desactivado. Reinicia el PC para aplicar.", "MPO disabled. Reboot PC to apply.")
                                            } else {
                                                tr(lang, "MPO activado (predeterminado). Reinicia el PC.", "MPO enabled (default). Reboot PC.")
                                            };
                                            self.status_toast = Some((msg.into(), false, now));
                                        }
                                        Err(e) => self.status_toast = Some((e, true, now)),
                                    }
                                }
                            });
                        });

                        ui.add_space(10.0);

                        // Disable NVIDIA Telemetry Scheduled Tasks
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(tr(lang, "Tareas de telemetría NVIDIA", "NVIDIA telemetry tasks")).size(12.5).strong().color(TEXT_PRIMARY));
                                ui.label(
                                    egui::RichText::new(tr(
                                        lang,
                                        "Deshabilita tareas programadas NvTmRep / NvTmMon en el Programador de tareas de Windows.",
                                        "Disables NvTmRep / NvTmMon scheduled tasks in Windows Task Scheduler.",
                                    ))
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                            });
                            with_right_align(ui, |ui| {
                                if fluent_glass_button(ui, tr(lang, "Desactivar tareas", "Disable tasks"), false).clicked() {
                                    let n = disable_nvidia_telemetry_tasks();
                                    let msg = match lang {
                                        Lang::Es => if n > 0 {
                                            format!("{n} tarea(s) de telemetría desactivadas.")
                                        } else {
                                            "No se encontraron tareas de telemetría activas.".into()
                                        },
                                        Lang::En => if n > 0 {
                                            format!("{n} telemetry task(s) disabled.")
                                        } else {
                                            "No active telemetry tasks found.".into()
                                        },
                                    };
                                    self.status_toast = Some((msg, false, now));
                                }
                            });
                        });
                    });

                    ui.add_space(10.0);

                    // 5. Deep Clean (DDU)
                    show_gradient_card(ui, false, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(tr(lang, "LIMPIEZA PROFUNDA (DDU)", "DEEP CLEAN (DDU)")).size(10.0).strong().color(NV_GREEN));
                                ui.add_space(3.0);
                                ui.label(
                                    egui::RichText::new(tr(
                                        lang,
                                        "Usa DDU oficial en Modo Seguro para desinstalar drivers por completo antes de instalar Solo driver.",
                                        "Use official DDU in Safe Mode to fully uninstall drivers before a Driver-only install.",
                                    ))
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                            });
                            with_right_align(ui, |ui| {
                                if fluent_glass_button(ui, tr(lang, "Modo Seguro (msconfig)", "Safe Mode (msconfig)"), false).clicked() {
                                    let _ = std::process::Command::new("msconfig").spawn();
                                }
                                ui.add_space(6.0);
                                if fluent_primary_button(ui, tr(lang, "Descargar DDU oficial", "Download official DDU")).clicked() {
                                    let _ = std::process::Command::new("cmd")
                                        .args(["/C", "start", "", "https://www.wagnardsoft.com/display-driver-uninstaller-ddu"])
                                        .spawn();
                                }
                            });
                        });
                    });
                });
        });
    }
}

impl eframe::App for NvidiaAppLite {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.04, 0.05, 0.07, 0.94]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.dwm_applied {
            apply_win11_dwm_dark_and_mica();
            self.dwm_applied = true;
        }

        let now = ctx.input(|i| i.time);
        self.poll_dlss_background_tasks(now);
        let mut drv_events = Vec::new();
        if let Some(ref rx) = self.driver_install_rx {
            while let Ok(ev) = rx.try_recv() {
                drv_events.push(ev);
            }
        }
        for ev in drv_events {
            match ev {
                DriverInstallProgress::Stage { label_es, label_en, pct } => {
                    let lbl = match self.lang {
                        Lang::Es => label_es,
                        Lang::En => label_en,
                    };
                    self.driver_install_status = Some((lbl, pct));
                }
                DriverInstallProgress::Done { ok, msg_es, msg_en } => {
                    let msg = match self.lang {
                        Lang::Es => msg_es,
                        Lang::En => msg_en,
                    };
                    self.status_toast = Some((msg, !ok, now));
                    self.driver_install_status = None;
                    self.driver_install_rx = None;
                    if ok {
                        if let Some(ref client) = self.nvapi {
                            let _ = client.reload();
                        }
                        self.load_current_profile();
                        self.driver_info = Some(DriverSystemInfo::fetch());
                        self.update_result = None;
                        self.show_reboot_modal = true;
                    }
                }
            }
        }
        if let Some(ref rx) = self.scan_rx {
            if let Ok(scanned) = rx.try_recv() {
                self.scan_rx = None;
                self.finish_program_scan(scanned);
            }
        }
        if let Some(ref rx) = self.icon_rx {
            if let Ok(icons) = rx.try_recv() {
                for (prof, rgba) in icons {
                    let img = egui::ColorImage::from_rgba_unmultiplied([24, 24], &rgba);
                    let tex = ctx.load_texture(format!("ico_{prof}"), img, egui::TextureOptions::LINEAR);
                    self.program_icons.insert(prof, tex);
                }
                self.icon_rx = None;
            }
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) {
            self.apply_changes(now);
        }

        self.render_sidebar(ctx, now);

        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                // Full-panel diagonal ambient gradient (subtle emerald glow bottom-right)
                let rect = ui.max_rect();
                paint_gradient_rect(ui.painter(), rect, BG_TOP, BG_TOP, BG_BOT, BG_ACCENT_BOT);

                match self.section {
                    Section::Graphics => self.render_graphics(ui, now),
                    Section::Driver => self.render_driver(ui, now),
                    Section::Settings => self.render_settings(ui, now),
                }
            });

        // Post-install Reboot Modal
        if self.show_reboot_modal {
            let lang = self.lang;
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.show_reboot_modal = false;
            }
            let screen = ctx.screen_rect();
            egui::Area::new(egui::Id::new("reboot_modal_scrim"))
                .fixed_pos(screen.min)
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    let (_, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                    ui.painter().rect_filled(screen, egui::Rounding::ZERO, Color32::from_black_alpha(150));
                    if resp.clicked() {
                        self.show_reboot_modal = false;
                    }
                });

            egui::Area::new(egui::Id::new("reboot_modal"))
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(0x16, 0x1A, 0x23))
                        .stroke(egui::Stroke::new(1.0_f32, OUTLINE_DARK_HOVER))
                        .rounding(egui::Rounding::same(12.0))
                        .shadow(egui::epaint::Shadow {
                            offset: egui::vec2(0.0, 12.0),
                            blur: 32.0,
                            spread: 0.0,
                            color: Color32::from_black_alpha(190),
                        })
                        .inner_margin(egui::Margin::symmetric(24.0, 20.0))
                        .show(ui, |ui| {
                            ui.set_min_size(egui::vec2(400.0, 155.0));
                            ui.set_max_size(egui::vec2(400.0, 155.0));
                            ui.label(
                                egui::RichText::new(tr(lang, "Controlador instalado", "Driver installed"))
                                    .size(17.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.add_space(10.0);
                            ui.label(
                                egui::RichText::new(tr(
                                    lang,
                                    "Es recomendable reiniciar el PC para completar la instalación del controlador.",
                                    "A PC restart is recommended to finish applying the driver installation.",
                                ))
                                    .size(12.5)
                                    .color(TEXT_MUTED),
                            );
                            ui.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), |ui| {
                                ui.horizontal(|ui| {
                                    if fluent_primary_button(ui, tr(lang, "Reiniciar ahora", "Restart now")).clicked() {
                                        let _ = std::process::Command::new("shutdown")
                                            .args(["/r", "/t", "0"])
                                            .spawn();
                                        self.show_reboot_modal = false;
                                    }
                                    ui.add_space(6.0);
                                    if fluent_glass_button(ui, tr(lang, "Más tarde", "Later"), false).clicked() {
                                        self.show_reboot_modal = false;
                                    }
                                });
                            });
                        });
                });
        }

        // Download / Driver install progress bar overlay
        if let Some((ref drv_label, pct)) = self.driver_install_status.clone() {
            ctx.request_repaint();
            egui::Area::new(egui::Id::new("driver_progress_overlay"))
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-24.0, -24.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(0x14, 0x18, 0x20))
                        .stroke(egui::Stroke::new(1.2_f32, NV_GREEN))
                        .rounding(egui::Rounding::same(10.0))
                        .inner_margin(egui::Margin::symmetric(18.0, 12.0))
                        .show(ui, |ui| {
                            ui.set_width(290.0);
                            ui.label(egui::RichText::new(drv_label).size(12.5).strong().color(TEXT_PRIMARY));
                            ui.add_space(6.0);
                            let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(290.0, 6.0), egui::Sense::hover());
                            ui.painter().rect_filled(bar_rect, egui::Rounding::same(3.0), WELL_BG);
                            if let Some(p) = pct {
                                let seg = egui::Rect::from_min_size(
                                    bar_rect.min,
                                    egui::vec2((bar_rect.width() * p).max(4.0), 6.0),
                                );
                                ui.painter().rect_filled(seg, egui::Rounding::same(3.0), NV_GREEN);
                            } else {
                                let phase = ((now * 0.9) % 1.0) as f32;
                                let seg_w = 84.0_f32;
                                let x = bar_rect.left() + phase * (bar_rect.width() - seg_w);
                                let seg = egui::Rect::from_min_size(egui::pos2(x, bar_rect.top()), egui::vec2(seg_w, 6.0));
                                ui.painter().rect_filled(seg, egui::Rounding::same(3.0), NV_GREEN);
                            }
                        });
                });
        } else if let Some(ref dl_label) = self.dlss_downloading_label.clone() {
            ctx.request_repaint();
            egui::Area::new(egui::Id::new("dlss_progress_overlay"))
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-24.0, -24.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(0x14, 0x18, 0x20))
                        .stroke(egui::Stroke::new(1.2_f32, NV_GREEN))
                        .rounding(egui::Rounding::same(10.0))
                        .inner_margin(egui::Margin::symmetric(18.0, 12.0))
                        .show(ui, |ui| {
                            ui.set_width(240.0);
                            ui.label(egui::RichText::new(dl_label).size(12.5).strong().color(TEXT_PRIMARY));
                            ui.add_space(6.0);
                            let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(240.0, 6.0), egui::Sense::hover());
                            ui.painter().rect_filled(bar_rect, egui::Rounding::same(3.0), WELL_BG);
                            let phase = ((now * 0.9) % 1.0) as f32;
                            let seg_w = 72.0_f32;
                            let x = bar_rect.left() + phase * (bar_rect.width() - seg_w);
                            let seg = egui::Rect::from_min_size(egui::pos2(x, bar_rect.top()), egui::vec2(seg_w, 6.0));
                            ui.painter().rect_filled(seg, egui::Rounding::same(3.0), NV_GREEN);
                        });
                });
        } else if let Some((ref msg, is_err, started)) = self.status_toast.clone() {
            if now - started < 3.5 {
                egui::Area::new(egui::Id::new("toast_overlay"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-24.0, -24.0))
                    .show(ctx, |ui| {
                        let stroke = if is_err {
                            Color32::from_rgb(0xC8, 0x3C, 0x3C)
                        } else {
                            NV_GREEN
                        };
                        egui::Frame::none()
                            .fill(Color32::from_rgb(0x14, 0x18, 0x20))
                            .stroke(egui::Stroke::new(1.2_f32, stroke))
                            .rounding(egui::Rounding::same(10.0))
                            .inner_margin(egui::Margin::symmetric(18.0, 11.0))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(msg).size(12.5).strong().color(TEXT_PRIMARY));
                            });
                    });
            } else {
                self.status_toast = None;
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let icon = egui::IconData {
        rgba: include_bytes!("../app_icon_64.rgba").to_vec(),
        width: 64,
        height: 64,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("NVIDIA App Lite")
            .with_icon(std::sync::Arc::new(icon))
            .with_inner_size([1180.0, 740.0])
            .with_min_inner_size([920.0, 560.0])
            .with_transparent(true),
        ..Default::default()
    };

    eframe::run_native(
        "NVIDIA App Lite",
        options,
        Box::new(|cc| Ok(Box::new(NvidiaAppLite::new(cc)))),
    )
}
