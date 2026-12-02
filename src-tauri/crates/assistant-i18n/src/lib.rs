use std::{
    collections::HashMap,
    sync::{LazyLock, OnceLock, RwLock},
};

use serde_json::Value;

#[doc(hidden)]
pub const CATALOG_REVISION: &str = env!("ASSISTANT_I18N_CATALOG_REVISION");

pub const DEFAULT_LOCALE: &str = "zh-CN";

pub const SHIPPED_LOCALES: [&str; 2] = ["zh-CN", "en-US"];

static ZH_CN: &str = include_str!("../locales/zh-CN.json");
static EN_US: &str = include_str!("../locales/en-US.json");

fn flatten_json(value: &Value, prefix: &str, out: &mut HashMap<&'static str, &'static str>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let new_prefix = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_json(v, &new_prefix, out);
            }
        }
        Value::String(s) => {
            let key: &'static str = Box::leak(prefix.to_string().into_boxed_str());
            let text: &'static str = Box::leak(s.clone().into_boxed_str());
            out.insert(key, text);
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) => {
            let key: &'static str = Box::leak(prefix.to_string().into_boxed_str());
            let text: &'static str = Box::leak(value.to_string().into_boxed_str());
            out.insert(key, text);
        }
    }
}

fn load_catalog(raw: &str) -> HashMap<&'static str, &'static str> {
    let parsed: Value = serde_json::from_str(raw).expect("parse locale JSON");
    let mut flat = HashMap::new();
    flatten_json(&parsed, "", &mut flat);
    flat
}

struct Catalog {
    zh_cn: HashMap<&'static str, &'static str>,
    en_us: HashMap<&'static str, &'static str>,
}

static CATALOG: OnceLock<Catalog> = OnceLock::new();

fn catalog() -> &'static Catalog {
    CATALOG.get_or_init(|| Catalog {
        zh_cn: load_catalog(ZH_CN),
        en_us: load_catalog(EN_US),
    })
}

pub fn locale_code(code: &str) -> &str {
    if let Some(shipped) = SHIPPED_LOCALES
        .iter()
        .copied()
        .find(|shipped| code.eq_ignore_ascii_case(shipped))
    {
        return shipped;
    }
    let normalized = code.replace('_', "-").to_ascii_lowercase();
    SHIPPED_LOCALES
        .iter()
        .copied()
        .find(|shipped| shipped.eq_ignore_ascii_case(&normalized))
        .unwrap_or(DEFAULT_LOCALE)
}

pub fn text(locale: &str, key: &str) -> &'static str {
    let resolved = locale_code(locale);
    let cat = catalog();
    let hit = match resolved {
        "zh-CN" => cat.zh_cn.get(key),
        "en-US" => cat.en_us.get(key),
        _ => cat.zh_cn.get(key),
    };
    if let Some(value) = hit {
        return value;
    }
    static MISSES: OnceLock<RwLock<HashMap<String, &'static str>>> = OnceLock::new();
    let misses = MISSES.get_or_init(|| RwLock::new(HashMap::new()));
    let cache_key = format!("{resolved}\0{key}");
    if let Some(value) = misses
        .read()
        .expect("translation cache read lock")
        .get(&cache_key)
    {
        return value;
    }
    let leaked: &'static str = Box::leak(key.to_string().into_boxed_str());
    misses
        .write()
        .expect("translation cache write lock")
        .insert(cache_key, leaked);
    leaked
}

pub fn format_text(locale: &str, key: &str, values: &[(&str, String)]) -> String {
    let mut message = text(locale, key).to_owned();
    for (name, value) in values {
        message = message.replace(&format!("%{{{name}}}"), value);
    }
    message
}

static CURRENT_LOCALE: LazyLock<RwLock<String>> =
    LazyLock::new(|| RwLock::new(String::from(DEFAULT_LOCALE)));

pub fn init_global(locale: &str) {
    let resolved = locale_code(locale);
    if let Ok(mut guard) = CURRENT_LOCALE.write() {
        *guard = resolved.to_string();
    }
}

pub fn set_locale(locale: &str) {
    let resolved = locale_code(locale);
    if let Ok(mut guard) = CURRENT_LOCALE.write() {
        *guard = resolved.to_string();
    }
}

pub fn t(key: &str) -> String {
    let locale = current_locale();
    text(&locale, key).to_string()
}

pub fn t_with_args(key: &str, args: &HashMap<&str, &str>) -> String {
    let locale = current_locale();
    format_text(
        &locale,
        key,
        &args
            .iter()
            .map(|(k, v)| (*k, v.to_string()))
            .collect::<Vec<_>>(),
    )
}

pub fn current_locale() -> String {
    CURRENT_LOCALE
        .read()
        .map(|guard| guard.clone())
        .unwrap_or_else(|_| DEFAULT_LOCALE.to_string())
}
