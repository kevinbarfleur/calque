extends Node3D
# Un sol, des colonnes et une caméra qui tourne : de quoi voir si le niveau vit, et s'il entend le clavier.

var camera := Camera3D.new()
var texte := Label.new()
var touches := 0


func _ready() -> void:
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
	for i in 8:
		var angle := TAU * i / 8.0
		_boite(Vector3(cos(angle) * 6, 1.5, sin(angle) * 6), Vector3(1, 3, 1), Color.from_hsv(i / 8.0, 0.5, 0.8))
	camera.position = Vector3(0, 5, 14)
	add_child(camera)
	camera.look_at(Vector3(0, 1, 0))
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
	add_child(boite)


func _process(delta: float) -> void:
	rotate_y(delta * 0.4)
	texte.text = "Niveau d'essai, %s\n%d touches" % [" ".join(OS.get_cmdline_user_args()), touches]


func _unhandled_key_input(evenement: InputEvent) -> void:
	if evenement.is_pressed():
		touches += 1
