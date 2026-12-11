mod language;

#[cfg(test)]
mod tests;

use std::{
    collections::BTreeMap,
    sync::{
        LazyLock,
        atomic::{AtomicU8, Ordering},
    },
};

pub use language::Language;

static LANGUAGE: AtomicU8 = AtomicU8::new(Language::En as u8);
static ZH_CN: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("zh-cn.json")).expect("valid Chinese message catalog")
});

pub fn language() -> Language {
    if LANGUAGE.load(Ordering::Relaxed) == Language::ZhCn as u8 {
        Language::ZhCn
    } else {
        Language::En
    }
}

pub fn set_language(language: Language) {
    LANGUAGE.store(language as u8, Ordering::Relaxed);
}

pub fn tr(source: &str) -> &str {
    match language() {
        Language::En => source,
        Language::ZhCn => ZH_CN.get(source).map(String::as_str).unwrap_or(source),
    }
}

/// Insert named values into a catalog template without translating user data.
pub fn message(source: &str, arguments: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut result = String::new();
    let mut rest = tr(source);
    while let Some((prefix, field)) = rest.split_once('{') {
        let Some((name, suffix)) = field.split_once('}') else {
            break;
        };
        result.push_str(prefix);
        if let Some((_, value)) = arguments.iter().find(|(key, _)| *key == name) {
            use std::fmt::Write as _;
            let _ = write!(result, "{value}");
        } else {
            result.push('{');
            result.push_str(name);
            result.push('}');
        }
        rest = suffix;
    }
    result.push_str(rest);
    result
}
