use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Es,
    En,
}

#[inline]
pub fn tr(lang: Lang, es: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Es => es,
        Lang::En => en,
    }
}

fn lang_file_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("NvidiaAppLite").join("lang.txt")
}

pub fn load_lang() -> Lang {
    let path = lang_file_path();
    if let Ok(text) = std::fs::read_to_string(path) {
        if text.trim().eq_ignore_ascii_case("en") {
            return Lang::En;
        }
    }
    Lang::Es
}

pub fn save_lang(lang: Lang) {
    let path = lang_file_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let val = match lang {
        Lang::Es => "es",
        Lang::En => "en",
    };
    let _ = std::fs::write(path, val);
}
