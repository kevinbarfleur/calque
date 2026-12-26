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
	"bouclier": {"vie": 460, "coup": 15, "attente": 1.1, "portee": 1.15, "vitesse": 1.2},
	"lame": {"vie": 230, "coup": 25, "attente": 0.75, "portee": 1.15, "vitesse": 2.3},
	"archer": {"vie": 140, "coup": 19, "attente": 1.0, "portee": 4.2, "vitesse": 1.3},
	"soigneur": {"vie": 160, "coup": 17, "attente": 1.15, "portee": 3.2, "vitesse": 1.3},
}

## Pour chaque combat, l'équipe de gauche puis celle de droite : la première moitié devant, le reste derrière.
const COMBATS := [
	{"nom": "Le mur et les archers", "equipes": [["bouclier", "bouclier", "archer", "archer"], ["archer", "archer", "archer", "archer", "archer", "archer"]]},
	{"nom": "Deux soigneurs", "equipes": [["bouclier", "soigneur", "soigneur", "archer"], ["bouclier", "lame", "archer", "soigneur"]]},
	{"nom": "Quatre lames", "equipes": [["lame", "lame", "lame", "lame"], ["bouclier", "lame", "archer", "archer"]]},
]


class Unite:
	var sorte: String
	var equipe: int
	var ou: Vector2
	var vie: float
	var attente: float

	func regle(quoi: String) -> float:
		return SORTES[sorte][quoi]

	func debout() -> bool:
		return vie > 0.0


var unites: Array[Unite] = []
var temps := 0.0
## L'équipe qui a gagné, 2 pour une égalité, -1 tant que ça se bat.
var gagnant := -1
## Les coups et les soins de la dernière avance, pour qui veut les montrer.
var coups: Array[Dictionary] = []
var _hasard := RandomNumberGenerator.new()


func _init(combat: int, graine: int) -> void:
	_hasard.seed = hash([combat, graine])
	for equipe in 2:
		var sortes: Array = COMBATS[combat]["equipes"][equipe]
		for i in sortes.size():
			var unite := Unite.new()
			unite.sorte = sortes[i]
			unite.equipe = equipe
			# Les premiers devant, les autres derrière, répartis sur la hauteur.
			var devant := i < ceili(sortes.size() / 2.0)
			var rang := i if devant else i - ceili(sortes.size() / 2.0)
			var nombre := ceili(sortes.size() / 2.0) if devant else floori(sortes.size() / 2.0)
			var recul := 2.0 if devant else 0.8
			unite.ou = Vector2(recul if equipe == 0 else COLONNES - recul, RANGEES * (rang + 1.0) / (nombre + 1.0))
			unite.vie = unite.regle("vie")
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
		if vers.length() > unite.regle("portee"):
			unite.ou += vers.normalized() * unite.regle("vitesse") * PAS
		elif unite.attente <= 0.0:
			unite.attente = unite.regle("attente")
			var fort := _hasard.randf() < 0.12
			var valeur := unite.regle("coup") * _hasard.randf_range(0.85, 1.15) * (2.0 if fort else 1.0)
			coups.append({"de": unite, "vers": cible, "valeur": valeur, "fort": fort, "soin": cible.equipe == unite.equipe})
	_ecarter()
	for coup in coups:
		var cible: Unite = coup["vers"]
		var vie: float = cible.vie + (coup["valeur"] if coup["soin"] else -coup["valeur"])
		cible.vie = clampf(vie, 0.0, cible.regle("vie"))
	var restent := [0, 0]
	for unite in unites:
		restent[unite.equipe] += int(unite.debout())
	if restent[0] == 0 or restent[1] == 0 or temps >= TROP_LONG:
		gagnant = 2 if (restent[0] == 0) == (restent[1] == 0) else (0 if restent[1] == 0 else 1)


## L'ennemi le plus proche. Un soigneur préfère l'allié le plus mal en point.
func _cible(unite: Unite) -> Unite:
	var mieux: Unite = null
	var note := INF
	for autre in unites:
		if not autre.debout() or autre == unite or autre.equipe == unite.equipe:
			continue
		if unite.ou.distance_to(autre.ou) < note:
			note = unite.ou.distance_to(autre.ou)
			mieux = autre
	if unite.sorte == "soigneur":
		note = 0.95
		for autre in unites:
			if autre.debout() and autre != unite and autre.equipe == unite.equipe and autre.vie / autre.regle("vie") < note:
				note = autre.vie / autre.regle("vie")
				mieux = autre
	return mieux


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


## Combien de fois chaque équipe gagne, et ce qu'il reste au gagnant, sur beaucoup de combats.
static func beaucoup(combat: int, fois: int) -> Dictionary:
	var bilan := {"nom": COMBATS[combat]["nom"], "gagnes": [0, 0, 0], "secondes": [], "restent": []}
	for graine in range(1, fois + 1):
		var partie := Partie.new(combat, graine)
		while partie.gagnant < 0:
			partie.avancer()
		bilan["gagnes"][partie.gagnant] += 1
		bilan["secondes"].append(snappedf(partie.temps, 0.1))
		bilan["restent"].append(partie.unites.filter(func(u: Unite) -> bool: return u.debout()).size())
	return bilan
