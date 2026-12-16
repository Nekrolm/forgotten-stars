"""Материалы моделей. Имена `faction*` и `glow*` игра перекрашивает в цвет фракции
(`Models.paint`), остальные остаются как записаны здесь. Цвета заданы в sRGB (как их видно на
экране); в линейные значения glTF их переводит `kit.write_glb`."""

MATERIALS = {
    # Перекрашиваемые: цвет здесь виден только вне игры.
    "faction": {"color": (0.5, 0.5, 0.5), "metallic": 0.25, "roughness": 0.55},
    "glow": {"color": (1.0, 0.95, 0.8), "metallic": 0.0, "roughness": 0.3, "emissive": (1.0, 0.9, 0.6)},
    # Общие.
    "steel": {"color": (0.17, 0.18, 0.21), "metallic": 0.75, "roughness": 0.45},
    "stone": {"color": (0.56, 0.54, 0.5), "metallic": 0.0, "roughness": 0.9},
    "stone_dark": {"color": (0.36, 0.35, 0.35), "metallic": 0.0, "roughness": 0.85},
    "roof": {"color": (0.24, 0.25, 0.3), "metallic": 0.3, "roughness": 0.6},
    # Конклав Стражей.
    "enamel": {"color": (0.84, 0.84, 0.8), "metallic": 0.1, "roughness": 0.28},
    "brass": {"color": (0.8, 0.6, 0.24), "metallic": 0.9, "roughness": 0.35},
    # Багровый Хор.
    "soot": {"color": (0.07, 0.065, 0.07), "metallic": 0.15, "roughness": 0.8},
    "bone": {"color": (0.84, 0.78, 0.62), "metallic": 0.0, "roughness": 0.6},
    "copper": {"color": (0.74, 0.4, 0.22), "metallic": 0.9, "roughness": 0.4},
    "gold": {"color": (0.6, 0.48, 0.2), "metallic": 0.85, "roughness": 0.5},
    # Наследие Ашар.
    "nacre": {"color": (0.86, 0.82, 0.9), "metallic": 0.3, "roughness": 0.22},
    "black_glass": {"color": (0.03, 0.04, 0.05), "metallic": 0.6, "roughness": 0.08},
    "glass": {"color": (0.75, 0.92, 0.95), "metallic": 0.2, "roughness": 0.05, "alpha": 0.38},
    # Ржавые кланы.
    "rust": {"color": (0.43, 0.2, 0.1), "metallic": 0.3, "roughness": 0.85},
    "iron": {"color": (0.24, 0.23, 0.22), "metallic": 0.7, "roughness": 0.6},
    "signal": {"color": (0.95, 0.78, 0.08), "metallic": 0.1, "roughness": 0.5},
    "rubber": {"color": (0.05, 0.05, 0.05), "metallic": 0.0, "roughness": 0.9},
    # Оттенки цвета фракции: загрузчик красит `faction_dark*` темнее, `faction_light*` светлее.
    "faction_dark": {"color": (0.3, 0.3, 0.3), "metallic": 0.3, "roughness": 0.6},
    "faction_light": {"color": (0.72, 0.72, 0.72), "metallic": 0.15, "roughness": 0.45},
    # Кубик: тело и вставки значков цветами `FaceIcon.COLORS`.
    "die_body": {"color": (0.13, 0.14, 0.19), "metallic": 0.15, "roughness": 0.35},
    "die_groove": {"color": (0.03, 0.03, 0.05), "metallic": 0.0, "roughness": 0.7},
    "die_offence": {"color": (0.92, 0.32, 0.22), "metallic": 0.0, "roughness": 0.4, "emissive": (0.6, 0.2, 0.14)},
    "die_defence": {"color": (0.32, 0.56, 0.96), "metallic": 0.0, "roughness": 0.4, "emissive": (0.2, 0.36, 0.62)},
    "die_morale": {"color": (0.96, 0.8, 0.3), "metallic": 0.0, "roughness": 0.4, "emissive": (0.62, 0.5, 0.18)},
    # Жетоны: тёмное поле, светлая вставка знака, цвета ресурсов как у `Glyph.COLORS`.
    "token_face": {"color": (0.1, 0.11, 0.14), "metallic": 0.3, "roughness": 0.5},
    "token_inlay": {"color": (0.9, 0.88, 0.8), "metallic": 0.2, "roughness": 0.35, "emissive": (0.3, 0.29, 0.26)},
    "token_rim": {"color": (0.42, 0.43, 0.47), "metallic": 0.8, "roughness": 0.4},
    "asset_forge": {"color": (0.95, 0.55, 0.25), "metallic": 0.1, "roughness": 0.4, "emissive": (0.5, 0.28, 0.12)},
    "asset_cache": {"color": (0.55, 0.85, 0.45), "metallic": 0.1, "roughness": 0.4, "emissive": (0.28, 0.44, 0.22)},
    "asset_reinforcement": {"color": (0.45, 0.7, 1.0), "metallic": 0.1, "roughness": 0.4, "emissive": (0.22, 0.36, 0.52)},
    # Шторм Разлома: имена не начинаются с `glow`, игра их не перекрашивает.
    "storm": {"color": (0.6, 0.35, 0.95), "metallic": 0.0, "roughness": 0.3, "emissive": (0.6, 0.3, 1.0), "alpha": 0.8},
    "storm_core": {"color": (0.74, 0.5, 1.0), "metallic": 0.0, "roughness": 0.4, "emissive": (0.55, 0.3, 0.95)},
    "storm_dark": {"color": (0.1, 0.05, 0.2), "metallic": 0.1, "roughness": 0.5, "emissive": (0.14, 0.05, 0.3)},
    # Эмблемы.
    "emblem_metal": {"color": (0.8, 0.7, 0.46), "metallic": 0.85, "roughness": 0.32},
    "emblem_dark": {"color": (0.07, 0.08, 0.1), "metallic": 0.4, "roughness": 0.5},
    # Арена: камень и бетон нейтральные (загрузчик может подкрасить `rock*` под мир).
    "rock": {"color": (0.42, 0.4, 0.37), "metallic": 0.0, "roughness": 0.95},
    "rock_dark": {"color": (0.29, 0.28, 0.27), "metallic": 0.0, "roughness": 0.95},
    "concrete": {"color": (0.45, 0.44, 0.41), "metallic": 0.0, "roughness": 0.9},
    "concrete_dark": {"color": (0.28, 0.28, 0.28), "metallic": 0.0, "roughness": 0.9},
    "sandbag": {"color": (0.56, 0.5, 0.37), "metallic": 0.0, "roughness": 0.95},
    "mud": {"color": (0.12, 0.1, 0.08), "metallic": 0.0, "roughness": 1.0},
    "timber": {"color": (0.3, 0.21, 0.13), "metallic": 0.0, "roughness": 0.9},
    "void": {"color": (0.02, 0.02, 0.025), "metallic": 0.0, "roughness": 0.9},
    "plating": {"color": (0.36, 0.38, 0.42), "metallic": 0.6, "roughness": 0.55},
    "scorch": {"color": (0.08, 0.075, 0.07), "metallic": 0.2, "roughness": 0.9},
    "lit_windows": {"color": (1.0, 0.85, 0.55), "metallic": 0.0, "roughness": 0.4, "emissive": (1.0, 0.75, 0.4)},
    "ember": {"color": (1.0, 0.5, 0.15), "metallic": 0.0, "roughness": 0.4, "emissive": (1.0, 0.4, 0.08)},
}
