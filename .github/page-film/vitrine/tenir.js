// Un objet en main : la poignée suit la main, la chaîne plie maillon par maillon, et le poids du bout balance.
// fleau() sert partout, à la fiche comme au combat ; seule change la main. Sur la fiche, les longueurs sont en cases du sac ; en combat, en mètres.
import { pendre, moins, plus, scal, unite, croix, droit } from './physique.js';
export const mul = (A, B) => [0, 3, 6].flatMap(i => [0, 1, 2].map(j => A[i] * B[j] + A[i + 1] * B[3 + j] + A[i + 2] * B[6 + j])), trans = A => [A[0], A[3], A[6], A[1], A[4], A[7], A[2], A[5], A[8]], fois = (A, v) => [0, 3, 6].map(i => A[i] * v[0] + A[i + 1] * v[1] + A[i + 2] * v[2]);
export const colonnes = (a, b, c) => [a[0], b[0], c[0], a[1], b[1], c[1], a[2], b[2], c[2]], autour = (v, t, q) => { const c = Math.cos(q), s = Math.sin(q), w = croix(t, v), k = scal(t, v) * (1 - c); return [0, 1, 2].map(i => v[i] * c + w[i] * s + t[i] * k); };
const mener = (v, a, b) => { const c = 1 + scal(a, b); if (c < 1e-3) return v; const s = plus(a, b), k = scal(s, v) / c, m = 2 * scal(a, v); return [0, 1, 2].map(i => v[i] - s[i] * k + b[i] * m); };      // tourne v comme il faut pour amener a sur b
const deQuat = ([x, y, z, w]) => [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w), 2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w), 2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)];

// Une chaîne et ce qui pend à son bout. À chaque pas, on sait où est chaque maillon : reperes[i] = { o, y, z }, l’endroit où il commence, vers où il va, et de quel côté il regarde. Le dernier repère est celui du poids.
// maillons, pas, masse, rayon : la chaîne ; bout : { masse, centre (de l’attache au centre de gravité), rayon } ; metres : combien de mètres fait l’unité de longueur choisie.
export function fleau({ maillons: n, pas, masse = .035, rayon, bout, metres = 1, plans = [], frein }) {
  const corps = pendre({ nombre: n, pas, masse, bout: { masse: bout.masse, centre: bout.centre, giration: bout.rayon * .62, rayon: bout.rayon }, gravite: 9.81 / metres, plans, rayon: rayon * .8, frein });
  const reperes = Array.from({ length: n + 1 }, () => ({ o: [0, 0, 0], y: [0, -1, 0], z: [0, 0, 1] })), mou = .3 * (.25 / metres) ** 2; let pret = false, vrille = 0, elan = 0;
  return {
    corps, reperes, rayon: bout.rayon, longueur: n * pas + bout.centre + bout.rayon, get bout() { return corps.centre; }, get vitesse() { return corps.vitesse; }, get touche() { return corps.touche; }, get vrille() { return vrille; },
    reposer() { pret = false; },
    // ancre : où la chaîne tient à la main ; sort : vers où elle en sort ; cote : de quel côté regarde son premier maillon. obstacles : les corps que rien ne doit traverser.
    avancer(dt, ancre, sort, cote, obstacles) {
      if (!pret) { corps.reposer(ancre, [0, -1, 0]); vrille = elan = 0; pret = true; }
      corps.avancer(dt, ancre, obstacles); const Q = corps.points, A = corps.attache, C = corps.centre, v = corps.vitesse, u = unite(moins(C, A));
      if (dt > 0) { const r = moins(C, ancre), tourne = (r[0] * v[2] - r[2] * v[0]) / (scal(r, r) + mou), k = Math.min(dt, .05); elan += (tourne * 5 - vrille * 7 - elan * .8) * k; vrille += elan * k; }      // il tourne aussi sur lui-même : la chaîne se vrille, puis le ramène
      let t0 = sort, h = cote;
      for (let i = 0; i < n; i++) { const a = Q[i], t = unite(moins(i === n - 1 ? A : Q[i + 1], a)), R = reperes[i]; h = droit(mener(h, t0, t), t); t0 = t; const h2 = autour(h, t, vrille * (i + 1) / (n + 1)); R.o = a.slice(); R.y = t; R.z = i % 2 ? croix(t, h2) : h2; }      // un maillon de face, un de profil
      const R = reperes[n]; R.o = A; R.y = u; R.z = autour(droit(mener(h, t0, u), u), u, vrille); return reperes;
    },
  };
}

// Sur la fiche. J : le modèle (encensoir.json) ; places : ses places (Float32Array, 9 nombres chacune). seul : la main du modèle s’en va, celle du personnage la remplace.
export function fleauDeFiche(J, places, { seul = true, maillons = J.en_main.maillons, plans = [], frein } = {}) {
  const M = J.en_main, l = J.liens[0], n = Math.min(maillons, l.nombre), P = J.groupes[l.de], B = J.groupes[l.vers], cache = new Set(seul ? M.cache : []), f = fleau({ maillons: n, pas: l.pas, rayon: l.rayon, bout: { masse: B.masse, centre: Math.hypot(...moins(B.centre, B.attache)), rayon: B.rayon }, metres: M.metres, plans, frein });
  const repos = Array.from({ length: n }, (_, i) => { const o = (l.place + i) * 9, r = trans(deQuat(places.subarray(o + 1, o + 5))); return { r, t: [...places.subarray(o + 5, o + 8)] }; }), u0 = unite(moins(B.centre, B.attache)), f0 = droit([0, 0, 1], u0), F0 = trans(colonnes(u0, f0, croix(u0, f0)));
  return Object.assign(Object.create(f), {
    // main : { r, t }, ce que la main fait de la poignée (de sa place dans le modèle à sa place maintenant)
    avancer(dt, main, morceaux, obstacles) {
      const R = f.avancer(dt, plus(fois(main.r, P.attache), main.t), unite(fois(main.r, M.vers)), fois(main.r, [0, 0, 1]), obstacles);
      for (let i = 0; i < n; i++) { const { o, y, z } = R[i], m = morceaux[l.premier + i]; m.r = mul(colonnes(y, croix(z, y), z), repos[i].r); m.t = moins(plus(o, moins(i === n - 1 ? R[n].o : R[i + 1].o, o), .5), fois(m.r, repos[i].t)); m.vu = true; }
      for (let i = n; i < l.nombre; i++) morceaux[l.premier + i].vu = false;
      const { o, y, z } = R[n], m = morceaux[l.vers]; m.r = mul(colonnes(y, z, croix(y, z)), F0); m.t = moins(o, fois(m.r, B.attache)); m.vu = true;
      J.groupes.forEach((G, i) => { if (i !== l.vers && !(i >= l.premier && i < l.premier + l.nombre)) { morceaux[i].r = main.r; morceaux[i].t = main.t; morceaux[i].vu = !cache.has(G.nom); } });
    },
  });
}

// La fumée d’un objet qu’on balance : chaque filet garde la trace de là où il est né, monte, et se défait. sources : des points du morceau qui fume.
export function trainee(sources, { nombre = 34, vie = 1.5, monte = .9, large = .12, bond = .09 } = {}) {
  const filets = sources.map(() => []); let T = 0;
  return (dt, m, vitesse) => {
    T += dt; const pas = vie / nombre, file = 1 / (1 + .16 * Math.hypot(...vitesse));      // plus il va vite, plus la même fumée s’étire
    return filets.map((f, k) => {
      for (const p of f) { const s = p.age * 2.1 + k * 2, a = Math.min(1, p.age * 1.6); p.age += dt; const q = Math.exp(-dt * 2.4); for (let i = 0; i < 3; i++) p.v[i] *= q; p.x[0] += (p.v[0] + .16 * a * Math.sin(s * 1.3 + T * 1.1 + p.x[1] * 2.2)) * dt; p.x[1] += (p.v[1] + monte * (.45 + .55 * a)) * dt; p.x[2] += (p.v[2] + .16 * a * Math.cos(s + T * .9 + p.x[1] * 1.7)) * dt; }
      const o = plus(fois(m.r, sources[k]), m.t), neuf = x => ({ x, v: vitesse.map(x => x * .22), age: 0, file });
      if (!f.length) f.push(neuf(o.slice()), neuf(o.slice()));                                 // le premier point suit la source ; le suivant est le dernier lâché
      else { const d = moins(o, f[1].x), l = Math.hypot(...d), n = Math.min(12, Math.floor(l / bond)); f[0] = neuf(o.slice()); if (n) for (let i = 1; i <= n; i++) { const q = neuf(plus(f[1].x, d, bond / l)); q.age = dt * (1 - i / (n + 1)); f.splice(1, 0, q); } else if (f[1].age > pas) f.splice(1, 0, neuf(o.slice())); }
      while (f.length > 2 && f.at(-1).age > vie) f.pop();
      return f.map(p => { const a = p.age / vie; return [...p.x, large * (.20 + .80 * a ** .6), Math.min(1, a * 9) * (1 - a) ** .8 * p.file]; });
    }).filter(f => f.length > 2);
  };
}

const MOULINET = { duree: 3, tours: 2, large: .60 };      // de combien, et combien de fois, la main tourne pour lancer le poids

// Sur la fiche, la dernière main tient l’objet pour nous : elle suit la souris. viser(x, y) : où elle doit aller ; lacher() : elle revient au milieu ; frapper() : un moulinet.
export function enMain(J, places) {
  const M = J.en_main, B = J.groupes[J.liens[0].vers], f = fleauDeFiche(J, places, { seul: false, plans: [{ n: [0, 0, 1], d: -2.35 }] }), haut = f.longueur + 1.75, y0 = haut / 2 - 1.05, but = [0, y0, 0], x = [0, y0, 0], v = [0, 0, 0]; let T = 0, coup = -1, tenu = false, penche = 0, leve = 0;
  const S = 3, fume = trainee(Array.from({ length: S }, (_, k) => { const q = k / S * 2 * Math.PI + .5, u = unite(moins(B.attache, B.centre)), a = droit([0, 0, 1], u), b = croix(u, a), c = plus(B.centre, u, .50); return [0, 1, 2].map(i => c[i] + .40 * (a[i] * Math.cos(q) + b[i] * Math.sin(q))); }));
  const api = {
    hauteur: haut, rayon: haut / 2 + .8, mur: 2.4, fumee: [], corps: f,
    viser(a, b) { tenu = true; but[0] = Math.max(-1.5, Math.min(1.5, a)); but[1] = Math.max(y0 - 1.3, Math.min(y0 + .25, b)); but[2] = (y0 - but[1]) * .55; },
    lacher() { tenu = false; but[0] = 0; but[1] = y0; but[2] = 0; }, frapper() { if (coup < 0) coup = 0; },
    avancer(dt, morceaux) {
      T += dt; const c = but.slice(); if (!tenu) { c[0] += .10 * Math.sin(T * .9); c[1] += .03 * Math.sin(T * 1.7); c[2] += .06 * Math.sin(T * .7 + 1); }
      if (coup >= 0) { coup += dt / MOULINET.duree; const q = Math.min(1, coup), a = 2 * Math.PI * MOULINET.tours * q, e = Math.min(1, q * 5) * Math.min(1, (1 - q) * 4) * MOULINET.large; c[0] += e * Math.sin(a); c[1] += e * .35; c[2] += e * Math.cos(a); if (coup > 1) coup = -1; }
      const k = coup >= 0 ? 260 : 120, m = Math.max(1, Math.ceil(dt * 240)); for (let i = 0; i < m; i++) for (let j = 0; j < 3; j++) { v[j] += (k * (c[j] - x[j]) - 2 * Math.sqrt(k) * v[j]) * dt / m; x[j] += v[j] * dt / m; }
      const e = 1 - Math.exp(-dt * 9), tire = f.corps.points[1], o = f.corps.points[0], d = unite(moins(tire, o)); penche += (Math.max(-.7, Math.min(.7, Math.atan2(d[0], -d[1]) * .45)) - penche) * e; leve += (Math.max(-.6, Math.min(.6, Math.atan2(d[2], -d[1]) * .45)) - leve) * e;      // le poignet cède un peu du côté où ça tire
      const a = Math.PI + penche, ca = Math.cos(a), sa = Math.sin(a), cb = Math.cos(leve), sb = Math.sin(leve), r = mul([1, 0, 0, 0, cb, sb, 0, -sb, cb], [ca, -sa, 0, sa, ca, 0, 0, 0, 1]); f.avancer(dt, { r, t: moins(x, fois(r, M.prise)) }, morceaux);
      api.fumee = fume(dt, morceaux[J.liens[0].vers], f.vitesse);
    },
  };
  return api;
}
