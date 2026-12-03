use crate::i18n::{tr, Lang};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    All,
    Performance,
    Dlss,
    Quality,
    System,
}

impl Category {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Category::All => tr(lang, "Todos", "All"),
            Category::Performance => tr(lang, "Rendimiento & Sync", "Performance & Sync"),
            Category::Dlss => tr(lang, "DLSS & Reescalado", "DLSS & Upscaling"),
            Category::Quality => tr(lang, "Calidad & Imagen", "Quality & Image"),
            Category::System => tr(lang, "RTX & Sistema", "RTX & System"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ControlKind {
    Toggle,
    Segmented,
    Dropdown,
}

#[derive(Clone, Copy, Debug)]
pub struct SettingOption {
    pub label: &'static str,
    pub label_en: &'static str,
    pub value: u32,
}

impl SettingOption {
    #[inline]
    pub fn text(self, lang: Lang) -> &'static str {
        tr(lang, self.label, self.label_en)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SettingDef {
    pub id: u32,
    pub category: Category,
    pub title: &'static str,
    pub title_en: &'static str,
    pub description: &'static str,
    pub description_en: &'static str,
    pub kind: ControlKind,
    pub default_value: u32,
    pub options: &'static [SettingOption],
}

impl SettingDef {
    #[inline]
    pub fn title_for(&self, lang: Lang) -> &'static str {
        tr(lang, self.title, self.title_en)
    }

    #[inline]
    pub fn desc_for(&self, lang: Lang) -> &'static str {
        tr(lang, self.description, self.description_en)
    }
}

const OPT_OFF_ON: &[SettingOption] = &[
    SettingOption { label: "Off", label_en: "Off", value: 0 },
    SettingOption { label: "On", label_en: "On", value: 1 },
];

const OPT_LOW_LATENCY: &[SettingOption] = &[
    SettingOption { label: "Off", label_en: "Off", value: 0x00000000 },
    SettingOption { label: "On", label_en: "On", value: 0x00000001 },
    SettingOption { label: "Ultra", label_en: "Ultra", value: 0x00000002 },
];

// Exact NVAPI DWORDs verified against CustomSettingNames.xml
const OPT_VSYNC_EXACT: &[SettingOption] = &[
    SettingOption { label: "Controlado por App 3D", label_en: "3D App Controlled", value: 0x60925292 },
    SettingOption { label: "Forzar Desactivado", label_en: "Force Off", value: 0x08416747 },
    SettingOption { label: "Forzar Activado", label_en: "Force On", value: 0x47814940 },
    SettingOption { label: "Fast Sync", label_en: "Fast Sync", value: 0x18888888 },
    SettingOption { label: "1/2 Refresh Rate", label_en: "1/2 Refresh Rate", value: 0x32610244 },
    SettingOption { label: "1/3 Refresh Rate", label_en: "1/3 Refresh Rate", value: 0x71271021 },
    SettingOption { label: "1/4 Refresh Rate", label_en: "1/4 Refresh Rate", value: 0x13245256 },
];

const OPT_FPS_CAP: &[SettingOption] = &[
    SettingOption { label: "Sin límite (Off)", label_en: "Unlimited (Off)", value: 0 },
    SettingOption { label: "30 FPS", label_en: "30 FPS", value: 30 },
    SettingOption { label: "40 FPS", label_en: "40 FPS", value: 40 },
    SettingOption { label: "60 FPS", label_en: "60 FPS", value: 60 },
    SettingOption { label: "72 FPS", label_en: "72 FPS", value: 72 },
    SettingOption { label: "90 FPS", label_en: "90 FPS", value: 90 },
    SettingOption { label: "120 FPS", label_en: "120 FPS", value: 120 },
    SettingOption { label: "141 FPS (144Hz G-Sync)", label_en: "141 FPS (144Hz G-Sync)", value: 141 },
    SettingOption { label: "144 FPS", label_en: "144 FPS", value: 144 },
    SettingOption { label: "162 FPS (165Hz G-Sync)", label_en: "162 FPS (165Hz G-Sync)", value: 162 },
    SettingOption { label: "165 FPS", label_en: "165 FPS", value: 165 },
    SettingOption { label: "180 FPS", label_en: "180 FPS", value: 180 },
    SettingOption { label: "237 FPS (240Hz G-Sync)", label_en: "237 FPS (240Hz G-Sync)", value: 237 },
    SettingOption { label: "240 FPS", label_en: "240 FPS", value: 240 },
    SettingOption { label: "300 FPS", label_en: "300 FPS", value: 300 },
];

const OPT_BG_FPS_CAP: &[SettingOption] = &[
    SettingOption { label: "Sin límite (Off)", label_en: "Unlimited (Off)", value: 0 },
    SettingOption { label: "20 FPS", label_en: "20 FPS", value: 20 },
    SettingOption { label: "30 FPS", label_en: "30 FPS", value: 30 },
    SettingOption { label: "45 FPS", label_en: "45 FPS", value: 45 },
    SettingOption { label: "60 FPS", label_en: "60 FPS", value: 60 },
];

const OPT_GSYNC_MODE: &[SettingOption] = &[
    SettingOption { label: "Off", label_en: "Off", value: 0 },
    SettingOption { label: "Pantalla completa", label_en: "Fullscreen", value: 1 },
    SettingOption { label: "Completa + Ventana", label_en: "Fullscreen + Windowed", value: 2 },
];

const OPT_REFRESH_RATE: &[SettingOption] = &[
    SettingOption { label: "App 3D", label_en: "3D App", value: 0 },
    SettingOption { label: "Máxima disponible", label_en: "Highest Available", value: 1 },
];

const OPT_POWER_MODE: &[SettingOption] = &[
    SettingOption { label: "Normal / Óptimo", label_en: "Normal / Optimal", value: 5 },
    SettingOption { label: "Adaptable", label_en: "Adaptive", value: 0 },
    SettingOption { label: "Máx. rendimiento", label_en: "Max Performance", value: 1 },
];

const OPT_DLSS_PRESET: &[SettingOption] = &[
    SettingOption { label: "Predeterminado (Juego decide)", label_en: "Default (Game decides)", value: 0x00000000 },
    SettingOption { label: "Más reciente — Recomendado", label_en: "Latest — Recommended", value: 0x00FFFFFF },
    SettingOption { label: "Preset M — Transformer Gen 2", label_en: "Preset M — Transformer Gen 2", value: 0x0000000D },
    SettingOption { label: "Preset L — Transformer Gen 2", label_en: "Preset L — Transformer Gen 2", value: 0x0000000C },
    SettingOption { label: "Preset K — Transformer Gen 1", label_en: "Preset K — Transformer Gen 1", value: 0x0000000B },
    SettingOption { label: "Preset J — Transformer Gen 1", label_en: "Preset J — Transformer Gen 1", value: 0x0000000A },
    SettingOption { label: "Preset F — CNN (DLAA / Ultra Perf)", label_en: "Preset F — CNN (DLAA / Ultra Perf)", value: 0x00000006 },
    SettingOption { label: "Preset E — CNN (Calidad)", label_en: "Preset E — CNN (Quality)", value: 0x00000005 },
    SettingOption { label: "Preset D — CNN", label_en: "Preset D — CNN", value: 0x00000004 },
    SettingOption { label: "Preset C — CNN", label_en: "Preset C — CNN", value: 0x00000003 },
    SettingOption { label: "Preset B — CNN", label_en: "Preset B — CNN", value: 0x00000002 },
    SettingOption { label: "Preset A — CNN", label_en: "Preset A — CNN", value: 0x00000001 },
];

const OPT_DLSS_MFG: &[SettingOption] = &[
    SettingOption { label: "N/A", label_en: "N/A", value: 0 },
    SettingOption { label: "2x", label_en: "2x", value: 1 },
    SettingOption { label: "3x", label_en: "3x", value: 2 },
    SettingOption { label: "4x", label_en: "4x", value: 3 },
];

const OPT_TEX_QUALITY: &[SettingOption] = &[
    SettingOption { label: "Alta calidad", label_en: "High Quality", value: 0xFFFFFFF6 },
    SettingOption { label: "Calidad", label_en: "Quality", value: 0x00000000 },
    SettingOption { label: "Rendimiento", label_en: "Performance", value: 0x0000000A },
    SettingOption { label: "Alto rend.", label_en: "High Perf.", value: 0x00000014 },
];

// Unified Anisotropic Filtering: 0xFFFFFFFF = App-controlled (Mode=0), 1..16 = User-defined (Mode=1)
pub const ANISO_MODE_ID: u32 = 0x10D2BB16;
pub const ANISO_SETTING_ID: u32 = 0x101E61A9;
pub const ANISO_APP_CONTROLLED: u32 = 0xFFFFFFFF;

const OPT_ANISO_UNIFIED: &[SettingOption] = &[
    SettingOption { label: "Controlado por App 3D", label_en: "3D App Controlled", value: ANISO_APP_CONTROLLED },
    SettingOption { label: "Desactivado", label_en: "Off", value: 0x00000001 },
    SettingOption { label: "2x", label_en: "2x", value: 0x00000002 },
    SettingOption { label: "4x", label_en: "4x", value: 0x00000004 },
    SettingOption { label: "8x", label_en: "8x", value: 0x00000008 },
    SettingOption { label: "12x", label_en: "12x", value: 0x0000000C },
    SettingOption { label: "16x", label_en: "16x", value: 0x00000010 },
];

const OPT_VIBRANCE_INTENSITY: &[SettingOption] = &[
    SettingOption { label: "0%", label_en: "0%", value: 0 },
    SettingOption { label: "10%", label_en: "10%", value: 10 },
    SettingOption { label: "20%", label_en: "20%", value: 20 },
    SettingOption { label: "25%", label_en: "25%", value: 25 },
    SettingOption { label: "30%", label_en: "30%", value: 30 },
    SettingOption { label: "40%", label_en: "40%", value: 40 },
    SettingOption { label: "50%", label_en: "50%", value: 50 },
    SettingOption { label: "60%", label_en: "60%", value: 60 },
    SettingOption { label: "70%", label_en: "70%", value: 70 },
    SettingOption { label: "75%", label_en: "75%", value: 75 },
    SettingOption { label: "80%", label_en: "80%", value: 80 },
    SettingOption { label: "90%", label_en: "90%", value: 90 },
    SettingOption { label: "100%", label_en: "100%", value: 100 },
];

const OPT_SHADER_CACHE: &[SettingOption] = &[
    SettingOption { label: "Desactivado", label_en: "Disabled", value: 0x00000000 },
    SettingOption { label: "128 MB", label_en: "128 MB", value: 0x00000080 },
    SettingOption { label: "256 MB", label_en: "256 MB", value: 0x00000100 },
    SettingOption { label: "512 MB", label_en: "512 MB", value: 0x00000200 },
    SettingOption { label: "1 GB", label_en: "1 GB", value: 0x00000400 },
    SettingOption { label: "4 GB", label_en: "4 GB", value: 0x00001000 },
    SettingOption { label: "5 GB", label_en: "5 GB", value: 0x00001400 },
    SettingOption { label: "8 GB", label_en: "8 GB", value: 0x00002000 },
    SettingOption { label: "10 GB", label_en: "10 GB", value: 0x00002800 },
    SettingOption { label: "16 GB", label_en: "16 GB", value: 0x00004000 },
    SettingOption { label: "100 GB", label_en: "100 GB", value: 0x00019000 },
    SettingOption { label: "Ilimitado", label_en: "Unlimited", value: 0xFFFFFFFF },
];

const OPT_THREADED: &[SettingOption] = &[
    SettingOption { label: "Auto", label_en: "Auto", value: 0 },
    SettingOption { label: "On", label_en: "On", value: 1 },
    SettingOption { label: "Off", label_en: "Off", value: 2 },
];

pub const ESSENTIAL_SETTINGS: &[SettingDef] = &[
    // Rendimiento & Sync
    SettingDef {
        id: 0x0005F543,
        category: Category::Performance,
        title: "Modo de Baja Latencia",
        title_en: "Low Latency Mode",
        description: "Reduce el retardo entre tu entrada y el cuadro en pantalla (Off / On / Ultra).",
        description_en: "Reduces delay between input and on-screen frame (Off / On / Ultra).",
        kind: ControlKind::Segmented,
        default_value: 0,
        options: OPT_LOW_LATENCY,
    },
    SettingDef {
        id: 0x00A879CF,
        category: Category::Performance,
        title: "Sincronización Vertical (V-Sync)",
        title_en: "Vertical Sync (V-Sync)",
        description: "Controla el tearing y sincroniza cuadros con la frecuencia del monitor.",
        description_en: "Controls screen tearing and syncs frames to monitor refresh rate.",
        kind: ControlKind::Dropdown,
        default_value: 0x60925292,
        options: OPT_VSYNC_EXACT,
    },
    SettingDef {
        id: 0x10835002,
        category: Category::Performance,
        title: "Límite de FPS (V3)",
        title_en: "Max Frame Rate (V3)",
        description: "Limita los FPS máximos para bajar temperatura, ruido y latencia.",
        description_en: "Caps maximum FPS to lower temperature, noise, and latency.",
        kind: ControlKind::Dropdown,
        default_value: 0,
        options: OPT_FPS_CAP,
    },
    SettingDef {
        id: 0x10835005,
        category: Category::Performance,
        title: "Límite de FPS en Segundo Plano",
        title_en: "Background App Max Frame Rate",
        description: "Ahorra GPU y energía cuando minimizas o cambias de ventana.",
        description_en: "Saves GPU and power when minimized or tabbed out.",
        kind: ControlKind::Dropdown,
        default_value: 0,
        options: OPT_BG_FPS_CAP,
    },
    SettingDef {
        id: 0x1094F157,
        category: Category::Performance,
        title: "G-SYNC (Global)",
        title_en: "G-SYNC (Global)",
        description: "Activa la sincronización adaptativa G-SYNC a nivel del driver.",
        description_en: "Enables G-SYNC adaptive sync at the driver level.",
        kind: ControlKind::Toggle,
        default_value: 0,
        options: OPT_OFF_ON,
    },
    SettingDef {
        id: 0x1094F1F7,
        category: Category::Performance,
        title: "Modo G-SYNC",
        title_en: "G-SYNC Mode",
        description: "Elige si G-SYNC aplica solo a pantalla completa o también a ventanas.",
        description_en: "Choose whether G-SYNC applies to fullscreen only or windowed too.",
        kind: ControlKind::Segmented,
        default_value: 1,
        options: OPT_GSYNC_MODE,
    },
    SettingDef {
        id: 0x0064B541,
        category: Category::Performance,
        title: "Frecuencia de Actualización Preferida",
        title_en: "Preferred Refresh Rate",
        description: "Usa la tasa de refresco más alta disponible del monitor.",
        description_en: "Uses the highest available refresh rate of the monitor.",
        kind: ControlKind::Segmented,
        default_value: 0,
        options: OPT_REFRESH_RATE,
    },
    SettingDef {
        id: 0x1057EB71,
        category: Category::Performance,
        title: "Modo de Gestión de Energía",
        title_en: "Power Management Mode",
        description: "Equilibra ahorro energético o rendimiento máximo constante de la GPU.",
        description_en: "Balances power saving or constant maximum GPU performance.",
        kind: ControlKind::Segmented,
        default_value: 5,
        options: OPT_POWER_MODE,
    },

    // DLSS & Reescalado
    SettingDef {
        id: 0x10E41E01,
        category: Category::Dlss,
        title: "DLSS Super Resolution — Versión DLL",
        title_en: "DLSS Super Resolution — DLL Version",
        description: "Usa la versión del juego o reemplaza con el último DLL global (Transformer).",
        description_en: "Uses the game's version or overrides with the latest global DLL (Transformer).",
        kind: ControlKind::Dropdown,
        default_value: 0,
        options: OPT_OFF_ON,
    },
    SettingDef {
        id: 0x10E41DF3,
        category: Category::Dlss,
        title: "DLSS — Preset de Modelo",
        title_en: "DLSS — Model Preset",
        description: "Fuerza un modelo específico de DLSS (CNN, Transformer Gen 1 o Transformer Gen 2).",
        description_en: "Forces a specific DLSS model (CNN, Transformer Gen 1, or Transformer Gen 2).",
        kind: ControlKind::Dropdown,
        default_value: 0,
        options: OPT_DLSS_PRESET,
    },
    SettingDef {
        id: 0x10E41E02,
        category: Category::Dlss,
        title: "DLSS Ray Reconstruction — Versión DLL",
        title_en: "DLSS Ray Reconstruction — DLL Version",
        description: "Usa la versión del juego o reemplaza DLSS-RR con el último DLL global.",
        description_en: "Uses the game's version or overrides DLSS-RR with the latest global DLL.",
        kind: ControlKind::Dropdown,
        default_value: 0,
        options: OPT_OFF_ON,
    },
    SettingDef {
        id: 0x10E41E03,
        category: Category::Dlss,
        title: "DLSS Frame Generation — Versión DLL",
        title_en: "DLSS Frame Generation — DLL Version",
        description: "Usa la versión del juego o reemplaza DLSS-FG con el último DLL global.",
        description_en: "Uses the game's version or overrides DLSS-FG with the latest global DLL.",
        kind: ControlKind::Dropdown,
        default_value: 0,
        options: OPT_OFF_ON,
    },
    SettingDef {
        id: 0x10E41DF4,
        category: Category::Dlss,
        title: "Forzar DLAA (Resolución Nativa)",
        title_en: "Force DLAA (Native Resolution)",
        description: "Convierte los modos de reescalado DLSS en antialiasing nativo DLAA.",
        description_en: "Turns DLSS upscaling modes into native-resolution DLAA antialiasing.",
        kind: ControlKind::Toggle,
        default_value: 0,
        options: OPT_OFF_ON,
    },
    SettingDef {
        id: 0x104D6667,
        category: Category::Dlss,
        title: "DLSS Multi Frame Generation",
        title_en: "DLSS Multi Frame Generation",
        description: "Fija el multiplicador de generación de cuadros (2x / 3x / 4x) en GPUs compatibles.",
        description_en: "Sets the frame generation multiplier (2x / 3x / 4x) on supported GPUs.",
        kind: ControlKind::Segmented,
        default_value: 0,
        options: OPT_DLSS_MFG,
    },
    SettingDef {
        id: 0xB0D384C0,
        category: Category::Dlss,
        title: "Smooth Motion",
        title_en: "Smooth Motion",
        description: "Generación de cuadros a nivel de driver para juegos sin DLSS-FG nativo.",
        description_en: "Driver-level frame generation for games without native DLSS-FG.",
        kind: ControlKind::Toggle,
        default_value: 0,
        options: OPT_OFF_ON,
    },

    // Calidad & Imagen
    SettingDef {
        id: 0x00CE2691,
        category: Category::Quality,
        title: "Calidad de Filtrado de Texturas",
        title_en: "Texture Filtering Quality",
        description: "Ajusta el balance entre nitidez de texturas y rendimiento.",
        description_en: "Balances texture sharpness and performance.",
        kind: ControlKind::Segmented,
        default_value: 0,
        options: OPT_TEX_QUALITY,
    },
    SettingDef {
        id: ANISO_SETTING_ID,
        category: Category::Quality,
        title: "Filtrado Anisotrópico",
        title_en: "Anisotropic Filtering",
        description: "Mejora la nitidez de texturas en ángulos oblicuos (App 3D, Desactivado, 2x–16x).",
        description_en: "Improves texture sharpness at oblique angles (3D App, Off, 2x–16x).",
        kind: ControlKind::Dropdown,
        default_value: ANISO_APP_CONTROLLED,
        options: OPT_ANISO_UNIFIED,
    },
    SettingDef {
        id: 0x00598928,
        category: Category::Quality,
        title: "Filtro de Nitidez (Sharpening)",
        title_en: "Image Sharpening",
        description: "Aplica realce de nitidez por driver para imagen más definida.",
        description_en: "Applies driver-level sharpening for a crisper image.",
        kind: ControlKind::Toggle,
        default_value: 0,
        options: OPT_OFF_ON,
    },
    SettingDef {
        id: 0x1074C972,
        category: Category::Quality,
        title: "Antialiasing FXAA",
        title_en: "Antialiasing — FXAA",
        description: "Suavizado rápido de bordes con impacto mínimo en rendimiento.",
        description_en: "Fast edge smoothing with minimal performance impact.",
        kind: ControlKind::Toggle,
        default_value: 0,
        options: OPT_OFF_ON,
    },

    // RTX & Sistema
    SettingDef {
        id: 0x00DD48FB,
        category: Category::System,
        title: "RTX HDR",
        title_en: "RTX HDR",
        description: "Convierte juegos SDR a HDR en tiempo real usando IA en monitores HDR.",
        description_en: "Converts SDR games to HDR in real time using AI on HDR displays.",
        kind: ControlKind::Toggle,
        default_value: 0,
        options: OPT_OFF_ON,
    },
    SettingDef {
        id: 0x00980880,
        category: Category::System,
        title: "RTX Dynamic Vibrance",
        title_en: "RTX Dynamic Vibrance",
        description: "Realza colores y claridad visual automáticamente sin saturar pieles.",
        description_en: "Automatically enhances colors and clarity without oversaturating skin tones.",
        kind: ControlKind::Toggle,
        default_value: 0,
        options: OPT_OFF_ON,
    },
    SettingDef {
        id: 0x00ABAB22,
        category: Category::System,
        title: "RTX Dynamic Vibrance — Intensidad",
        title_en: "RTX Dynamic Vibrance — Intensity",
        description: "Nivel de intensidad del filtro RTX Dynamic Vibrance.",
        description_en: "Intensity level for the RTX Dynamic Vibrance filter.",
        kind: ControlKind::Dropdown,
        default_value: 50,
        options: OPT_VIBRANCE_INTENSITY,
    },
    SettingDef {
        id: 0x00AC8497,
        category: Category::System,
        title: "Tamaño de Caché de Shaders",
        title_en: "Shader Cache Size",
        description: "Define el límite de caché en disco para reducir tirones (stuttering).",
        description_en: "Sets disk cache size limit to reduce shader stuttering.",
        kind: ControlKind::Dropdown,
        default_value: 0xFFFFFFFF,
        options: OPT_SHADER_CACHE,
    },
    SettingDef {
        id: 0x000F00BA,
        category: Category::System,
        title: "Resizable BAR (rBAR)",
        title_en: "Resizable BAR (rBAR)",
        description: "Permite a la CPU acceder a toda la VRAM simultáneamente.",
        description_en: "Allows the CPU to access the entire GPU VRAM simultaneously.",
        kind: ControlKind::Toggle,
        default_value: 0,
        options: OPT_OFF_ON,
    },
    SettingDef {
        id: 0x20C1221E,
        category: Category::System,
        title: "Optimización Enlazada",
        title_en: "Threaded Optimization",
        description: "Distribuye trabajo del driver entre múltiples núcleos de la CPU.",
        description_en: "Distributes driver workload across multiple CPU cores.",
        kind: ControlKind::Segmented,
        default_value: 0,
        options: OPT_THREADED,
    },
];

pub fn option_label_for(def: &SettingDef, val: u32, lang: Lang) -> String {
    if let Some(opt) = def.options.iter().find(|o| o.value == val) {
        return opt.text(lang).to_string();
    }
    if def.id == 0x10835002 || def.id == 0x10835005 {
        return if val == 0 {
            tr(lang, "Sin límite (Off)", "Unlimited (Off)").into()
        } else {
            format!("{val} FPS")
        };
    }
    format!("0x{val:08X}")
}
