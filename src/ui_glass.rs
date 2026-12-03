use egui::{
    epaint::{Mesh, Vertex},
    Align, Color32, FontData, FontDefinitions, FontFamily, FontId, Id, Layout, Pos2, Rect,
    Response, Rounding, Sense, Shape, Stroke, Ui, Vec2,
};

pub const NV_GREEN: Color32 = Color32::from_rgb(0x76, 0xB9, 0x00);
pub const NV_GREEN_TOP: Color32 = Color32::from_rgb(0x8C, 0xDC, 0x06);
pub const NV_GREEN_BOT: Color32 = Color32::from_rgb(0x5E, 0x9B, 0x00);
pub const NV_GREEN_HOVER_TOP: Color32 = Color32::from_rgb(0x9D, 0xEE, 0x14);
pub const NV_GREEN_HOVER_BOT: Color32 = Color32::from_rgb(0x6E, 0xB4, 0x00);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF2, 0xF4, 0xF8);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x98, 0xA1, 0xB0);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x6E, 0x77, 0x86);

// Darker, refined Fluent outlines & surfaces
pub const BG_TOP: Color32 = Color32::from_rgb(0x10, 0x13, 0x19);
pub const BG_BOT: Color32 = Color32::from_rgb(0x09, 0x0B, 0x0F);
pub const BG_ACCENT_BOT: Color32 = Color32::from_rgb(0x0D, 0x14, 0x0F);

pub const SIDEBAR_TOP: Color32 = Color32::from_rgb(0x16, 0x19, 0x20);
pub const SIDEBAR_BOT: Color32 = Color32::from_rgb(0x0F, 0x11, 0x17);

pub const CARD_TOP: Color32 = Color32::from_rgb(0x1D, 0x21, 0x2A);
pub const CARD_BOT: Color32 = Color32::from_rgb(0x15, 0x18, 0x1F);
pub const CARD_HOVER_TOP: Color32 = Color32::from_rgb(0x23, 0x28, 0x33);
pub const CARD_HOVER_BOT: Color32 = Color32::from_rgb(0x19, 0x1D, 0x26);
pub const CARD_MOD_TOP: Color32 = Color32::from_rgb(0x1E, 0x2B, 0x1B);
pub const CARD_MOD_BOT: Color32 = Color32::from_rgb(0x15, 0x1B, 0x16);

pub const WELL_BG: Color32 = Color32::from_rgb(0x0C, 0x0E, 0x13);
pub const OUTLINE_DARK: Color32 = Color32::from_rgb(0x28, 0x2F, 0x3D);
pub const OUTLINE_DARK_HOVER: Color32 = Color32::from_rgb(0x3E, 0x48, 0x5C);
pub const OUTLINE_SUBTLE: Color32 = Color32::from_rgb(0x1C, 0x20, 0x29);
pub const CONTROL_BG: Color32 = Color32::from_rgb(0x11, 0x14, 0x1B);
pub const CONTROL_BG_HOVER: Color32 = Color32::from_rgb(0x18, 0x1D, 0x27);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NavIcon {
    Graphics,
    Driver,
    Settings,
}

pub fn configure_fluent_style(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts.font_data.insert("segoe_ui".into(), FontData::from_owned(bytes));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui".into());
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = BG_BOT;
    style.visuals.window_fill = Color32::from_rgb(0x1B, 0x20, 0x2B);
    style.visuals.extreme_bg_color = WELL_BG;
    style.visuals.window_rounding = Rounding::same(10.0);
    style.visuals.menu_rounding = Rounding::same(10.0);
    style.visuals.window_stroke = Stroke::new(1.0_f32, OUTLINE_DARK_HOVER);
    style.visuals.popup_shadow = egui::epaint::Shadow {
        offset: Vec2::new(0.0, 8.0),
        blur: 24.0,
        spread: 0.0,
        color: Color32::from_black_alpha(170),
    };

    style.visuals.widgets.noninteractive.bg_fill = CARD_BOT;
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.noninteractive.rounding = Rounding::same(8.0);

    style.visuals.widgets.inactive.bg_fill = CONTROL_BG;
    style.visuals.widgets.inactive.weak_bg_fill = CONTROL_BG;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, OUTLINE_DARK);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.inactive.rounding = Rounding::same(8.0);

    style.visuals.widgets.hovered.bg_fill = CONTROL_BG_HOVER;
    style.visuals.widgets.hovered.weak_bg_fill = CONTROL_BG_HOVER;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, OUTLINE_DARK_HOVER);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    style.visuals.widgets.hovered.rounding = Rounding::same(8.0);

    style.visuals.widgets.active.bg_fill = NV_GREEN;
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::BLACK);
    style.visuals.widgets.active.rounding = Rounding::same(8.0);

    style.visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x76, 0xB9, 0x00, 48);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, NV_GREEN);

    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    ctx.set_style(style);
}

pub fn apply_win11_dwm_dark_and_mica() {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return;
        }
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        let backdrop: i32 = 3; // Acrylic
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE as u32,
            &backdrop as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// Paints a smooth 4-corner GPU mesh gradient rectangle.
pub fn paint_gradient_rect(
    painter: &egui::Painter,
    rect: Rect,
    tl: Color32,
    tr: Color32,
    bl: Color32,
    br: Color32,
) {
    let mut mesh = Mesh::default();
    let white_uv = Pos2::ZERO;
    mesh.vertices.push(Vertex { pos: rect.left_top(), uv: white_uv, color: tl });
    mesh.vertices.push(Vertex { pos: rect.right_top(), uv: white_uv, color: tr });
    mesh.vertices.push(Vertex { pos: rect.right_bottom(), uv: white_uv, color: br });
    mesh.vertices.push(Vertex { pos: rect.left_bottom(), uv: white_uv, color: bl });
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
}

/// Paints a crisp rounded surface (zero corner or top-line artifacts).
pub fn paint_rounded_vgrad(
    painter: &egui::Painter,
    rect: Rect,
    rounding: f32,
    top: Color32,
    _bot: Color32,
    stroke: Stroke,
) {
    painter.rect(rect, Rounding::same(rounding), top, stroke);
}

/// Draws the exact NVIDIA App vector icons (Driver download box & Graphics sliders).
pub fn paint_nav_icon(painter: &egui::Painter, center: Pos2, icon: NavIcon, color: Color32) {
    match icon {
        NavIcon::Driver => {
            // Rounded square box with top slot line + downward arrow inside
            let box_rect = Rect::from_center_size(center, Vec2::new(22.0, 20.0));
            painter.rect_filled(box_rect, Rounding::same(4.5), color);

            // Top slot cutout
            let cutout_color = Color32::from_rgb(0x16, 0x19, 0x20);
            let slot = Rect::from_min_max(
                Pos2::new(box_rect.left() + 4.0, box_rect.top() + 2.5),
                Pos2::new(box_rect.right() - 4.0, box_rect.top() + 4.3),
            );
            painter.rect_filled(slot, Rounding::same(1.0), cutout_color);

            // Downward arrow stem
            let stem = Rect::from_center_size(
                Pos2::new(center.x, center.y + 0.5),
                Vec2::new(3.2, 6.5),
            );
            painter.rect_filled(stem, Rounding::same(0.8), cutout_color);

            // Downward arrow head triangle
            let tip_y = center.y + 7.2;
            let base_y = center.y + 2.6;
            let pts = vec![
                Pos2::new(center.x - 5.2, base_y),
                Pos2::new(center.x + 5.2, base_y),
                Pos2::new(center.x, tip_y),
            ];
            painter.add(Shape::convex_polygon(pts, cutout_color, Stroke::NONE));
        }
        NavIcon::Graphics => {
            // 3 horizontal slider tracks with perpendicular knobs (NVIDIA App style)
            let w = 22.0;
            let left = center.x - w / 2.0;
            let right = center.x + w / 2.0;
            let rows = [
                (center.y - 6.5, left + w * 0.72), // top knob right
                (center.y,       left + w * 0.28), // middle knob left
                (center.y + 6.5, left + w * 0.52), // bottom knob center
            ];
            let track_stroke = Stroke::new(2.2_f32, color);
            for (y, knob_x) in rows {
                // Left segment
                if knob_x - 3.0 > left {
                    painter.line_segment(
                        [Pos2::new(left, y), Pos2::new(knob_x - 3.0, y)],
                        track_stroke,
                    );
                }
                // Right segment
                if knob_x + 3.0 < right {
                    painter.line_segment(
                        [Pos2::new(knob_x + 3.0, y), Pos2::new(right, y)],
                        track_stroke,
                    );
                }
                // Vertical slider thumb
                let knob = Rect::from_center_size(Pos2::new(knob_x, y), Vec2::new(2.6, 6.4));
                painter.rect_filled(knob, Rounding::same(1.2), color);
            }
        }
        NavIcon::Settings => {
            // Crisp vector gear icon (8 teeth + outer ring + center hole)
            let r_outer = 7.5_f32;
            let r_tooth = 10.2_f32;
            for i in 0..8 {
                let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
                let p1 = Pos2::new(center.x + angle.cos() * (r_outer - 1.0), center.y + angle.sin() * (r_outer - 1.0));
                let p2 = Pos2::new(center.x + angle.cos() * r_tooth, center.y + angle.sin() * r_tooth);
                painter.line_segment([p1, p2], Stroke::new(3.0_f32, color));
            }
            painter.circle_filled(center, r_outer, color);
            painter.circle_filled(center, 3.6, Color32::from_rgb(0x16, 0x19, 0x20));
        }
    }
}

/// Vertical icon + label NVIDIA App-style sidebar button with glowing left green indicator.
pub fn fluent_sidebar_nav(ui: &mut Ui, label: &str, icon: NavIcon, active: bool) -> Response {
    let desired = Vec2::new(ui.available_width(), 68.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        if active {
            paint_rounded_vgrad(
                ui.painter(),
                rect,
                10.0,
                Color32::from_rgb(0x22, 0x27, 0x33),
                Color32::from_rgb(0x18, 0x1C, 0x24),
                Stroke::new(1.0_f32, OUTLINE_DARK_HOVER),
            );
            // Green vertical bar on the left (matching screenshot)
            let pill = Rect::from_min_size(
                Pos2::new(rect.left() + 3.0, rect.top() + 10.0),
                Vec2::new(4.0, rect.height() - 20.0),
            );
            ui.painter().rect_filled(pill, Rounding::same(2.0), NV_GREEN);
        } else if hovered {
            ui.painter().rect(
                rect,
                Rounding::same(10.0),
                Color32::from_rgb(0x1B, 0x1F, 0x29),
                Stroke::new(1.0_f32, OUTLINE_DARK),
            );
        }

        let icon_color = if active {
            Color32::WHITE
        } else if hovered {
            TEXT_PRIMARY
        } else {
            Color32::from_rgb(0xB8, 0xBE, 0xC8)
        };
        let text_color = if active || hovered { TEXT_PRIMARY } else { TEXT_SECONDARY };

        paint_nav_icon(ui.painter(), Pos2::new(rect.center().x, rect.top() + 23.0), icon, icon_color);
        ui.painter().text(
            Pos2::new(rect.center().x, rect.bottom() - 14.0),
            egui::Align2::CENTER_CENTER,
            label,
            FontId::proportional(10.5),
            text_color,
        );
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// NVIDIA App-style underline tab (e.g. "Configuración de programa" | "Configuración global").
pub fn fluent_underline_tab(ui: &mut Ui, label: &str, active: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::proportional(13.5),
        if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
    );
    let desired = Vec2::new(galley.size().x + 28.0, 36.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let fg = if active || response.hovered() {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        };
        ui.painter().text(
            Pos2::new(rect.center().x, rect.center().y - 2.0),
            egui::Align2::CENTER_CENTER,
            label,
            FontId::proportional(13.5),
            fg,
        );
        if active {
            let bar = Rect::from_min_max(
                Pos2::new(rect.left() + 4.0, rect.bottom() - 2.8),
                Pos2::new(rect.right() - 4.0, rect.bottom()),
            );
            ui.painter().rect_filled(bar, Rounding::same(1.5), NV_GREEN);
        }
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn fluent_horizontal_tab(ui: &mut Ui, label: &str, count: usize, active: bool) -> Response {
    let text = format!("{label}  {count}");
    let galley = ui.painter().layout_no_wrap(
        text.clone(),
        FontId::proportional(12.5),
        if active { Color32::from_rgb(9, 11, 8) } else { TEXT_SECONDARY },
    );
    let desired = Vec2::new(galley.size().x + 28.0, 34.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        if active {
            paint_rounded_vgrad(
                ui.painter(),
                rect,
                8.0,
                NV_GREEN_TOP,
                NV_GREEN_BOT,
                Stroke::new(1.0_f32, Color32::from_rgb(0x52, 0x86, 0x00)),
            );
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                FontId::proportional(12.5),
                Color32::from_rgb(9, 11, 8),
            );
        } else {
            let bg = if response.hovered() { CONTROL_BG } else { Color32::TRANSPARENT };
            let fg = if response.hovered() { TEXT_PRIMARY } else { TEXT_SECONDARY };
            ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                FontId::proportional(12.5),
                fg,
            );
        }
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn fluent_toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let desired = Vec2::new(82.0, 26.0);
    let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool(response.id, *on);
        let state_text = if *on { "ON" } else { "OFF" };
        let state_color = if *on { NV_GREEN } else { TEXT_SECONDARY };
        ui.painter().text(
            Pos2::new(rect.left() + 26.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            state_text,
            FontId::proportional(11.5),
            state_color,
        );

        let track = Rect::from_min_size(Pos2::new(rect.right() - 48.0, rect.top() + 1.0), Vec2::new(48.0, 24.0));
        if *on {
            ui.painter().rect(
                track,
                Rounding::same(12.0),
                NV_GREEN,
                Stroke::new(1.0_f32, Color32::from_rgb(0x4E, 0x80, 0x00)),
            );
        } else {
            let border = if response.hovered() { OUTLINE_DARK_HOVER } else { OUTLINE_DARK };
            ui.painter().rect(
                track,
                Rounding::same(12.0),
                Color32::from_rgb(0x16, 0x19, 0x22),
                Stroke::new(1.0_f32, border),
            );
        }

        let circle_x = egui::lerp((track.left() + 12.5)..=(track.right() - 12.5), how_on);
        ui.painter().circle_filled(Pos2::new(circle_x, track.center().y), 8.8, Color32::WHITE);
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn fluent_segmented(ui: &mut Ui, current: &mut u32, options: &[crate::catalog::SettingOption], lang: crate::i18n::Lang) -> bool {
    let mut changed = false;
    egui::Frame::none()
        .fill(WELL_BG)
        .stroke(Stroke::new(1.0_f32, OUTLINE_DARK))
        .rounding(Rounding::same(9.0))
        .inner_margin(egui::Margin::same(3.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for opt in options {
                    let selected = *current == opt.value;
                    let text = opt.text(lang);
                    let galley = ui.painter().layout_no_wrap(
                        text.to_string(),
                        FontId::proportional(12.0),
                        TEXT_PRIMARY,
                    );
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + 22.0, 28.0), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.clicked() && !selected {
                        *current = opt.value;
                        changed = true;
                    }
                    if selected {
                        paint_rounded_vgrad(
                            ui.painter(),
                            rect,
                            7.0,
                            NV_GREEN_TOP,
                            NV_GREEN_BOT,
                            Stroke::new(1.0_f32, Color32::from_rgb(0x4F, 0x82, 0x00)),
                        );
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            text,
                            FontId::proportional(12.0),
                            Color32::from_rgb(9, 11, 8),
                        );
                    } else {
                        let bg = if resp.hovered() { CONTROL_BG } else { Color32::TRANSPARENT };
                        let fg = if resp.hovered() { TEXT_PRIMARY } else { TEXT_SECONDARY };
                        ui.painter().rect_filled(rect, Rounding::same(7.0), bg);
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            text,
                            FontId::proportional(12.0),
                            fg,
                        );
                    }
                }
            });
        });
    changed
}

pub fn fluent_dropdown(
    ui: &mut Ui,
    id: Id,
    current: &mut u32,
    current_label: &str,
    options: &[crate::catalog::SettingOption],
    lang: crate::i18n::Lang,
) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .width(236.0)
        .selected_text(egui::RichText::new(current_label).size(12.5).color(TEXT_PRIMARY))
        .show_ui(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for opt in options {
                let is_sel = *current == opt.value;
                if ui
                    .selectable_label(
                        is_sel,
                        egui::RichText::new(opt.text(lang))
                            .size(12.5)
                            .color(if is_sel { NV_GREEN } else { TEXT_PRIMARY }),
                    )
                    .clicked()
                {
                    if *current != opt.value {
                        *current = opt.value;
                        changed = true;
                    }
                }
            }
        });
    changed
}

pub fn fluent_primary_button(ui: &mut Ui, label: &str) -> Response {
    fluent_primary_button_enabled(ui, label, true)
}

pub fn fluent_primary_button_enabled(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(13.0), Color32::BLACK);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + 32.0, 36.0), sense);
    if ui.is_rect_visible(rect) {
        if enabled {
            let (top, bot) = if resp.hovered() {
                (NV_GREEN_HOVER_TOP, NV_GREEN_HOVER_BOT)
            } else {
                (NV_GREEN_TOP, NV_GREEN_BOT)
            };
            paint_rounded_vgrad(
                ui.painter(),
                rect,
                8.0,
                top,
                bot,
                Stroke::new(1.0_f32, Color32::from_rgb(0x4E, 0x80, 0x00)),
            );
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                FontId::proportional(13.0),
                Color32::from_rgb(9, 11, 8),
            );
        } else {
            ui.painter().rect(
                rect,
                Rounding::same(8.0),
                Color32::from_rgb(0x18, 0x1B, 0x22),
                Stroke::new(1.0_f32, OUTLINE_DARK),
            );
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                FontId::proportional(13.0),
                Color32::from_rgb(0x5A, 0x62, 0x70),
            );
        }
    }
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

pub fn fluent_glass_button(ui: &mut Ui, label: &str, full_width: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(12.5), TEXT_PRIMARY);
    let w = if full_width { ui.available_width() } else { galley.size().x + 24.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 36.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let (top, bot) = if resp.hovered() {
            (CARD_HOVER_TOP, CARD_HOVER_BOT)
        } else {
            (CARD_TOP, CARD_BOT)
        };
        let border = if resp.hovered() { OUTLINE_DARK_HOVER } else { OUTLINE_DARK };
        paint_rounded_vgrad(ui.painter(), rect, 8.0, top, bot, Stroke::new(1.0_f32, border));
        let align = if full_width { egui::Align2::LEFT_CENTER } else { egui::Align2::CENTER_CENTER };
        let pos = if full_width { Pos2::new(rect.left() + 14.0, rect.center().y) } else { rect.center() };
        ui.painter().text(pos, align, label, FontId::proportional(12.5), TEXT_PRIMARY);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn build_rounded_vgrad_shapes(rect: Rect, rounding: f32, top: Color32, _bot: Color32, stroke: Stroke) -> Vec<Shape> {
    let mut shapes = Vec::with_capacity(2);
    shapes.push(Shape::rect_filled(rect, Rounding::same(rounding), top));
    shapes.push(Shape::rect_stroke(rect, Rounding::same(rounding), stroke));
    shapes
}

pub fn show_gradient_card<R>(ui: &mut Ui, modified: bool, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let bg_idx = ui.painter().add(Shape::Noop);
    let inner_resp = egui::Frame::none()
        .inner_margin(egui::Margin::symmetric(16.0, 11.0))
        .show(ui, add_contents);
    let rect = inner_resp.response.rect;
    let hovered = ui.rect_contains_pointer(rect);
    let (top, bot, border) = if modified {
        (CARD_MOD_TOP, CARD_MOD_BOT, Stroke::new(1.2_f32, NV_GREEN))
    } else if hovered {
        (CARD_HOVER_TOP, CARD_HOVER_BOT, Stroke::new(1.0_f32, OUTLINE_DARK_HOVER))
    } else {
        (CARD_TOP, CARD_BOT, Stroke::new(1.0_f32, OUTLINE_DARK))
    };
    let shapes = build_rounded_vgrad_shapes(rect, 10.0, top, bot, border);
    ui.painter().set(bg_idx, Shape::Vec(shapes));
    inner_resp.inner
}

pub fn with_right_align<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    ui.with_layout(Layout::right_to_left(Align::Center), add_contents).inner
}
