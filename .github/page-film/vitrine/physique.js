// Une petite physique pour ce qui pend : une chaîne ou une corde, et ce qu’elle porte au bout. Elle sert à la fiche d’un objet comme au combat.
// La chaîne ne s’étire pas : ses points restent à la même distance. À chaque pas, on cherche d’un coup les tensions qui le permettent toutes à la fois (une seule passe, du haut en bas),
// au lieu de corriger maillon après maillon : le fléau reste raide même avec un poids énorme au bout d’une chaîne légère.
// Ce qui pend au bout est une tige pesante : un centre de gravité, et deux masses de part et d’autre, à la distance qui lui donne la bonne inertie. Unités au choix, pourvu que la gravité suive.
const { hypot, max, min, exp } = Math;
export const moins = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]], plus = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k], scal = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const unite = a => { const l = hypot(...a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; }, croix = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const droit = (h, t) => { const k = scal(h, t), v = [h[0] - t[0] * k, h[1] - t[1] * k, h[2] - t[2] * k], l = hypot(...v); return l > 1e-4 ? [v[0] / l, v[1] / l, v[2] / l] : unite(croix(t, Math.abs(t[0]) < .8 ? [1, 0, 0] : [0, 0, 1])); };      // la part de h qui est de travers par rapport à t

// nombre : combien de maillons ; pas : la longueur de chacun ; masse : celle d’un maillon ; bout : { masse, centre (du point d’attache au centre de gravité), giration, rayon } ou rien pour une corde nue
// plans : [{ n, d }], le sol ou un mur (on reste où n · x > d) ; obstacles : [{ a, b, r }], des gélules (a = b pour une boule)
export function pendre({ nombre, pas, masse = .02, bout = null, gravite = 9.81, frein = .35, plans = [], rayon = 0, depart = [0, 0, 0], sens = [0, -1, 0] }) {
  const n = nombre, K = bout ? n + 2 : n + 1, p = [], v = [], w = new Float64Array(K), r = new Float64Array(K).fill(rayon);      // les points : 0 est tenu, 1 à n-1 sont les articulations ; au bout, soit le dernier point de la corde, soit les deux masses de la tige
  const g = bout ? max(bout.giration, 1e-3) : 0, al = bout ? (bout.centre - g) / (2 * g) : 0;                               // le point d’attache est sur la tige : (1 + al) · haut − al · bas
  const placer = (o, d) => { for (let i = 0; i < K; i++) { const l = bout && i >= n ? n * pas + bout.centre + (i === n ? -g : g) : i * pas; p[i] = plus(o, d, l); v[i] = [0, 0, 0]; } };
  placer(depart, sens); for (let i = 1; i < n; i++) w[i] = 1 / masse; w[0] = 0; if (bout) { w[n] = w[n + 1] = 2 / bout.masse; } else w[n] = 1 / masse;
  // chaque liaison : ses points, et leur part. La dernière d’avant la tige s’accroche au point d’attache.
  const L = []; for (let i = 0; i < n; i++) L.push(bout && i === n - 1 ? { a: [[n - 1, -1], [n, 1 + al], [n + 1, -al]], l: pas } : { a: [[i, -1], [i + 1, 1]], l: pas }); if (bout) L.push({ a: [[n, -1], [n + 1, 1]], l: 2 * g });
  const M = L.length, D = new Float64Array(M), S = new Float64Array(M), C = new Float64Array(M), X = new Float64Array(M), dir = Array.from({ length: M }, () => [0, 0, 0]);
  const attache = () => bout ? [0, 1, 2].map(k => (1 + al) * p[n][k] - al * p[n + 1][k]) : p[n].slice();

  function tendre() {      // une passe : le système des tensions n’a que trois diagonales, on le résout directement
    for (let j = 0; j < M; j++) { let x = 0, y = 0, z = 0; for (const [i, c] of L[j].a) { x += c * p[i][0]; y += c * p[i][1]; z += c * p[i][2]; } const l = hypot(x, y, z) || 1e-9; dir[j][0] = x / l; dir[j][1] = y / l; dir[j][2] = z / l; C[j] = l - L[j].l; }
    for (let j = 0; j < M; j++) { D[j] = 1e-9; for (const [i, c] of L[j].a) D[j] += w[i] * c * c; S[j] = 0; if (j) { const k = scal(dir[j], dir[j - 1]); for (const [i, c] of L[j].a) for (const [q, e] of L[j - 1].a) if (i === q) S[j] += w[i] * c * e * k; } }
    for (let j = 1; j < M; j++) { const m = S[j] / D[j - 1]; D[j] -= m * S[j]; C[j] -= m * C[j - 1]; }
    for (let j = M - 1; j >= 0; j--) X[j] = (C[j] - (j < M - 1 ? S[j + 1] * X[j + 1] : 0)) / D[j];
    for (let j = 0; j < M; j++) for (const [i, c] of L[j].a) { const k = w[i] * c * X[j]; p[i][0] -= dir[j][0] * k; p[i][1] -= dir[j][1] * k; p[i][2] -= dir[j][2] * k; }
  }
  function repousser(q, ray, obstacles, avant) {      // hors du sol et des corps ; rend vrai si ça touche. Ce qui frotte perd de sa vitesse.
    let touche = false; const frotter = (n0, k) => { const d = moins(q, avant), e = scal(d, n0); for (let a = 0; a < 3; a++) q[a] -= (d[a] - n0[a] * e) * k; touche = true; };
    for (const o of plans) { const l = scal(q, o.n) - o.d - ray; if (l < 0) { for (let a = 0; a < 3; a++) q[a] -= o.n[a] * l; frotter(o.n, .35); } }
    for (const o of obstacles) { const ab = moins(o.b, o.a), l2 = scal(ab, ab), t = l2 > 1e-9 ? min(1, max(0, scal(moins(q, o.a), ab) / l2)) : 0, d = moins(q, plus(o.a, ab, t)), l = hypot(...d); if (l < o.r + ray && l > 1e-6) { const m = [d[0] / l, d[1] / l, d[2] / l]; for (let a = 0; a < 3; a++) q[a] += m[a] * (o.r + ray - l); frotter(m, .20); } }
    return touche;
  }
  const api = {
    points: p, get attache() { return attache(); }, get centre() { return bout ? [0, 1, 2].map(k => (p[n][k] + p[n + 1][k]) / 2) : p[n].slice(); }, get vitesse() { return bout ? [0, 1, 2].map(k => (v[n][k] + v[n + 1][k]) / 2) : v[n].slice(); }, get touche() { return touche; },
    // ancre : où est la main maintenant. dt : le temps passé. Le mouvement de la main est réparti sur les petits pas.
    avancer(dt, ancre, obstacles = []) {
      if (!(dt > 0)) return; const m = max(2, min(24, Math.ceil(dt * 960))), h = dt / m, a0 = p[0].slice(), k = exp(-frein * h); touche = false;
      for (let s = 1; s <= m; s++) {
        const avant = p.map(q => q.slice()); for (let i = 1; i < K; i++) { v[i][1] -= gravite * h; for (let a = 0; a < 3; a++) { v[i][a] *= k; p[i][a] += v[i][a] * h; } }
        for (let a = 0; a < 3; a++) p[0][a] = a0[a] + (ancre[a] - a0[a]) * s / m;
        tendre(); tendre();
        if (plans.length || obstacles.length) {
          let t = false; for (let i = 1; i < (bout ? n : n + 1); i++) t = repousser(p[i], rayon, obstacles, avant[i]) || t;
          if (bout) { const c = api.centre, c0 = [0, 1, 2].map(a => (avant[n][a] + avant[n + 1][a]) / 2), d0 = c.slice(); if (repousser(c, bout.rayon, obstacles, c0)) { t = touche = true; const d = moins(c, d0); for (const i of [n, n + 1]) for (let a = 0; a < 3; a++) p[i][a] += d[a]; } }
          if (t) tendre();
        }
        for (let i = 1; i < K; i++) for (let a = 0; a < 3; a++) v[i][a] = (p[i][a] - avant[i][a]) / h;
        for (let i = 1; i < n - 1; i++) for (let a = 0; a < 3; a++) { const d = (v[i - 1][a] + v[i + 1][a]) / 2 - v[i][a]; v[i][a] += d * min(1, 9 * h); }      // les maillons frottent les uns sur les autres : la chaîne ne tremble pas
      }
    },
    reposer(o, d = sens) { placer(o, d); },
  };
  let touche = false; return api;
}
