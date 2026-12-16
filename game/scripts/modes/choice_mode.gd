extends TargetMode
## Короткий выбор без карты: соперник — цель способности (`choose_player`), какой жетон
## ресурса отдать по чужой способности (`lose_asset`). Кнопки соперников окрашены
## цветом фракции, жетоны — цветом вида и с числом своих жетонов этого вида.


func mode_name() -> String:
	return "choice"


func show() -> void:
	open_bar()
	match String(request["decision"]):
		"choose_player":
			for index in options().size():
				var seat := int(options()[index]["player"])
				var button := add_option_action(index, ctx.names.faction(seat), "")
				button.add_theme_color_override("font_color", ctx.map.faction_color(seat).lightened(0.45))
		"lose_asset":
			var assets: Dictionary = own_player()["assets"]
			for index in options().size():
				var kind := String(options()[index].get("kind", ""))
				var button := add_option_action(index, "%s  ×%d" % [tr("asset." + kind), int(assets.get(kind, 0))],
					tr("asset_text." + kind))
				button.add_theme_color_override("font_color", Glyph.COLORS.get(kind, Color.WHITE).lightened(0.3))
		_:
			show_targets()
