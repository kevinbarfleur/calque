extends Node2D
## Montre un combat. « -- --combat 2 --graine 7 » choisit lequel, et « --regle avant » le joue avec l'ancienne
## règle. « -- --simuler 200 » ne montre rien : chaque équipe en rencontre chaque autre deux cents fois, avec
## l'ancienne règle puis la nouvelle, une ligne par rencontre ; « --equipe 2 » se limite à celles de la deuxième.
## « -- --raconter 1 --graine 1 » écrit le premier combat pas à pas, avec chaque règle : de quoi le rejouer dans une page.

const FOND := Color("17161c")
const CASES := [Color("211f28"), Color("25232d")]
const EQUIPES := [Color("e58a5c"), Color("62a9d8")]
const CLAIR := Color("f1ece4")
const GRIS := Color("9a94a3")
const VIE := Color("7cc47f")
const DUREE_D_UN_COUP := 0.35
const DUREE_D_UN_NOMBRE := 0.8

var combat := 0
var graine := 7
var au_plus_faible := true
var vitesse := 1.0
var partie: Partie
var _retard := 0.0
var _en_pause := false
## Les coups encore à l'image, et depuis combien de temps.
var _traces: Array[Dictionary] = []
var _titre: Label
var _sous: Label
var _boutons: HBoxContainer
var _pause: Button


func _ready() -> void:
	var mots := OS.get_cmdline_user_args()
	var fois := int(_apres(mots, "--simuler", "0"))
	if fois > 0:
		_simuler(fois, int(_apres(mots, "--equipe", "0")))
		set_process(false)
		get_tree().quit()
		return
	var raconte := int(_apres(mots, "--raconter", "0"))
	combat = clampi(int(_apres(mots, "--combat", "1")) - 1, 0, Partie.COMBATS.size() - 1)
	graine = int(_apres(mots, "--graine", "7"))
	if raconte > 0:
		var equipes: Array = Partie.COMBATS[clampi(raconte - 1, 0, Partie.COMBATS.size() - 1)]
		for nouvelle: bool in [false, true]:
			print("COMBAT ", JSON.stringify(Partie.raconter(equipes[0], equipes[1], graine, nouvelle)))
		set_process(false)
		get_tree().quit()
		return
	au_plus_faible = _apres(mots, "--regle", "après") != "avant"
	RenderingServer.set_default_clear_color(FOND)
	_titre = Label.new()
	_sous = Label.new()
	_boutons = HBoxContainer.new()
	var dessus := CanvasLayer.new()
	add_child(dessus)
	for texte: Label in [_titre, _sous]:
		texte.position = Vector2(32, 24 if texte == _titre else 64)
		texte.add_theme_font_size_override("font_size", 30 if texte == _titre else 19)
		texte.add_theme_color_override("font_color", CLAIR if texte == _titre else GRIS)
		dessus.add_child(texte)
	_boutons.add_theme_constant_override("separation", 10)
	dessus.add_child(_boutons)
	for fois_plus_vite: int in [1, 2, 4]:
		_bouton("× %d" % fois_plus_vite, func() -> void: vitesse = fois_plus_vite)
	_pause = _bouton("Pause", _arreter)
	_bouton("Recommencer", _commencer)
	_bouton("Autre graine", func() -> void:
		graine += 1
		_commencer())
	# Le combat attend pendant que Calque montre autre chose : on n'en rate rien.
	Calque.montre.connect(func(oui: bool) -> void: set_process(oui and not _en_pause))
	_commencer()


func _apres(mots: PackedStringArray, mot: String, sinon: String) -> String:
	var rang := mots.find(mot)
	return mots[rang + 1] if rang >= 0 and rang + 1 < mots.size() else sinon


## Chaque équipe contre celles qui la suivent. Le numéro 0 les fait toutes.
func _simuler(fois: int, laquelle: int) -> void:
	var noms := Partie.EQUIPES.keys()
	for i in noms.size():
		for j in range(i + 1, noms.size() if laquelle in [0, i + 1] else 0):
			for nouvelle: bool in [false, true]:
				print("BILAN ", JSON.stringify(Partie.beaucoup(noms[i], noms[j], fois, nouvelle)))


func _bouton(nom: String, faire: Callable) -> Button:
	var bouton := Button.new()
	bouton.text = nom
	bouton.focus_mode = Control.FOCUS_NONE
	bouton.add_theme_font_size_override("font_size", 19)
	bouton.custom_minimum_size = Vector2(64, 42)
	bouton.pressed.connect(faire)
	_boutons.add_child(bouton)
	return bouton


func _commencer() -> void:
	partie = Partie.new(Partie.COMBATS[combat][0], Partie.COMBATS[combat][1], graine, au_plus_faible)
	_retard = 0.0
	_traces.clear()
	if _en_pause:
		_arreter()


## Met le combat en pause, ou le reprend.
func _arreter() -> void:
	_en_pause = not _en_pause
	set_process(not _en_pause)
	_pause.text = "Reprendre" if _en_pause else "Pause"


func _process(dt: float) -> void:
	_retard += dt * vitesse
	while _retard >= Partie.PAS:
		_retard -= Partie.PAS
		partie.avancer()
		for coup in partie.coups:
			_traces.append(coup.merged({"age": 0.0, "d_ou": coup["de"].ou, "la": coup["vers"].ou}))
	for trace in _traces:
		trace["age"] += dt * vitesse
	_traces = _traces.filter(func(trace: Dictionary) -> bool: return trace["age"] < DUREE_D_UN_NOMBRE)
	var equipes: Array = Partie.COMBATS[combat]
	var rencontre := "%s contre %s" % [equipes[0], equipes[1].to_lower()]
	var fin: String = ["", "L'équipe orange gagne", "L'équipe bleue gagne", "Personne ne gagne"][partie.gagnant + 1]
	var ici := "combat %d%s, graine %d, à %.0f s" % [combat + 1, "" if au_plus_faible else " avec l'ancienne règle", graine, floorf(partie.temps)]
	_titre.text = rencontre if fin.is_empty() else fin
	_sous.text = ("" if fin.is_empty() else rencontre + ", ") + ici
	# Un auto-battler n'a pas de joueur à suivre : il dit à Calque où il en est, dans ses mots.
	Calque.dire(ici if fin.is_empty() else ici + ", " + fin.to_lower())
	queue_redraw()


func _draw() -> void:
	if partie == null:
		return
	var zone := get_viewport_rect().size
	_boutons.position = Vector2((zone.x - _boutons.size.x) / 2.0, zone.y - 74.0)
	var cote := minf((zone.x - 64.0) / Partie.COLONNES, (zone.y - 232.0) / Partie.RANGEES)
	var plateau := Vector2(Partie.COLONNES, Partie.RANGEES) * cote
	draw_set_transform(Vector2((zone.x - plateau.x) / 2.0, 118.0 + (zone.y - 232.0 - plateau.y) / 2.0))
	for x in Partie.COLONNES:
		for y in Partie.RANGEES:
			draw_rect(Rect2(Vector2(x, y) * cote, Vector2.ONE * cote).grow(-1.5), CASES[(x + y) % 2])
	for unite in partie.unites:
		if not unite.debout():
			_croix(unite.ou * cote, cote * 0.12, EQUIPES[unite.equipe].darkened(0.5))
	for trace in _traces:
		if trace["age"] < DUREE_D_UN_COUP:
			var teinte: Color = VIE if trace["soin"] else EQUIPES[trace["de"].equipe]
			var part: float = trace["age"] / DUREE_D_UN_COUP
			draw_line(trace["d_ou"].lerp(trace["la"], part * 0.6) * cote, trace["d_ou"].lerp(trace["la"], minf(part * 1.8, 1.0)) * cote,
				Color(teinte, 1.0 - part), cote * (0.09 if trace["fort"] else 0.05), true)
	for unite in partie.unites:
		if unite.debout():
			_unite(unite, cote)
	var police := ThemeDB.fallback_font
	for trace in _traces:
		var part: float = trace["age"] / DUREE_D_UN_NOMBRE
		var grand := int(cote * (0.27 if trace["fort"] else 0.19))
		var teinte := VIE if trace["soin"] else CLAIR
		draw_string(police, trace["la"] * cote - Vector2(cote * 0.5, cote * (0.42 + part * 0.35)), "%s%.0f" % ["+" if trace["soin"] else "", trace["valeur"]],
			HORIZONTAL_ALIGNMENT_CENTER, cote, grand, Color(teinte, 1.0 - part * part))


func _unite(unite: Partie.Unite, cote: float) -> void:
	var la := unite.ou * cote
	var r := cote * 0.27
	var teinte: Color = EQUIPES[unite.equipe]
	draw_circle(la + Vector2(0, r * 1.05), r * 0.8, Color(0, 0, 0, 0.25))
	match unite.sorte:
		"bouclier":
			draw_rect(Rect2(la - Vector2(r, r), Vector2(r, r) * 2.0), teinte)
			draw_rect(Rect2(la - Vector2(r, r) * 0.5, Vector2(r, r)), teinte.darkened(0.35))
		"lame":
			var sens := 1.0 if unite.equipe == 0 else -1.0
			draw_colored_polygon([la + Vector2(r * 1.25 * sens, 0), la + Vector2(-r * sens, -r), la + Vector2(-r * 0.45 * sens, 0), la + Vector2(-r * sens, r)], teinte)
		"archer":
			draw_colored_polygon([la + Vector2(0, -r * 1.2), la + Vector2(r, 0), la + Vector2(0, r * 1.2), la + Vector2(-r, 0)], teinte)
			draw_circle(la, r * 0.32, teinte.darkened(0.4))
		"soigneur":
			draw_circle(la, r, teinte, true, -1.0, true)
			for bras: Vector2 in [Vector2(r * 0.55, 0), Vector2(0, r * 0.55)]:
				draw_line(la - bras, la + bras, CLAIR, r * 0.3)
	var barre := Rect2(la + Vector2(-r, -r * 1.75), Vector2(r * 2.0, maxf(4.0, cote * 0.05)))
	draw_rect(barre, Color(0, 0, 0, 0.5))
	barre.size.x *= unite.vie / unite.vie_entiere
	draw_rect(barre, VIE)


func _croix(la: Vector2, r: float, teinte: Color) -> void:
	draw_line(la - Vector2(r, r), la + Vector2(r, r), teinte, r * 0.4)
	draw_line(la + Vector2(-r, r), la + Vector2(r, -r), teinte, r * 0.4)
