//! Тексты для игрока по ключам из `content/text/*.toml`.
//!
//! Мост встраивает файлы текстов при сборке и отдаёт клиенту плоский словарь
//! `"таблица.ключ" → строка`. Клиент строит из него переводы Godot (`Translation`)
//! и берёт все строки интерфейса через `tr("таблица.ключ")`. Так у текстов один источник
//! на оба языка, и они попадают в сборку игры вместе с библиотекой. Подробнее
//! в `docs/client.md`, раздел «Локализация».

use std::collections::BTreeMap;

/// Языки и их файлы текстов.
pub const LOCALES: [(&str, &str); 2] = [
    ("en", include_str!("../../../content/text/en.toml")),
    ("ru", include_str!("../../../content/text/ru.toml")),
];

/// Плоский словарь текстов языка или `None`, если такого языка нет.
///
/// Вложенные таблицы склеиваются через точку: `[ui] new_game = "..."` даёт ключ
/// `ui.new_game`.
pub fn flat(locale: &str) -> Option<BTreeMap<String, String>> {
    let (_, text) = LOCALES.iter().find(|(name, _)| *name == locale)?;
    let table: toml::Table = text.parse().expect("text files are valid TOML");
    let mut out = BTreeMap::new();
    flatten("", &table, &mut out);
    Some(out)
}

fn flatten(prefix: &str, table: &toml::Table, out: &mut BTreeMap<String, String>) {
    for (key, value) in table {
        let full = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        match value {
            toml::Value::String(text) => {
                out.insert(full, text.clone());
            }
            toml::Value::Table(inner) => flatten(&full, inner, out),
            other => panic!("text `{full}` must be a string, got {other}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_have_the_same_keys() {
        let en = flat("en").unwrap();
        let ru = flat("ru").unwrap();
        let only_en: Vec<&String> = en.keys().filter(|k| !ru.contains_key(*k)).collect();
        let only_ru: Vec<&String> = ru.keys().filter(|k| !en.contains_key(*k)).collect();
        assert!(only_en.is_empty(), "нет в ru: {only_en:?}");
        assert!(only_ru.is_empty(), "нет в en: {only_ru:?}");
    }

    #[test]
    fn placeholders_match_between_languages() {
        let en = flat("en").unwrap();
        let ru = flat("ru").unwrap();
        let names = |text: &str| -> Vec<String> {
            let mut names: Vec<String> = text
                .split('{')
                .skip(1)
                .filter_map(|part| part.split_once('}').map(|(name, _)| name.to_owned()))
                .collect();
            names.sort();
            names
        };
        for (key, text) in &en {
            assert_eq!(names(text), names(&ru[key]), "подстановки в `{key}`");
        }
    }

    #[test]
    fn nested_tables_become_dotted_keys() {
        let en = flat("en").unwrap();
        assert_eq!(en["faction.wardens"], "Warden Conclave");
        assert!(en.contains_key("ui.new_game"));
        assert!(flat("xx").is_none());
    }

    /// Строковые литералы вида `таблица.ключ` из исходников клиента и моста.
    fn source_literals() -> Vec<String> {
        fn walk(dir: &std::path::Path, out: &mut String) {
            for entry in std::fs::read_dir(dir).expect("каталог исходников") {
                let path = entry.expect("запись каталога").path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path
                    .extension()
                    .is_some_and(|ext| ext == "gd" || ext == "tscn" || ext == "rs")
                {
                    out.push_str(&std::fs::read_to_string(&path).expect("исходник читается"));
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut text = String::new();
        for dir in ["game/scripts", "game/scenes", "crates/godot/src"] {
            walk(&root.join(dir), &mut text);
        }
        text.split('"')
            .skip(1)
            .step_by(2)
            .filter(|literal| {
                literal.contains('.')
                    && literal.chars().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.'
                    })
            })
            .map(str::to_owned)
            .collect()
    }

    /// Ключи интерфейса и справочника, которые клиент не использует, не копятся: ключ
    /// встречается в исходниках целиком или его начало (`"ui.role_" + ...`) — частью
    /// составного ключа. Таблицы с ключами по данным и событиям ядра проверяют другие тесты.
    #[test]
    fn interface_keys_are_used() {
        let en = flat("en").unwrap();
        let literals = source_literals();
        let unused: Vec<&String> = en
            .keys()
            .filter(|key| {
                ["ui.", "rules.", "settings.", "action.", "net."]
                    .iter()
                    .any(|table| key.starts_with(table))
            })
            .filter(|key| {
                // Подсказка `<ключ>_tip` к используемому ключу: `tr(key + "_tip")`.
                let base = key.strip_suffix("_tip").unwrap_or(key);
                !literals.iter().any(|literal| {
                    literal == *key
                        || literal == base
                        || ((literal.ends_with('_') || literal.ends_with('.'))
                            && key.starts_with(literal.as_str()))
                })
            })
            .collect();
        assert!(unused.is_empty(), "неиспользуемые ключи: {unused:?}");
    }

    /// Ключи из исходников, которых нет в файлах текстов: игрок увидел бы сырой ключ.
    #[test]
    fn interface_keys_exist() {
        let en = flat("en").unwrap();
        let missing: Vec<String> = source_literals()
            .into_iter()
            .filter(|literal| {
                ["ui.", "rules.", "settings.", "net."]
                    .iter()
                    .any(|table| literal.starts_with(table))
                    && !literal.ends_with('_')
                    && !literal.ends_with('.')
            })
            .filter(|literal| !en.contains_key(literal))
            .collect();
        assert!(missing.is_empty(), "нет текстов для ключей: {missing:?}");
    }
}
