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
}
