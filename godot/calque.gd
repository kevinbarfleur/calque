extends Node
## Le lien entre un jeu et Calque, l'application où l'on essaie ce que les agents livrent.
##
## Calque lance le jeu avec « -- --calque <port> ». Ce script s'y connecte. Quand Calque montre autre
## chose, ou que sa fenêtre est réduite, le jeu se tait et ne dessine plus. Lancé sans Calque, il ne fait
## rien.
##
## Pour s'en servir, l'ajouter aux chargements automatiques du projet, sous le nom « Calque ». Ensuite,
## selon le jeu :
##
## - On s'y promène, en 3D ou en 2D : rien à écrire. Calque montre le joueur sur la carte. Quand on
##   choisit un endroit de la carte, le script y emmène le joueur.
## - Il n'y a pas de joueur à suivre (un auto-battler, des cartes, un menu) : dire où on en est, chaque
##   fois que ça change, avec « Calque.dire("combat 2, graine 42, vague 3") ». La note laissée dans Calque
##   répète ces mots : de quoi retrouver ce qui était à l'écran. Un jeu où l'on se promène peut le faire
##   aussi.
##
## Le joueur est trouvé tout seul : c'est le CharacterBody3D ou le CharacterBody2D qui porte la caméra, ses
## pieds à l'origine. Pour désigner un autre nœud : « Calque.suivre(noeud) ». S'il a une méthode
## « poser », elle sert à le déplacer : « poser(pieds: Vector3, vers: Vector3) » en 3D, pour qu'il arrive
## face à la chose demandée, ou là où la vue porte le plus loin ; « poser(ou: Vector2) » en 2D.
##
## Un niveau peut n'être qu'un morceau de la carte : vers un endroit sans sol, le joueur ne part pas, et
## le niveau l'écrit à l'écran.
##
## En 3D, les positions sont en mètres, dans les axes du niveau : x vers l'est, y vers le haut, z vers le
## sud. Un cap se lit comme sur une boussole : 0 au nord (-z), 90 à l'est. En 2D, ce sont les x et y du jeu.

## Le joueur vient d'être emmené quelque part par Calque : un Vector3, ou un Vector2 en 2D.
signal emmene(ou)
## On voit le jeu dans Calque, ou on ne le voit plus : l'occasion de se mettre en pause.
signal montre(oui: bool)

const RYTHME := 0.1
const OEIL := 1.62
## Combien de fois par seconde le jeu vit quand Calque ne le montre pas. Il ne dessine plus rien, mais
## reste assez vif pour reparaître tout de suite.
const RYTHME_CACHE := 30

var _lien := StreamPeerTCP.new()
var _recu := PackedByteArray()
var _designe: Node
var _mots := ""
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


## Dit où on en est, dans les mots du jeu.
func dire(mots: String) -> void:
	_mots = mots


## Désigne le joueur, un Node3D ou un Node2D, quand il ne porte pas la caméra.
func suivre(noeud: Node) -> void:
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
	var dit := PackedStringArray()
	var joueur := _joueur()
	if joueur is Node3D:
		var camera := get_viewport().get_camera_3d()
		var pieds: Vector3 = joueur.global_position
		var devant: Vector3 = -joueur.global_basis.z
		if camera:
			if joueur == camera:
				pieds += Vector3.DOWN * OEIL
			devant = -camera.global_basis.z
			# En regardant ses pieds ou le ciel, c'est le haut de la tête qui dit la direction.
			if Vector2(devant.x, devant.z).length() < 0.05:
				devant = camera.global_basis.y * -signf(devant.y)
		var cap := fposmod(rad_to_deg(atan2(devant.x, -devant.z)), 360.0)
		dit.append('"x":%.2f,"y":%.2f,"z":%.2f,"cap":%.0f' % [pieds.x, pieds.y, pieds.z, cap])
	elif joueur is Node2D:
		dit.append('"x":%.2f,"y":%.2f' % [joueur.global_position.x, joueur.global_position.y])
	if _mots or '"ici"' in _dit:
		dit.append('"ici":' + JSON.stringify(_mots))
	var ligne := "{%s}\n" % ",".join(dit)
	if dit and ligne != _dit:
		_dit = ligne
		_lien.put_data(ligne.to_utf8_buffer())


## Le joueur, ou rien : le jeu se charge encore, ou il n'a personne à suivre.
func _joueur() -> Node:
	if is_instance_valid(_designe) and _designe.is_inside_tree():
		return _designe
	var camera: Node = get_viewport().get_camera_3d()
	if camera == null:
		camera = get_viewport().get_camera_2d()
	var noeud := camera
	while noeud:
		if noeud is CharacterBody3D or noeud is CharacterBody2D:
			return noeud
		noeud = noeud.get_parent()
	# En 3D, la caméra est au moins un regard. En 2D, elle ne montre souvent que le plateau.
	return camera as Camera3D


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
	montre.emit(oui)


func _physics_process(_dt: float) -> void:
	if _aller == null:
		return
	var joueur := _joueur()
	if joueur == null:
		return  # le jeu se charge encore : la demande attend
	# La carte compte comme en 3D : la hauteur est au milieu.
	var ou := Vector3(_aller[0], _aller[1], _aller[2])
	_aller = null
	if joueur is Node2D:
		_emmener_2d(joueur, Vector2(ou.x, ou.z))
	else:
		_emmener(joueur, ou)


func _emmener(joueur: Node3D, ou: Vector3) -> void:
	var pieds := _place_libre(joueur, ou)
	if not pieds.is_finite():
		# Le niveau a des sols, puisqu'il y en a un sous le joueur, même loin : là-bas, il tomberait.
		var ici := joueur.global_position
		if _obstacle(joueur, ici + Vector3.UP, ici + Vector3.DOWN * 500.0).is_finite():
			_ecrire("Cet endroit n'est pas encore bâti dans ce niveau.")
			return
		pieds = ou
	var vers := ou + Vector3.UP * 0.9
	if Vector2(ou.x - pieds.x, ou.z - pieds.z).length() < 0.3:
		vers = _la_plus_longue_vue(joueur, pieds + Vector3.UP * OEIL)
	if joueur.has_method("poser"):
		joueur.call("poser", pieds, vers)
	elif joueur is Camera3D:
		joueur.global_position = pieds + Vector3.UP * OEIL
	else:
		joueur.global_position = pieds
		if joueur is CharacterBody3D:
			joueur.velocity = Vector3.ZERO
		joueur.reset_physics_interpolation()
	emmene.emit(pieds)


func _emmener_2d(joueur: Node2D, ou: Vector2) -> void:
	var la := _place_libre_2d(joueur, ou)
	if not la.is_finite():
		_ecrire("Il n'y a pas de place libre à cet endroit.")
		return
	if joueur.has_method("poser"):
		joueur.call("poser", la)
	else:
		joueur.global_position = la
		if joueur is CharacterBody2D:
			joueur.velocity = Vector2.ZERO
		joueur.reset_physics_interpolation()
	var camera := get_viewport().get_camera_2d()
	if camera:
		camera.reset_smoothing()
	emmene.emit(la)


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
## la voit. À défaut, le sol le plus proche, même le dessus de cette chose. Sans aucun sol, l'infini.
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
	return Vector3.INF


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


## L'endroit demandé ou, si un mur ou une chose le prend, le plus proche autour. Sans place, l'infini.
func _place_libre_2d(joueur: Node2D, ou: Vector2) -> Vector2:
	var formes := joueur.find_children("*", "CollisionShape2D", false, false) if joueur is CollisionObject2D else []
	var pas := 0.0
	for forme: CollisionShape2D in formes:
		pas = maxf(pas, forme.shape.get_rect().size.length() * 0.6)
	for tour in 6:
		for i in (1 if tour == 0 else 16):
			var p := ou + Vector2.RIGHT.rotated(TAU * i / 16.0) * pas * tour
			if formes.all(func(forme: CollisionShape2D) -> bool: return _tient_2d(joueur, forme, p)):
				return p
	return Vector2.INF


func _tient_2d(joueur: CollisionObject2D, forme: CollisionShape2D, la: Vector2) -> bool:
	var question := PhysicsShapeQueryParameters2D.new()
	question.shape = forme.shape
	question.transform = Transform2D(forme.global_rotation, forme.global_position - joueur.global_position + la)
	question.collision_mask = joueur.collision_mask
	question.exclude = [joueur.get_rid()]
	return joueur.get_world_2d().direct_space_state.intersect_shape(question, 1).is_empty()
