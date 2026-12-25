// Ce qui est écrit sur la fiche de chaque objet. Les règles et les chiffres viennent de Theory crafting : s’ils changent là-bas, les changer ici.
// forme : ses cases dans le sac. film : on le voit en combat. le : comment on en parle (« Tourne-la »).
export const cartes = [
  {
    id: 'encensoir', nom: 'Encensoir à braise', le: 'le', sous: 'Rare · 5 cases · feu', forme: ['XX', 'XX', 'X.'], heros: '4 <small>s</small>', dit: 'entre deux charges', pose: 'Chaque charge pose <span class="brule">4 brûlures</span>',
    main: '<b>Un fléau</b> : 54 dégâts toutes les 3 s. Il balance au bout de sa chaîne, et rend 4 PV à chacun des tiens par coup.', contact: 'Chaque feu qu’il touche joue 45 % plus vite.', recit: 'La braise a passé trois mains. Aucune n’a lâché.',
    film: 'Ilo tient sa version légère. La chaîne et le poids suivent leur propre physique : c’est le brasier qui frappe, un instant après la main.',
  },
  {
    id: 'hache', nom: 'Hache du bourreau', le: 'la', sous: 'Rare · 8 cases · arme, lame, masse', forme: ['XXX', 'XXX', '.X.', '.X.'], heros: '118', dit: 'dégâts', suite: 'une charge toutes les <strong>3,6 s</strong>, soit 33 par seconde', pose: 'Chaque charge pose <span class="saigne">3 saignements</span>',
    main: '<b>On abat</b> : 118 dégâts toutes les 3,6 s. Un ennemi sous 40 % de sa vie prend moitié plus.', contact: 'Chaque lame ou masse qu’elle touche tombe plus fort : +20 dégâts.', recit: 'Le manche compte les têtes. Il a fallu le rallonger.',
    film: 'Ilo tient sa version légère, à la place de son épée. Le geste, la lumière et le sang viennent du laboratoire.',
  },
];
