extends SceneTree
## Лист карт для просмотра глазами (не входит в проверки): по фракции — рука, увеличенные
## карты, лавка, узкие карточки и рубашки. Снимки сохраняются в каталог из аргумента
## `--shots=<каталог>`. Запуск с графикой:
## xvfb-run -a godot --path game --rendering-driver opengl3 --resolution 1600x900 \
##     --script res://tests/card_sheet.gd -- --shots=/tmp/shots

const FACTIONS := ["wardens", "choir", "remnant", "clans"]


func _initialize() -> void:
	var shots := "/tmp/card_sheet"
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--shots="):
			shots = arg.trim_prefix("--shots=")
	DirAccess.make_dir_recursive_absolute(shots)
	var content: Dictionary = JSON.parse_string(StarsSession.content())
	Models.set_levels(content)
	CardFace.set_content(content)
	Texts.ensure_loaded()
	for locale: String in ["ru", "en"]:
		Texts.set_locale(locale)
		for faction: String in FACTIONS:
			var sheet := _sheet(content, faction)
			root.add_child(sheet)
			for _i in 4:
				await process_frame
			await RenderingServer.frame_post_draw
			root.get_texture().get_image().save_png("%s/cards_%s_%s.png" % [shots, faction, locale])
			sheet.free()
	quit(0)


func _sheet(content: Dictionary, faction: String) -> Control:
	var back := ColorRect.new()
	back.color = Color(0.05, 0.06, 0.09)
	back.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var margin := MarginContainer.new()
	margin.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side: String in ["left", "right", "top", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 16)
	back.add_child(margin)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 12)
	margin.add_child(column)
	var basic: Array = []
	var upgrades: Array = []
	for card: Dictionary in content["combat_cards"]:
		if card["faction"] == faction:
			(upgrades if card.get("level") != null else basic).append(card)
	var events: Array = content["event_cards"].filter(func(e: Dictionary) -> bool: return e["faction"] == faction)
	var orders: Array = content["order_upgrades"].filter(func(e: Dictionary) -> bool: return e["faction"] == faction)
	# Рука и увеличенные карты.
	var top := HBoxContainer.new()
	top.add_theme_constant_override("separation", 8)
	column.add_child(top)
	for card: Dictionary in basic:
		top.add_child(CardFace.combat(card, CardFace.Layout.HAND))
	top.add_child(CardFace.combat(upgrades[upgrades.size() - 1], CardFace.Layout.FULL))
	top.add_child(CardFace.event(events[0], CardFace.Layout.FULL))
	top.add_child(CardFace.event(events[events.size() - 1], CardFace.Layout.FULL))
	# Лавка: улучшения в малом виде.
	var shop := HBoxContainer.new()
	shop.add_theme_constant_override("separation", 6)
	column.add_child(shop)
	for card: Dictionary in upgrades:
		shop.add_child(CardFace.combat(card, CardFace.Layout.MINI))
	# Улучшения приказов на руке, узкие карточки и рубашки.
	var bottom := HBoxContainer.new()
	bottom.add_theme_constant_override("separation", 6)
	column.add_child(bottom)
	for upgrade: Dictionary in orders:
		bottom.add_child(CardFace.order_upgrade(upgrade, CardFace.Layout.HAND))
	var chips := VBoxContainer.new()
	bottom.add_child(chips)
	for card: Dictionary in basic.slice(0, 3):
		chips.add_child(CardFace.combat(card, CardFace.Layout.CHIP))
	chips.add_child(CardFace.event(events[4], CardFace.Layout.CHIP))
	var backs := HBoxContainer.new()
	chips.add_child(backs)
	for index in 4:
		backs.add_child(CardFace.card_back(faction, index == 0))
	backs.add_child(CardFace.card_back(faction, false, CardFace.SIZES[CardFace.Layout.CHIP] * Vector2(0.4, 1.2)))
	return back
