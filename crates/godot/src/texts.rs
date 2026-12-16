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
}
