extends TargetMode
## Улучшения приказов: применить своё (`use_order_upgrade`) и уступить чужому
## (`destroy_for_upgrade`).
##
## Вопрос стоит на полосе режима рядом с карточкой улучшения: «Применить» и «Не сейчас»
## или сразу выбор — приказ другого вида, вид жетона, жетон приказа на колоду событий.
## Цели на карте и на постановке удара подсвечены: постройка для замены, область для
## покупки отряда, пустота для моста, вражеский отряд, кубик удара, свои корабли для ухода
## (отряд, затем область). Чужое улучшение требует уничтожить своё на мире: свои отряды
## и постройки там обведены красным, щелчок уничтожает.


func mode_name() -> String:
	return "upgrade"


func show() -> void:
	var upgrade := String(request["upgrade"])
	open_bar()
	if String(request["decision"]) == "use_order_upgrade":
		var used := false
		for owned: Dictionary in own_player().get("order_upgrades", []):
			if String(owned["upgrade"]) == upgrade:
				used = bool(owned.get("used", false))
		ctx.bar.add_chip(UpgradeChip.make(upgrade, ctx.names, used))
	else:
		ctx.map.ensure_visible(ctx.map.area_center(int(request["area"])))
	ctx.bar.set_info(tr("ui.pick_target") if has_targets() else "")
	show_targets()


func target_style() -> String:
	return "danger" if String(request.get("decision", "")) == "destroy_for_upgrade" else "option"


func button_label(option: Dictionary) -> String:
	match String(option.get("command", "")):
		"execute":
			return tr("ui.upgrade_use")
		"done":
			return tr("ui.scheme_not_now")
		"choose_asset":
			return tr("asset." + String(option["kind"]))
	return super.button_label(option)


func button_tooltip(option: Dictionary) -> String:
	if String(option.get("command", "")) == "execute":
		return tr("order_upgrade_text." + String(request["upgrade"]))
	return super.button_tooltip(option)
