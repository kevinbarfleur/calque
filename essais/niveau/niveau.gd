extends Node3D
# Un sol, des colonnes, une estrade, et un joueur qui tourne la tête : de quoi voir si le niveau vit, s'il
# entend le clavier, et si Calque sait où est le joueur.

var joueur := CharacterBody3D.new()
var camera := Camera3D.new()
var texte := Label.new()
var touches := 0


func _ready() -> void:
	# Un vrai jeu peut ouvrir un deuxième programme. Depuis la 4.8, Godot demande qu'il sorte du « job » de Calque.
	if OS.has_feature("windows"):
		var programme := OS.execute_with_pipe("cmd.exe", ["/c", "exit"])
		print("deuxième programme : ", "ouvert" if programme.has("pid") else "refusé")
	var monde := WorldEnvironment.new()
	monde.environment = Environment.new()
	monde.environment.background_mode = Environment.BG_COLOR
	monde.environment.background_color = Color(0.25, 0.42, 0.5)
	monde.environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	monde.environment.ambient_light_color = Color(0.7, 0.75, 0.8)
	add_child(monde)
	var soleil := DirectionalLight3D.new()
	soleil.rotation_degrees = Vector3(-50, 30, 0)
	add_child(soleil)
	_boite(Vector3(0, -0.5, 0), Vector3(30, 1, 30), Color(0.45, 0.55, 0.35))
	_boite(Vector3(10, 1.5, -10), Vector3(8, 3, 8), Color(0.5, 0.42, 0.35))
	for i in 8:
		var angle := TAU * i / 8.0
		_boite(Vector3(cos(angle) * 6, 1.5, sin(angle) * 6), Vector3(1, 3, 1), Color.from_hsv(i / 8.0, 0.5, 0.8))
	var forme := CollisionShape3D.new()
	forme.shape = CapsuleShape3D.new()
	forme.shape.radius = 0.34
	forme.shape.height = 1.74
	forme.position.y = 0.88
	joueur.add_child(forme)
	joueur.position = Vector3(0, 0, 11)
	camera.position.y = 1.62
	joueur.add_child(camera)
	add_child(joueur)
	texte.position = Vector2(20, 16)
	texte.add_theme_font_size_override("font_size", 28)
	add_child(texte)


func _boite(place: Vector3, taille: Vector3, couleur: Color) -> void:
	var boite := MeshInstance3D.new()
	boite.mesh = BoxMesh.new()
	boite.mesh.size = taille
	var matiere := StandardMaterial3D.new()
	matiere.albedo_color = couleur
	boite.material_override = matiere
	boite.position = place
	boite.create_trimesh_collision()
	add_child(boite)


func _process(_delta: float) -> void:
	camera.rotation.y = sin(Time.get_ticks_msec() / 1500.0) * 0.8
	texte.text = "Niveau d'essai, %s\n%d touches" % [" ".join(OS.get_cmdline_user_args()), touches]


func _unhandled_key_input(evenement: InputEvent) -> void:
	if evenement.is_pressed():
		touches += 1
