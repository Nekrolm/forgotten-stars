extends TargetMode
## Замысел (`use_scheme`): окно, где свой замысел можно применить или оставить.
##
## На полосе — карта замысла лицом (название, картинка, текст; наведение — крупно) и рядом
## короткий вопрос: «Применить» и «Не сейчас». Если замысел требует цели (отряд, система, область, постройка,
## кубик удара, жетон приказа в стопке), цели подсвечены на карте или на постановке боя,
## щелчок по цели применяет замысел. Продолжение замысла (ещё один отряд, ещё один кубик)
## приходит тем же видом запроса.


func mode_name() -> String:
	return "scheme"


func show() -> void:
	open_bar(Texts.fmt("ui.scheme_prompt", {"card": ctx.names.event_card(String(request["card"]))}))
	ctx.bar.content().add_child(CardFace.shown("event", String(request["card"])))
	ctx.bar.set_info(tr("ui.pick_target") if has_targets() else "")
	show_targets()


func button_label(option: Dictionary) -> String:
	match String(option.get("command", "")):
		"execute":
			return tr("ui.scheme_use")
		"done":
			return tr("ui.scheme_not_now")
	return super.button_label(option)


func button_tooltip(option: Dictionary) -> String:
	if String(option.get("command", "")) in ["execute", "done"]:
		return ""
	return super.button_tooltip(option)

