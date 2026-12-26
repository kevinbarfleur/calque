class_name Partie
extends RefCounted
## Un combat, sans image : deux équipes se battent toutes seules, et la même graine donne toujours le même
## combat. Les distances sont en cases.

const PAS := 1.0 / 30.0
const TROP_LONG := 60.0
const COLONNES := 9
const RANGEES := 5
const TAILLE := 0.72

const SORTES := {
	"bouclier": {"vie": 430, "coup": 15, "attente": 1.1, "portee": 1.15, "vitesse": 1.2},
	"lame": {"vie": 215, "coup": 23, "attente": 0.75, "portee": 1.15, "vitesse": 2.2},
	"archer": {"vie": 145, "coup": 19, "attente": 1.0, "portee": 4.2, "vitesse": 1.3},
	"soigneur": {"vie": 180, "coup": 26, "attente": 1.15, "portee": 3.2, "vitesse": 1.3},
}

## Des équipes qui coûtent à peu près le même prix : la première moitié devant, le reste derrière.
const EQUIPES := {
	"Le mur": ["bouclier", "bouclier", "archer", "archer"],
	"Cinq archers": ["archer", "archer", "archer", "archer", "archer"],
	"Deux soigneurs": ["bouclier", "soigneur", "soigneur", "archer"],
	"Un de chaque": ["bouclier", "lame", "archer", "soigneur"],
	"Quatre lames": ["lame", "lame", "lame", "lame"],
	"La garde": ["bouclier", "lame", "lame", "archer"],
}
## Ceux qu'on montre : l'équipe de gauche, puis celle de droite.
const COMBATS := [["Le mur", "Cinq archers"], ["Deux soigneurs", "Un de chaque"], ["Quatre lames", "La garde"]]


class Unite:
	var sorte: String
	var equipe: int
	var ou: Vector2
	var vie: float
	var vie_entiere: float
	var coup: float
	var attente: float
	var entre_deux_coups: float
	var portee: float
	var vitesse: float

	func _init(laquelle: String, pour: int) -> void:
		sorte = laquelle
		equipe = pour
		var regles: Dictionary = SORTES[sorte]
		vie_entiere = regles["vie"]
		vie = vie_entiere
		coup = regles["coup"]
		entre_deux_coups = regles["attente"]
		portee = regles["portee"]
		vitesse = regles["vitesse"]

	func debout() -> bool:
		return vie > 0.0


var unites: Array[Unite] = []
var temps := 0.0
## L'équipe qui a gagné, 2 pour une égalité, -1 tant que ça se bat.
var gagnant := -1
## Les coups et les soins de la dernière avance, pour qui veut les montrer.
var coups: Array[Dictionary] = []
var _hasard := RandomNumberGenerator.new()
## La règle à l'essai : les archers visent le plus faible de ceux qu'ils peuvent toucher, pas le plus proche.
var _au_plus_faible: bool


func _init(gauche: String, droite: String, graine: int, au_plus_faible := true) -> void:
	_hasard.seed = hash([gauche, droite, graine])
	_au_plus_faible = au_plus_faible
	for equipe in 2:
		var sortes: Array = EQUIPES[[gauche, droite][equipe]]
		for i in sortes.size():
			var unite := Unite.new(sortes[i], equipe)
			# Les premiers devant, les autres derrière, répartis sur la hauteur.
			var devant := i < ceili(sortes.size() / 2.0)
			var rang := i if devant else i - ceili(sortes.size() / 2.0)
			var nombre := ceili(sortes.size() / 2.0) if devant else floori(sortes.size() / 2.0)
			var recul := 2.0 if devant else 0.8
			unite.ou = Vector2(recul if equipe == 0 else COLONNES - recul, RANGEES * (rang + 1.0) / (nombre + 1.0))
			unite.attente = _hasard.randf_range(0.1, 0.5)
			unites.append(unite)


## Un pas de combat. Les coups d'un même pas tombent ensemble : l'ordre des équipes ne change rien.
func avancer() -> void:
	coups.clear()
	if gagnant >= 0:
		return
	temps += PAS
	for unite in unites:
		if not unite.debout():
			continue
		unite.attente -= PAS
		var cible := _cible(unite)
		if cible == null:
			continue
		var vers := cible.ou - unite.ou
		if vers.length() > unite.portee:
			unite.ou += vers.normalized() * unite.vitesse * PAS
		elif unite.attente <= 0.0:
			unite.attente = unite.entre_deux_coups
			var fort := _hasard.randf() < 0.2
			var valeur := unite.coup * _hasard.randf_range(0.7, 1.3) * (2.0 if fort else 1.0)
			coups.append({"de": unite, "vers": cible, "valeur": valeur, "fort": fort, "soin": cible.equipe == unite.equipe})
	_ecarter()
	for coup in coups:
		var cible: Unite = coup["vers"]
		var vie: float = cible.vie + (coup["valeur"] if coup["soin"] else -coup["valeur"])
		cible.vie = clampf(vie, 0.0, cible.vie_entiere)
	var restent := [0, 0]
	for unite in unites:
		restent[unite.equipe] += int(unite.debout())
	if restent[0] == 0 or restent[1] == 0 or temps >= TROP_LONG:
		gagnant = 2 if (restent[0] == 0) == (restent[1] == 0) else (0 if restent[1] == 0 else 1)


## L'ennemi le plus proche. Un archer préfère le plus faible de ceux qu'il peut toucher, un soigneur l'allié le
## plus mal en point.
func _cible(unite: Unite) -> Unite:
	var mieux: Unite = null
	var note := INF
	var faible: Unite = null
	var blesse: Unite = null
	for autre in unites:
		if not autre.debout() or autre == unite:
			continue
		if autre.equipe == unite.equipe:
			if autre.vie < autre.vie_entiere * 0.95 and (blesse == null or autre.vie / autre.vie_entiere < blesse.vie / blesse.vie_entiere):
				blesse = autre
			continue
		var loin := unite.ou.distance_to(autre.ou)
		if loin < note:
			note = loin
			mieux = autre
		if loin <= unite.portee and (faible == null or autre.vie < faible.vie):
			faible = autre
	if unite.sorte == "soigneur" and blesse != null:
		return blesse
	return faible if unite.sorte == "archer" and _au_plus_faible and faible != null else mieux


## Deux unités ne se tiennent jamais au même endroit, et personne ne sort du plateau.
func _ecarter() -> void:
	for i in unites.size():
		for j in range(i + 1, unites.size()):
			var a := unites[i]
			var b := unites[j]
			var ecart := b.ou - a.ou
			if a.debout() and b.debout() and ecart.length() < TAILLE:
				var pousse := (ecart.normalized() if ecart.length() > 0.001 else Vector2.DOWN) * (TAILLE - ecart.length()) / 2.0
				a.ou -= pousse
				b.ou += pousse
	for unite in unites:
		unite.ou = unite.ou.clamp(Vector2.ONE * 0.4, Vector2(COLONNES, RANGEES) - Vector2.ONE * 0.4)


## Deux équipes l'une contre l'autre, beaucoup de fois : qui gagne, et en combien de temps.
static func beaucoup(une: String, autre: String, fois: int, au_plus_faible: bool) -> Dictionary:
	var gagnes := [0, 0, 0]
	var secondes: Array[float] = []
	for graine in range(1, fois + 1):
		# Une fois sur deux, elles changent de côté.
		var inverse := graine % 2 == 0
		var partie := Partie.new(autre, une, graine, au_plus_faible) if inverse else Partie.new(une, autre, graine, au_plus_faible)
		while partie.gagnant < 0:
			partie.avancer()
		gagnes[1 - partie.gagnant if inverse and partie.gagnant < 2 else partie.gagnant] += 1
		secondes.append(partie.temps)
	secondes.sort()
	return {"une": une, "autre": autre, "regle": "après" if au_plus_faible else "avant", "gagnes": gagnes,
		"secondes": [secondes[fois / 10], secondes[fois / 2], secondes[fois * 9 / 10]].map(func(s: float) -> float: return snappedf(s, 0.1))}


## Un combat pas à pas : la place de chacun cinq fois par seconde, en centièmes de case, et chaque coup avec le
## pas où il tombe, celui qui le donne, celui qui le reçoit et sa force. Négative, elle soigne.
static func raconter(gauche: String, droite: String, graine: int, au_plus_faible: bool) -> Dictionary:
	var partie := Partie.new(gauche, droite, graine, au_plus_faible)
	var places: Array[Array] = []
	var donnes: Array[Array] = []
	var pas := 0
	while partie.gagnant < 0:
		if pas % 6 == 0:
			var la: Array[int] = []
			for unite in partie.unites:
				la.append_array([roundi(unite.ou.x * 100.0), roundi(unite.ou.y * 100.0)])
			places.append(la)
		partie.avancer()
		pas += 1
		for coup in partie.coups:
			var force: float = snappedf(coup["valeur"], 0.01)
			donnes.append([pas, partie.unites.find(coup["de"]), partie.unites.find(coup["vers"]), -force if coup["soin"] else force])
	return {"regle": "après" if au_plus_faible else "avant", "gauche": gauche, "droite": droite, "graine": graine,
		"unites": partie.unites.map(func(unite: Unite) -> String: return unite.sorte), "a_droite": EQUIPES[gauche].size(),
		"gagnant": partie.gagnant, "pas": pas, "places": places, "coups": donnes}
