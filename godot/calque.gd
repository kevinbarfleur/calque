extends Node
## Le lien entre un niveau et Calque, l'application où Kévin visite ce que les fils livrent.
##
## Calque lance le niveau avec « -- --calque <port> ». Ce script s'y connecte. Il dit où est le
## joueur, et Calque le montre sur la carte. Quand Kévin choisit un endroit de la carte, il y emmène
## le joueur. Quand Calque montre autre chose, le niveau se tait et ne dessine plus. Lancé sans Calque,
## il ne fait rien.
##
## Pour s'en servir, une seule chose : l'ajouter aux chargements automatiques du projet, sous le nom
## « Calque ». Le joueur est trouvé tout seul : c'est le CharacterBody3D qui porte la caméra, ses
## pieds à l'origine. S'il a une méthode « poser(pieds: Vector3, vers: Vector3) », elle sert à le
## déplacer et à le tourner : il arrive face à la chose demandée, ou là où la vue porte le plus loin.
## Pour désigner un autre nœud : « Calque.suivre(noeud) ».
##
## Un niveau peut n'être qu'un morceau de la carte : vers un endroit sans sol, le joueur ne part pas, et
## le niveau l'écrit à l'écran.
##
## Les positions sont en mètres, dans les axes du niveau : x vers l'est, y vers le haut, z vers le sud.
## Un cap se lit comme sur une boussole : 0 au nord (-z), 90 à l'est.

## Le joueur vient d'être emmené quelque part par Calque.
signal emmene(ou: Vector3)

const RYTHME := 0.1
const OEIL := 1.62
## Combien de fois par seconde le niveau vit quand Calque ne le montre pas. Il ne dessine plus rien,
## mais reste assez vif pour reparaître tout de suite.
const RYTHME_CACHE := 30

var _lien := StreamPeerTCP.new()
var _recu := PackedByteArray()
var _designe: Node3D
var _attente := 0.0
var _dit := ""
var _aller = null
var _cache := false
var _images_avant := 0
var _muet_avant := false
var _ecrit: CanvasLayer


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	var mots := OS.get_cmdline_user_args()
	var rang := mots.find("--calque")
	var port := int(mots[rang + 1]) if rang >= 0 and rang + 1 < mots.size() else 0
	if port <= 0 or _lien.connect_to_host("127.0.0.1", port) != OK:
		_finir()


## Désigne le joueur, quand il ne porte pas la caméra.
func suivre(noeud: Node3D) -> void:
	_designe = noeud


func _finir() -> void:
	set_process(false)
	set_physics_process(false)


func _process(dt: float) -> void:
	_lien.poll()
	match _lien.get_status():
		StreamPeerTCP.STATUS_CONNECTING:
			return
		StreamPeerTCP.STATUS_CONNECTED:
			pass
		_:
			_montrer(true)
			_finir()
			return
	_lire()
	_attente -= dt
	if _attente <= 0.0:
		_attente = RYTHME
		_dire_ou()


func _lire() -> void:
	var attend := _lien.get_available_bytes()
	if attend <= 0:
		return
	_recu.append_array(_lien.get_data(attend)[1])
	while true:
		var fin := _recu.find(10)
		if fin < 0:
			return
		var ligne := _recu.slice(0, fin).get_string_from_utf8()
		_recu = _recu.slice(fin + 1)
		var ordre = JSON.parse_string(ligne)
		if ordre is Dictionary:
			if ordre.has("montre"):
				_montrer(bool(ordre["montre"]))
			if ordre.has("aller"):
				_aller = ordre["aller"]


func _dire_ou() -> void:
	var camera := get_viewport().get_camera_3d()
	if camera == null:
		return
	var joueur := _joueur(camera)
	var pieds := joueur.global_position if joueur != camera else camera.global_position + Vector3.DOWN * OEIL
	var devant := -camera.global_basis.z
	# En regardant ses pieds ou le ciel, c'est le haut de la tête qui dit la direction.
	if Vector2(devant.x, devant.z).length() < 0.05:
		devant = camera.global_basis.y * -signf(devant.y)
	var cap := fposmod(rad_to_deg(atan2(devant.x, -devant.z)), 360.0)
	var dit := '{"x":%.2f,"y":%.2f,"z":%.2f,"cap":%.0f}\n' % [pieds.x, pieds.y, pieds.z, cap]
	if dit != _dit:
		_dit = dit
		_lien.put_data(dit.to_utf8_buffer())


func _joueur(camera: Camera3D) -> Node3D:
	if is_instance_valid(_designe) and _designe.is_inside_tree():
		return _designe
	var noeud: Node = camera
	while noeud:
		if noeud is CharacterBody3D:
			return noeud
		noeud = noeud.get_parent()
	return camera


## Calque montre le niveau, ou montre autre chose à sa place.
func _montrer(oui: bool) -> void:
	if oui != _cache:
		return
	_cache = not oui
	RenderingServer.render_loop_enabled = oui
	if _cache:
		_images_avant = Engine.max_fps
		_muet_avant = AudioServer.is_bus_mute(0)
		Engine.max_fps = RYTHME_CACHE
		AudioServer.set_bus_mute(0, true)
	else:
		Engine.max_fps = _images_avant
		AudioServer.set_bus_mute(0, _muet_avant)


func _physics_process(_dt: float) -> void:
	if _aller == null:
		return
	var camera := get_viewport().get_camera_3d()
	if camera == null:
		return  # le niveau se charge encore : la demande attend
	var ou := Vector3(_aller[0], _aller[1], _aller[2])
	_aller = null
	var joueur := _joueur(camera)
	if _pas_bati(joueur, ou):
		_ecrire("Cet endroit n'est pas encore bâti dans ce niveau.")
		return
	var pieds := _place_libre(joueur, ou)
	var vers := ou + Vector3.UP * 0.9
	if Vector2(ou.x - pieds.x, ou.z - pieds.z).length() < 0.3:
		vers = _la_plus_longue_vue(joueur, pieds + Vector3.UP * OEIL)
	if joueur.has_method("poser"):
		joueur.call("poser", pieds, vers)
	elif joueur == camera:
		joueur.global_position = pieds + Vector3.UP * OEIL
	else:
		joueur.global_position = pieds
		if joueur is CharacterBody3D:
			joueur.velocity = Vector3.ZERO
		joueur.reset_physics_interpolation()
	emmene.emit(pieds)


## Le niveau a des sols, puisque le joueur en a un sous les pieds, mais aucun autour de cet endroit.
func _pas_bati(joueur: Node3D, ou: Vector3) -> bool:
	if not _sol(joueur, joueur.global_position).is_finite():
		return false
	for rayon: float in [0.0, 1.2, 2.5]:
		for i in (1 if rayon == 0.0 else 16):
			if _sol(joueur, ou + Vector3(rayon, 0.0, 0.0).rotated(Vector3.UP, TAU * i / 16.0)).is_finite():
				return false
	return true


## Une phrase en haut de l'image, le temps de la lire.
func _ecrire(phrase: String) -> void:
	if is_instance_valid(_ecrit):
		_ecrit.queue_free()
	_ecrit = CanvasLayer.new()
	_ecrit.layer = 100
	add_child(_ecrit)
	var texte := Label.new()
	texte.text = phrase
	texte.label_settings = LabelSettings.new()
	texte.label_settings.font_size = 24
	texte.label_settings.outline_size = 10
	texte.label_settings.outline_color = Color(0.0, 0.0, 0.0, 0.8)
	texte.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	texte.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE, Control.PRESET_MODE_MINSIZE, 48)
	_ecrit.add_child(texte)
	get_tree().create_timer(5.0).timeout.connect(_ecrit.queue_free)


## Un sol où le joueur tient debout : à l'endroit demandé ou, si une chose le prend, à deux pas, d'où on
## la voit. À défaut, le sol le plus proche, même le dessus de cette chose.
func _place_libre(joueur: Node3D, ou: Vector3) -> Vector3:
	for bien: bool in [true, false]:
		for rayon: float in ([0.0, 1.8, 2.5, 1.2] if bien else [0.0, 0.8, 1.5, 2.5]):
			for i in (1 if rayon == 0.0 else 16):
				var p := ou + Vector3(rayon, 0.0, 0.0).rotated(Vector3.UP, TAU * i / 16.0)
				var sol := _sol(joueur, p)
				if not sol.is_finite() or not _tient(joueur, sol):
					continue
				if not bien or absf(sol.y - ou.y) < 0.5 and _voit(joueur, sol, ou):
					return sol
	return ou


## Le premier obstacle entre deux points, ou l'infini.
func _obstacle(joueur: Node3D, de: Vector3, a: Vector3) -> Vector3:
	var rayon := PhysicsRayQueryParameters3D.create(de, a)
	if joueur is CollisionObject3D:
		rayon.exclude = [joueur.get_rid()]
	var touche := joueur.get_world_3d().direct_space_state.intersect_ray(rayon)
	return touche["position"] if touche else Vector3.INF


func _sol(joueur: Node3D, p: Vector3) -> Vector3:
	return _obstacle(joueur, p + Vector3.UP * 1.2, p + Vector3.DOWN * 3.0)


## Debout ici, on voit cet endroit. La chose qui s'y trouve n'est pas un obstacle.
func _voit(joueur: Node3D, pieds: Vector3, ou: Vector3) -> bool:
	var but := ou + Vector3.UP * 0.9
	var arret := _obstacle(joueur, pieds + Vector3.UP * OEIL, but)
	return not arret.is_finite() or arret.distance_to(but) < 1.0


## Un point droit devant, là où la vue porte le plus loin : jamais le nez contre un mur.
func _la_plus_longue_vue(joueur: Node3D, oeil: Vector3) -> Vector3:
	const PORTEE := 45.0
	var mieux := Vector3.FORWARD
	var loin := 0.0
	for i in 24:
		var devant := Vector3.FORWARD.rotated(Vector3.UP, TAU * i / 24.0)
		var vue := 0.0
		for ecart: float in [-0.3, 0.0, 0.3]:
			var arret := _obstacle(joueur, oeil, oeil + devant.rotated(Vector3.UP, ecart) * PORTEE)
			vue += minf(oeil.distance_to(arret), PORTEE)
		if vue > loin + 0.5:
			loin = vue
			mieux = devant
	return oeil + mieux * 5.0


func _tient(joueur: Node3D, pieds: Vector3) -> bool:
	if not joueur is CollisionObject3D:
		return true
	for forme in joueur.find_children("*", "CollisionShape3D", false, false):
		var question := PhysicsShapeQueryParameters3D.new()
		question.shape = forme.shape
		question.transform = Transform3D(forme.transform.basis, pieds + Vector3.UP * 0.08 + forme.position)
		question.collision_mask = joueur.collision_mask
		question.exclude = [joueur.get_rid()]
		if joueur.get_world_3d().direct_space_state.intersect_shape(question, 1):
			return false
	return true
