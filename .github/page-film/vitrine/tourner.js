// Fait tourner un objet du sac. C’est la sculpture qui a servi au dessin, avec la même peinture : ici, la couleur de chaque coup de pinceau
// se recalcule à chaque image, selon la lumière, et le trait d’encre se retrace par-dessus. Pas de bibliothèque : du WebGL 2 tout simple.
//   const t = await tourner(canvas, { reglages, forme, images }) ; t.vers({ tour, bascule, zoom }) ; t.face() ; t.fermer()
// reglages : hache.json. forme : hache.bin (ArrayBuffer). images : les trois ou quatre planches de peinture, dans l’ordre (Blob ou image).
// options.pret() : l’objet est là, la page peut le montrer. options.perdu() : il n’y est plus, elle remontre le dessin.
// Un objet est fait de morceaux qui peuvent bouger. t.prendre(tenue) le met en main : la tenue (tenir.js) place les morceaux à chaque image. t.prendre(null) le repose.
// t.dormir(true) : on ne le voit plus, il ne se redessine plus.

const COMMUN = `#version 300 es
precision highp float; precision highp int; precision highp sampler2D; precision highp sampler2DShadow;
const vec3 CLE = vec3(-.4429, .5492, .7087), CONTRE = vec3(.7909, -.5712, .2197), ENCRE = vec3(.2092, .0245, .0165);`;

// Chaque pièce est centrée sur elle-même ; « os » dit où elle va : trois lignes pour la place, une pour ses réglages (ton, taille, parité, visible).
const FORME = `${COMMUN}
layout(location=0) in vec4 p; layout(location=1) in vec4 n; layout(location=2) in vec2 uv; layout(location=3) in vec4 x;
uniform mat4 vue; uniform mat3 R; uniform float echelle; uniform sampler2D os;
out vec3 lieu, normale; out vec2 coin; out float epais; out mat3 tourne; flat out vec4 quoi;
mat4 place(int i) { ivec2 c = ivec2((i & 255) * 4, i >> 8); return mat4(texelFetch(os, c, 0), texelFetch(os, c + ivec2(1, 0), 0), texelFetch(os, c + ivec2(2, 0), 0), texelFetch(os, c + ivec2(3, 0), 0)); }
void main() {
  int i = int(p.w * 32767. + .5); mat4 m = place(i); vec4 r = m[3]; if (x.w > 0.) m += (place(i + 1) - m) * x.w;
  vec4 q = vec4(p.xyz * echelle, 1.); lieu = R * vec3(dot(m[0], q), dot(m[1], q), dot(m[2], q)); tourne = R * transpose(mat3(m[0].xyz, m[1].xyz, m[2].xyz)) / r.y; normale = tourne * n.xyz;
  coin = uv; epais = x.y * 1.5; quoi = vec4(floor(x.x * 255. + .5), floor(x.z * 255. + .5), r.z, r.x); gl_Position = r.w > .5 ? vue * vec4(lieu, 1.) : vec4(0., 0., 2., 1.);
}`;

// La peinture : les mêmes calculs que atelier/peindre.py (Toile.tons), un pour chaque point de l’écran. BRAISE : l’objet a une quatrième planche, pour le feu et les mélanges en plus.
const PEINTURE = braise => `${COMMUN}
${braise ? '#define BRAISE' : ''}
in vec3 lieu, normale; in vec2 coin; in float epais; in mat3 tourne; flat in vec4 quoi;
uniform sampler2D un, deux, trois, quatre, rampes, pieces; uniform sampler2DShadow ombre; uniform mat4 soleil; uniform float loin, feu, rangFeu;
layout(location=0) out vec4 couleur; layout(location=1) out vec4 mesure;
vec3 rampe(float r, float t) { float x = clamp(t, 0., 1.) * 255., i = min(floor(x), 254.); return mix(texelFetch(rampes, ivec2(i, r), 0).rgb, texelFetch(rampes, ivec2(i + 1., r), 0).rgb, x - i); }
float carre(float x) { return x * x; }
float eclaire(vec3 q, vec3 n, vec2 bouge) {
  vec4 s = soleil * vec4(q + n * .022, 1.); vec3 c = s.xyz * .5 + .5; c.z -= .0012; c.xy += bouge; float r = 0.;
  for (int i = 0; i < 14; i++) { float a = float(i) * 2.39996, d = sqrt((float(i) + .5) / 14.) * .0085; r += textureLod(ombre, vec3(c.xy + d * vec2(cos(a), sin(a)), c.z), 0.); }
  return r / 14.;
}
void main() {
  vec4 a = texture(un, coin), b = texture(deux, coin), c = texture(trois, coin); int piece = int(quoi.x) - 1; float envers = quoi.y > 3.5 ? -1. : 1.;
  vec3 g = normalize(normale), v = normalize(vec3(0., 0., loin) - lieu), n = normalize(tourne * (a.rgb * 2. - 1.)) * envers; n = normalize(n - v * min(0., dot(n, v) - .03));
  vec4 A = texelFetch(pieces, ivec2(piece, 0), 0), B = texelFetch(pieces, ivec2(piece, 1), 0), C = texelFetch(pieces, ivec2(piece, 2), 0);     // (poli, lustre, contraste, brûle), (rampe, rampe 2, a, b), (rampe 3, a, b)
  float ton = b.r * 1.6 - .5 + quoi.w, ciel = b.g, poli = A.x, devant = max(dot(n, v), 0.);
  float cle = clamp(max(dot(n, CLE), 0.) * eclaire(lieu, g, (vec2(c.g, b.r) - .5) * .010) + .06 * ciel, 0., 1.25);
  vec3 r = 2. * dot(n, v) * n - v; float s = dot(r, CLE), k = dot(r, CONTRE), y = -r.y;
  float m = .04 + .46 * pow(cle, 1.25) + .20 * ciel * ciel + A.y * exp(-(1. - clamp(s, -1., 1.)) / .07) * ciel * clamp(cle * 1.5, 0., 1.);
  if (poli > 0.) {
    float f = .10 + .5 * carre(1. - poli), q = .30 - .10 * y + .62 * exp(-(1. - s) / f) + .22 * exp(-(1. - s) / (f * 5.)) + .30 * exp(-(1. - k) / (f * .9));
    q += -.17 * exp(-carre((y - .22) / .16)) * (1. - exp(-(1. - s) / .5)) + .07 * exp(-carre((y - .62) / .22));
    m = m * (1. - poli * .8) + poli * .8 * q * (.30 + .70 * pow(ciel, 1.1)) * (.62 + .38 * clamp(cle * 1.4, 0., 1.));
  } else m *= .35 + .65 * pow(ciel, .8);
  m += .42 * carre(max(dot(n, CONTRE), 0.)) * pow(1. - devant, 1.2) * ciel + ton; m = A.w > .5 ? ton + (feu - 1.) * .35 : .5 + (m - .5) * A.z;
  vec3 o = rampe(B.x, m); if (B.y >= 0.) o = mix(o, rampe(B.y, B.z + B.w * m), b.b); if (C.x >= 0.) o = mix(o, rampe(C.x, C.y + C.z * m), c.b);
#ifdef BRAISE
  vec4 d = texture(quatre, coin), D = texelFetch(pieces, ivec2(piece, 3), 0), F = texelFetch(pieces, ivec2(piece, 4), 0);
  if (D.x >= 0.) o = mix(o, rampe(D.x, D.y + D.z * m), d.g); if (F.x >= 0.) o = mix(o, rampe(F.x, F.y + F.z * m), d.b);
  float l = clamp(d.r * feu, 0., 1.); if (A.w < .5 && l > .004) o = mix(o, rampe(rangFeu, .16 + .52 * l + .42 * m), pow(l, .8) * .92);
#endif
  o.yz += (c.g - .5) * vec2(.010, .034);
  o = mix(o, ENCRE + (o - ENCRE) * vec3(.035, .16, .16), c.r);
  couleur = vec4(o, epais * (1. - .45 * dot(g.xy, CLE.xy) / .7057)); mesure = vec4(quoi.x + quoi.y / 8. + quoi.z / 16., -lieu.z, g.xy);
}`;

const PLEIN = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4. - 1., 0., 1.); }`;

// Où passe le trait : le contour, le bord de chaque pièce, ce qui passe devant autre chose, les arêtes vives. Rend (décalage, demi-largeur, trouvé).
const BORDS = `${COMMUN}
uniform sampler2D couleur, mesure; uniform float parCase, loin; out vec4 g;
void main() {
  ivec2 P = ivec2(gl_FragCoord.xy), T = textureSize(mesure, 0) - 1; vec4 a = texelFetch(mesure, P, 0); float w = 0.; g = vec4(0.);
  if (a.x < .5) return;
  float px = (loin + a.y) / (loin * parCase); vec3 na = vec3(a.zw, sqrt(max(0., 1. - dot(a.zw, a.zw)))); vec2 pa = abs(a.zw) / max(na.z, .15);
  for (int i = 0; i < 4; i++) {
    ivec2 o = i == 0 ? ivec2(1, 0) : i == 1 ? ivec2(-1, 0) : i == 2 ? ivec2(0, 1) : ivec2(0, -1); vec4 b = texelFetch(mesure, clamp(P + o, ivec2(0), T), 0);
    if (b.x < .5) { w = max(w, .030); continue; }
    vec3 nb = vec3(b.zw, sqrt(max(0., 1. - dot(b.zw, b.zw)))); float chute = b.y - a.y;
    if (floor(b.x) != floor(a.x) || mod(b.x * 16., 2.) != mod(a.x * 16., 2.)) { if (chute > -.004) w = max(w, .015); continue; }      // deux pièces, ou deux maillons de la même chaîne
    vec2 pb = abs(b.zw) / max(nb.z, .15); float pente = i < 2 ? min(pa.x, pb.x) : min(pa.y, pb.y);
    if (chute > max(.05, (3.5 * pente + 1.) * px + .012)) w = max(w, .015); else { float k = dot(na, nb); if (k < (b.x != a.x ? .80 : .15)) w = max(w, b.x != a.x ? .0085 : .013); }
  }
  if (w <= 0.) return;
  float e = 0., n = 0.; for (int j = -2; j < 3; j++) for (int i = -2; i < 3; i++) { ivec2 q = clamp(P + ivec2(i, j) * 3, ivec2(0), T); if (floor(texelFetch(mesure, q, 0).x) == floor(a.x)) { e += texelFetch(couleur, q, 0).a; n += 1.; } }      // la main ne change pas d’épaisseur d’un point à l’autre
  g = vec4(128. / 255., 128. / 255., min(1., w * e / n * .5 / px / 32.), 1.);
}`;

// Chaque point cherche le trait le plus proche, de loin en loin : c’est ce qui donne une encre lisse, aussi large qu’on veut.
const ETENDRE = `${COMMUN}
uniform sampler2D avant; uniform int pas; out vec4 g;
void main() {
  ivec2 P = ivec2(gl_FragCoord.xy), T = textureSize(avant, 0); float mieux = -1e9; g = vec4(0.);
  for (int j = -1; j < 2; j++) for (int i = -1; i < 2; i++) {
    ivec2 o = ivec2(i, j) * pas, q = P + o; if (q.x < 0 || q.y < 0 || q.x >= T.x || q.y >= T.y) continue;
    vec4 s = texelFetch(avant, q, 0); if (s.a < .5) continue;
    vec2 d = vec2(o) + s.xy * 255. - 128.; float v = s.z * 32. - length(d); if (v > mieux && max(abs(d.x), abs(d.y)) < 126.) { mieux = v; g = vec4((d + 128.) / 255., s.z, 1.); }
  }
}`;

const ASSEMBLER = `${COMMUN}
uniform sampler2D couleur, mesure, bords; uniform sampler2DShadow ombre; uniform mat4 soleil; uniform vec4 mur, champ; uniform float loin; out vec4 g;
vec3 ecran(vec3 o) {
  vec3 l = vec3(o.x + .3963377774 * o.y + .2158037573 * o.z, o.x - .1055613458 * o.y - .0638541728 * o.z, o.x - .0894841775 * o.y - 1.2914855480 * o.z); l = l * l * l;
  vec3 c = max(vec3(4.0767416621 * l.x - 3.3077115913 * l.y + .2309699292 * l.z, -1.2684380046 * l.x + 2.6097574011 * l.y - .3413193965 * l.z, -.0041960863 * l.x - .7034186147 * l.y + 1.7076147010 * l.z), 0.);
  return clamp(mix(12.92 * c, 1.055 * pow(c, vec3(1. / 2.4)) - .055, step(.0031308, c)), 0., 1.);
}
void main() {
  ivec2 P = ivec2(gl_FragCoord.xy); vec4 c = texelFetch(couleur, P, 0), s = texelFetch(bords, P, 0); float plein = step(.5, texelFetch(mesure, P, 0).x), e = 0.; vec3 o = c.rgb;
  if (s.a > .5) { vec2 d = s.xy * 255. - 128.; e = clamp(s.z * 32. - length(d) + .5, 0., 1.); if (e > 0.) { vec3 k = ENCRE + (texelFetch(couleur, P + ivec2(d), 0).rgb - ENCRE) * vec3(.035, .16, .16); o = plein > .5 ? mix(o, k, e) : k; } }
  float a = max(plein, e); vec4 r = vec4(ecran(o) * a, a);
  if (a < 1. && mur.w > 0.) {                                                                   // l’ombre de l’objet sur le mur, derrière lui
    vec2 q = (gl_FragCoord.xy / vec2(textureSize(mesure, 0)) * 2. - 1. - champ.zw) * champ.xy * (loin + mur.z); vec3 p = (soleil * vec4(q, -mur.z, 1.)).xyz * .5 + .5; float n = 0., h = 6.2832 * fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715))));
    for (int i = 0; i < 40; i++) { float t = float(i) * 2.39996 + h, d = sqrt((float(i) + .5) / 40.) * .034; n += 1. - textureLod(ombre, vec3(p.xy + d * vec2(cos(t), sin(t)), min(p.z, .9999)), 0.); }
    if (any(lessThan(p.xy, vec2(0.))) || any(greaterThan(p.xy, vec2(1.)))) n = 0.;
    n *= mur.w / 40.; r += (1. - a) * vec4(vec3(.165, .082, .063) * n, n);
  }
  g = r;
}`;

// La fumée : un ruban qui se tourne toujours vers nous, avec des mèches qui montent.
const RUBAN = `${COMMUN}
layout(location=0) in vec4 p; layout(location=1) in vec3 q; uniform mat4 vue; out vec3 ou; void main() { ou = q; gl_Position = vue * vec4(p.xyz, 1.); }`;
const FUMEE = `${COMMUN}
in vec3 ou; uniform sampler2D grain, rampes; uniform float temps, rang; out vec4 g;
vec3 ecran(vec3 o) {
  vec3 l = vec3(o.x + .3963377774 * o.y + .2158037573 * o.z, o.x - .1055613458 * o.y - .0638541728 * o.z, o.x - .0894841775 * o.y - 1.2914855480 * o.z); l = l * l * l;
  vec3 c = max(vec3(4.0767416621 * l.x - 3.3077115913 * l.y + .2309699292 * l.z, -1.2684380046 * l.x + 2.6097574011 * l.y - .3413193965 * l.z, -.0041960863 * l.x - .7034186147 * l.y + 1.7076147010 * l.z), 0.);
  return clamp(mix(12.92 * c, 1.055 * pow(c, vec3(1. / 2.4)) - .055, step(.0031308, c)), 0., 1.);
}
float bruit(vec2 x) { vec2 i = floor(x), f = fract(x); f = f * f * (3. - 2. * f); return texture(grain, (i + f + .5) / 64.).r; }
void main() {
  float s = ou.x, v = ou.y, rond = max(0., 1. - v * v); float fil = .60 * bruit(vec2(s * 1.5 - temps * .22, v * 1.7 + 9.)) + .40 * bruit(vec2(s * 2.6 - temps * .34, v * 4.6 + 31.)), meche = bruit(vec2(s * 1.1 - temps * .16, v * 9. + 50.));
  float clair = .66 + .42 * (fil - .5) + .20 * (meche - .5) - .14 * v, voile = pow(rond, .65) * (.34 + 1.0 * smoothstep(.34, .62, fil)) * ou.z;
  float t = clamp(voile, 0., 1.) * .95; g = vec4(ecran(texelFetch(rampes, ivec2(clamp(clair, 0., 1.) * 255., rang), 0).rgb) * t, t);
}`;

const COPIER = `${COMMUN}
uniform sampler2D image; uniform vec2 taille; out vec4 g; void main() { g = texture(image, gl_FragCoord.xy / taille); }`;
const NOIR = `${COMMUN}
void main() {}`;

// La carte graphique peut lâcher la page : mise en veille, pilote relancé, trop de vues ouvertes. L’objet revient alors tout seul, tourné comme on l’avait laissé.
export async function tourner(canvas, donnees, options = {}) {
  let vue = null, essai = 0, depart = options.depart;
  const monter = async () => {
    const n = ++essai; let neuve;
    try { neuve = await installer(canvas, donnees, { ...options, depart }); } catch (e) { if (n !== essai || canvas.getContext('webgl2')?.isContextLost()) return; throw e; }
    if (n !== essai) neuve.arreter(); else { vue = neuve; options.pret?.(); }
  };
  const lacher = e => { e?.preventDefault(); essai++; if (vue) { depart = { ...vue.etat, but: null, vt: 0, vb: 0 }; vue.arreter(); vue = null; } if (e) options.perdu?.(); }, reprendre = () => monter().catch(() => {});
  canvas.addEventListener('webglcontextlost', lacher); canvas.addEventListener('webglcontextrestored', reprendre); await monter();
  const api = { get etat() { return vue?.etat; }, get places() { return vue?.places; }, fermer: () => { canvas.removeEventListener('webglcontextlost', lacher); canvas.removeEventListener('webglcontextrestored', reprendre); lacher(); canvas.getContext('webgl2')?.getExtension('WEBGL_lose_context')?.loseContext(); } };
  for (const k of ['dessiner', 'zoomer', 'vers', 'face', 'seul', 'prendre', 'avancer', 'dormir']) api[k] = (...a) => vue?.[k](...a);
  return api;
}

async function installer(canvas, { reglages: J, forme, images }, options) {
  const gl = canvas.getContext('webgl2', { alpha: true, antialias: false, depth: false, premultipliedAlpha: true, preserveDrawingBuffer: !!options.garder });
  if (!gl || !(gl.getExtension('EXT_color_buffer_float') || gl.getExtension('EXT_color_buffer_half_float'))) throw new Error('webgl2');
  const O = { champ: 17, hauteur: Math.max(...J.taille) * 1.19, mur: .42, ombre: .30, finesse: 2, ...options }, braise = J.planches === 4, vit = braise || J.fumees.length > 0;

  // ---------- les programmes ----------
  const programme = (v, f) => {
    const p = gl.createProgram();
    for (const [t, s] of [[gl.VERTEX_SHADER, v], [gl.FRAGMENT_SHADER, f]]) { const o = gl.createShader(t); gl.shaderSource(o, s); gl.compileShader(o); gl.attachShader(p, o); }
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p) + gl.getAttachedShaders(p).map(s => gl.getShaderInfoLog(s)).join('\n'));
    const u = {}; for (let i = 0, n = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i < n; i++) { const x = gl.getActiveUniform(p, i).name; u[x] = gl.getUniformLocation(p, x); }
    return { p, u };
  };
  const peinture = programme(FORME, PEINTURE(braise)), noir = programme(FORME, NOIR), bords = programme(PLEIN, BORDS), etendre = programme(PLEIN, ETENDRE), assembler = programme(PLEIN, ASSEMBLER), copier = programme(PLEIN, COPIER), fumer = J.fumees.length ? programme(RUBAN, FUMEE) : null;

  // ---------- la forme : chaque moule se copie à toutes ses places, et chaque copie sait où elle va ----------
  const pas = 20, oct = J.sommets * pas, ram = J.rampes * 256 * 3, places = new Float32Array(forme.slice(oct + ram * 4, oct + ram * 4 + J.places * 36)), lus = new (J.large === 2 ? Uint16Array : Uint32Array)(forme.slice(oct + ram * 4 + J.places * 36));
  const copies = m => m.souple ? 1 : m.places[1], nv = J.moules.reduce((a, m) => a + m.sommets[1] * copies(m), 0), ni = J.moules.reduce((a, m) => a + m.indices[1] * copies(m), 0), octets = new Uint8Array(nv * pas), mots = new Int16Array(octets.buffer), signes = new Int8Array(octets.buffer), tri = new (nv > 65535 ? Uint32Array : Uint16Array)(ni);
  { let v = 0, i = 0; const lu = new Uint8Array(forme); for (const m of J.moules) for (let k = 0; k < copies(m); k++) {
    octets.set(lu.subarray(m.sommets[0] * pas, (m.sommets[0] + m.sommets[1]) * pas), v * pas); for (let j = v; j < v + m.sommets[1]; j++) mots[j * 10 + 3] = m.places[0] + k + signes[j * pas + 11];
    for (let j = 0; j < m.indices[1]; j++) tri[i + j] = lus[m.indices[0] + j] + v; v += m.sommets[1]; i += m.indices[1];
  } }
  const vao = gl.createVertexArray(), sommets = gl.createBuffer(), indices = gl.createBuffer(); gl.bindVertexArray(vao); gl.bindBuffer(gl.ARRAY_BUFFER, sommets); gl.bufferData(gl.ARRAY_BUFFER, octets, gl.STATIC_DRAW);
  gl.vertexAttribPointer(0, 4, gl.SHORT, true, pas, 0); gl.vertexAttribPointer(1, 4, gl.BYTE, true, pas, 8); gl.vertexAttribPointer(2, 2, gl.UNSIGNED_SHORT, true, pas, 12); gl.vertexAttribPointer(3, 4, gl.UNSIGNED_BYTE, true, pas, 16); for (let i = 0; i < 4; i++) gl.enableVertexAttribArray(i);
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indices); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, tri, gl.STATIC_DRAW); gl.bindVertexArray(null);
  const vide = gl.createVertexArray(), genre = nv > 65535 ? gl.UNSIGNED_INT : gl.UNSIGNED_SHORT;

  // ---------- les images ----------
  const texture = (l, h, interne, format, type, donnees, filtre = gl.NEAREST) => {
    const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t); gl.texImage2D(gl.TEXTURE_2D, 0, interne, l, h, 0, format, type, donnees);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, filtre], [gl.TEXTURE_MAG_FILTER, filtre], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    return t;
  };
  gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE); gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false); const aniso = gl.getExtension('EXT_texture_filter_anisotropic');
  const planches = await Promise.all(images.map(async i => i instanceof Blob ? createImageBitmap(i, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' }) : i));
  const P = planches.map(i => {
    const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, i); gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    if (aniso) gl.texParameterf(gl.TEXTURE_2D, aniso.TEXTURE_MAX_ANISOTROPY_EXT, 6);
    i.close?.(); return t;
  });
  const r3 = new Float32Array(forme.slice(oct, oct + ram * 4)), r4 = new Float32Array(J.rampes * 256 * 4); for (let i = 0; i < J.rampes * 256; i++) r4.set(r3.subarray(i * 3, i * 3 + 3), i * 4);
  const rampes = texture(256, J.rampes, gl.RGBA32F, gl.RGBA, gl.FLOAT, r4), n = J.pieces.length, t = new Float32Array(n * 5 * 4);
  J.pieces.forEach((p, i) => { const [a, ...m] = p.rampes, v = k => m[k] ?? [-1, 0, 1]; t.set([p.poli, p.lustre, p.contraste, +p.brule], i * 4); t.set([a[0], ...v(0)], (n + i) * 4); for (let k = 1; k < 4; k++) t.set(v(k), ((k + 1) * n + i) * 4); });
  const pieces = texture(n, 5, gl.RGBA32F, gl.RGBA, gl.FLOAT, t);

  // ---------- les places : le morceau d’abord, puis la pièce dans son morceau ----------
  const lignes = Math.ceil(J.places / 256), os = new Float32Array(lignes * 1024 * 4), fixes = new Float32Array(J.places * 13), tex_os = texture(1024, lignes, gl.RGBA32F, gl.RGBA, gl.FLOAT, null), morceaux = J.groupes.map(() => ({ r: [1, 0, 0, 0, 1, 0, 0, 0, 1], t: [0, 0, 0], vu: true })), parite = new Uint8Array(J.places);
  for (const m of J.moules) if (!m.souple) for (let k = 0; k < m.places[1]; k++) parite[m.places[0] + k] = k & 1;
  for (let i = 0; i < J.places; i++) {
    const [, x, y, z, w, a, b, c, k] = places.subarray(i * 9, i * 9 + 9); fixes.set([1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w), 2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w), 2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y), a, b, c, k], i * 13);
  }
  function articuler() {
    for (let i = 0; i < J.places; i++) {
      const g = morceaux[places[i * 9]], G = g.r, o = i * 16, f = i * 13, k = fixes[f + 12];
      for (let l = 0; l < 3; l++) { const a = G[l * 3], b = G[l * 3 + 1], c = G[l * 3 + 2]; for (let q = 0; q < 3; q++) os[o + l * 4 + q] = (a * fixes[f + q] + b * fixes[f + 3 + q] + c * fixes[f + 6 + q]) * k; os[o + l * 4 + 3] = a * fixes[f + 9] + b * fixes[f + 10] + c * fixes[f + 11] + g.t[l]; }
      os[o + 12] = parite[i] ? .018 : 0; os[o + 13] = k; os[o + 14] = parite[i]; os[o + 15] = g.vu ? 1 : 0;
    }
    gl.bindTexture(gl.TEXTURE_2D, tex_os); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 1024, lignes, gl.RGBA, gl.FLOAT, os);
  }
  articuler();

  // ---------- la fumée ----------
  const NF = 40, volutes = J.fumees.map(f => f.axe.map((p, i) => [...p, f.rayon[i], Math.min(1, i / f.axe.length / .3)])), ruban = fumer && (() => {
    const v = gl.createVertexArray(), b = gl.createBuffer(); gl.bindVertexArray(v); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 28, 0); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 28, 16); gl.enableVertexAttribArray(0); gl.enableVertexAttribArray(1); gl.bindVertexArray(null);
    let x = 7; const u = new Uint8Array(64 * 64 * 4).map(() => (x = (x * 16807) % 2147483647) & 255), g = texture(64, 64, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, u, gl.LINEAR); for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.REPEAT); return { v, b, g };
  })();

  // ---------- là où l’on dessine ----------
  const cadre = (textures, profondeur) => {
    const f = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, f); textures.forEach((t, i) => gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0 + i, gl.TEXTURE_2D, t, 0));
    if (profondeur) profondeur(); gl.drawBuffers(textures.length ? textures.map((_, i) => gl.COLOR_ATTACHMENT0 + i) : [gl.NONE]); return f;
  };
  const S = 1536, carte = texture(S, S, gl.DEPTH_COMPONENT24, gl.DEPTH_COMPONENT, gl.UNSIGNED_INT, null, gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL);
  const soleil = cadre([], () => gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, carte, 0));
  let W = 0, H = 0, B = null;
  const refaire = () => {
    const d = Math.min(devicePixelRatio || 1, 2.5), w = Math.max(2, Math.round(canvas.clientWidth * d)), h = Math.max(2, Math.round(canvas.clientHeight * d)); if (w === W && h === H) return;
    W = canvas.width = w; H = canvas.height = h; if (B) { B.textures.forEach(x => gl.deleteTexture(x)); B.cadres.forEach(x => gl.deleteFramebuffer(x)); gl.deleteRenderbuffer(B.z); }
    const k = Math.min(O.finesse, Math.max(1, 3 / d), Math.sqrt(9e6 / (w * h))), l = Math.round(w * k), m = Math.round(h * k), f16 = () => texture(l, m, gl.RGBA16F, gl.RGBA, gl.HALF_FLOAT, null), f8 = f => texture(l, m, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, null, f);
    const c = f16(), me = f16(), a = f8(), b = f8(), r = f8(gl.LINEAR), z = gl.createRenderbuffer(); gl.bindRenderbuffer(gl.RENDERBUFFER, z); gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, l, m);
    B = { l, m, c, me, a, b, r, z, textures: [c, me, a, b, r] }; const avec = () => gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, z); B.g = cadre([c, me], avec); B.fa = cadre([a]); B.fb = cadre([b]); B.fr = cadre([r], avec); B.cadres = [B.g, B.fa, B.fb, B.fr];
  };

  // ---------- la lumière ne bouge pas ; c’est l’objet qui tourne ----------
  const CLE = [-.4430, .5493, .7088], X = (() => { const x = [CLE[2], 0, -CLE[0]], l = Math.hypot(...x); return x.map(v => v / l); })(), Y = [CLE[1] * X[2] - CLE[2] * X[1], CLE[2] * X[0] - CLE[0] * X[2], CLE[0] * X[1] - CLE[1] * X[0]];
  const lier = (u, unite, t) => { gl.activeTexture(gl.TEXTURE0 + unite); gl.bindTexture(gl.TEXTURE_2D, t); gl.uniform1i(u, unite); };
  const E = { tour: 0, bascule: 0, zoom: 1, x: 0, y: 0, vt: 0, vb: 0, seul: 0, temps: 0, ...options.depart }; let tenue = null;

  function dessiner() {
    refaire(); const ct = Math.cos(E.tour), st = Math.sin(E.tour), cb = Math.cos(E.bascule), sb = Math.sin(E.bascule), R = new Float32Array([ct, sb * st, -cb * st, 0, cb, sb, st, -sb * ct, cb * ct]);
    const haut = tenue?.hauteur ?? O.hauteur, rayon = tenue?.rayon ?? O.rayon ?? Math.hypot(...J.taille) / 2 + .35, L = new Float32Array([X[0] / rayon, Y[0] / rayon, -CLE[0] / (rayon * 1.6), 0, X[1] / rayon, Y[1] / rayon, -CLE[1] / (rayon * 1.6), 0, X[2] / rayon, Y[2] / rayon, -CLE[2] / (rayon * 1.6), 0, 0, 0, 0, 1]);
    const f = 1 / Math.tan(O.champ * Math.PI / 360), loin = haut / 2 * f, ff = f * E.zoom, a = W / H, pres = loin - rayon - .1, fond = loin + rayon + .1, mur = tenue?.mur ?? O.mur;
    const V = new Float32Array([ff / a, 0, 0, 0, 0, ff, 0, 0, -E.x, -E.y, -(fond + pres) / (fond - pres), -1, E.x * loin, E.y * loin, (loin * (fond + pres) - 2 * fond * pres) / (fond - pres), loin]);
    const T = E.temps, feu = braise ? 1 + .07 * Math.sin(T * 2.1) * Math.sin(T * .83 + 1) + .05 * Math.sin(T * 5.3 + 2 * Math.sin(T * 1.7)) : 1;      // les braises respirent
    gl.disable(gl.BLEND); gl.disable(gl.DITHER); gl.enable(gl.DEPTH_TEST); gl.depthFunc(gl.LESS); gl.depthMask(true); gl.enable(gl.CULL_FACE); gl.cullFace(gl.BACK); gl.bindVertexArray(vao);
    const poser = (q, vue) => { gl.useProgram(q.p); gl.uniformMatrix4fv(q.u.vue, false, vue); gl.uniformMatrix3fv(q.u.R, false, R); gl.uniform1f(q.u.echelle, J.echelle); lier(q.u.os, 6, tex_os); };
    // d’abord vu du soleil, pour les ombres
    gl.bindFramebuffer(gl.FRAMEBUFFER, soleil); gl.viewport(0, 0, S, S); gl.clearDepth(1); gl.clear(gl.DEPTH_BUFFER_BIT); gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(1.5, 3); poser(noir, L); gl.drawElements(gl.TRIANGLES, ni, genre, 0); gl.disable(gl.POLYGON_OFFSET_FILL);
    // puis vu de nous
    gl.bindFramebuffer(gl.FRAMEBUFFER, B.g); gl.viewport(0, 0, B.l, B.m); gl.clearBufferfv(gl.COLOR, 0, [0, 0, 0, 0]); gl.clearBufferfv(gl.COLOR, 1, [0, 1000, 0, 0]); gl.clearBufferfv(gl.DEPTH, 0, [1]);
    poser(peinture, V); const u = peinture.u; gl.uniformMatrix4fv(u.soleil, false, L); gl.uniform1f(u.loin, loin); gl.uniform1f(u.feu, feu); lier(u.un, 0, P[0]); lier(u.deux, 1, P[1]); lier(u.trois, 2, P[2]); lier(u.rampes, 3, rampes); lier(u.pieces, 4, pieces); lier(u.ombre, 5, carte);
    if (braise) { lier(u.quatre, 7, P[3]); gl.uniform1f(u.rangFeu, J.feu); } gl.drawElements(gl.TRIANGLES, ni, genre, 0);
    // l’encre
    gl.disable(gl.DEPTH_TEST); gl.disable(gl.CULL_FACE); gl.bindVertexArray(vide); const passe = (q, f, avant) => { gl.bindFramebuffer(gl.FRAMEBUFFER, f); gl.useProgram(q.p); avant(q.u); gl.drawArrays(gl.TRIANGLES, 0, 3); }, parCase = B.m * ff / (2 * loin);
    passe(bords, B.fa, u => { lier(u.couleur, 0, B.c); lier(u.mesure, 1, B.me); gl.uniform1f(u.parCase, parCase / Math.sqrt(Math.max(1, E.zoom))); gl.uniform1f(u.loin, loin); });
    let [de, vers] = [[B.a, B.fa], [B.b, B.fb]]; for (const p of [16, 8, 4, 2, 1]) { passe(etendre, vers[1], u => { lier(u.avant, 0, de[0]); gl.uniform1i(u.pas, p); }); [de, vers] = [vers, de]; }
    passe(assembler, B.fr, u => { lier(u.couleur, 0, B.c); lier(u.mesure, 1, B.me); lier(u.bords, 2, de[0]); lier(u.ombre, 5, carte); gl.uniformMatrix4fv(u.soleil, false, L); gl.uniform4f(u.mur, 0, 0, mur, O.ombre); gl.uniform4f(u.champ, a / ff, 1 / ff, E.x, E.y); gl.uniform1f(u.loin, loin); });
    if (ruban) fumee(R, V, T);
    gl.viewport(0, 0, W, H); passe(copier, null, u => { lier(u.image, 0, B.r); gl.uniform2f(u.taille, W, H); });
  }

  function fumee(R, V, T) {
    const pts = [], deb = [], nb = [], ligne = tenue ? tenue.fumee ?? [] : volutes;
    ligne.forEach((f, k) => {
      const Q = f.map(([x, y, z], i) => { if (!tenue) { const s = i / f.length, o = .055 * s * (Math.sin(T * .9 + s * 5 + k * 2) - Math.sin(s * 5 + k * 2)); x += o; y += o * .4; } return [R[0] * x + R[3] * y + R[6] * z, R[1] * x + R[4] * y + R[7] * z, R[2] * x + R[5] * y + R[8] * z]; }); deb.push(pts.length / 7); let l = 0;
      Q.forEach((p, i) => { const a = Q[Math.max(0, i - 1)], b = Q[Math.min(Q.length - 1, i + 1)], dx = b[0] - a[0], dy = b[1] - a[1], n = Math.hypot(dx, dy) || 1, w = f[i][3]; if (i) l += Math.hypot(p[0] - Q[i - 1][0], p[1] - Q[i - 1][1], p[2] - Q[i - 1][2]); for (const c of [-1, 1]) pts.push(p[0] - dy / n * w * c, p[1] + dx / n * w * c, p[2], 1, l + k * 3.7, c, f[i][4]); }); nb.push(Q.length * 2);
    });
    if (!pts.length) return; gl.bindFramebuffer(gl.FRAMEBUFFER, B.fr); gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA); gl.enable(gl.DEPTH_TEST); gl.depthMask(false); gl.useProgram(fumer.p); gl.bindVertexArray(ruban.v); gl.bindBuffer(gl.ARRAY_BUFFER, ruban.b); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(pts), gl.DYNAMIC_DRAW);
    gl.uniformMatrix4fv(fumer.u.vue, false, V); gl.uniform1f(fumer.u.temps, T); gl.uniform1f(fumer.u.rang, J.gris); lier(fumer.u.grain, 0, ruban.g); lier(fumer.u.rampes, 3, rampes); deb.forEach((d, i) => gl.drawArrays(gl.TRIANGLE_STRIP, d, nb[i])); gl.disable(gl.BLEND); gl.disable(gl.DEPTH_TEST); gl.depthMask(true); gl.bindVertexArray(vide);
  }

  // ---------- la main ----------
  let image = 0, avant = 0, fin = false, dort = false, garde = null; const doigts = new Map(); let ecart = 0;
  const reveiller = () => { if (!image && !fin && !dort && !O.arrete) { avant = performance.now(); image = requestAnimationFrame(vivre); } };
  const vieillir = d => { E.temps += d; if (tenue) { tenue.avancer(d, morceaux); articuler(); } };
  function vivre(t) {
    image = 0; if (fin || dort) return; const calme = !doigts.size && !E.but && !tenue && Math.abs(E.vt) + Math.abs(E.vb) <= .004;
    if (calme && t - avant < 30) { image = requestAnimationFrame(vivre); return; }                                          // au repos, seules les braises et la fumée bougent : trente images par seconde suffisent
    const d = Math.min(.05, (t - avant) / 1000); avant = t; vieillir(d);
    if (E.but) { const k = 1 - Math.exp(-d * 7); const C = ['tour', 'bascule', 'zoom', 'x', 'y']; for (const c of C) E[c] += (E.but[c] - E[c]) * k; if (C.every(c => Math.abs(E.but[c] - E[c]) < .001)) { Object.assign(E, E.but); E.but = null; } }
    else if (!doigts.size) { E.tour += E.vt * d; E.bascule = borne(E.bascule + E.vb * d); const k = Math.exp(-d * 2.6); E.vb *= k; E.vt = E.seul + (E.vt - E.seul) * k; }
    dessiner(); if (!calme || vit && !O.fige) image = requestAnimationFrame(vivre);
  }
  const borne = b => Math.max(-1.45, Math.min(1.45, b)), zoomer = (k, x = 0, y = 0) => {                                   // on s’approche de ce qu’on montre, et on revient au milieu en s’éloignant
    const z = Math.max(.8, Math.min(4, E.zoom * k)); k = z / E.zoom; E.zoom = z; const m = Math.max(0, z - 1) * .8, b = v => Math.max(-m, Math.min(m, v)); E.x = b(x - (x - E.x) * k); E.y = b(y - (y - E.y) * k); E.but = null; O.pris?.(); reveiller();
  }, ou = e => { const c = canvas.getBoundingClientRect(); return [(e.clientX - c.left) / c.width * 2 - 1, 1 - (e.clientY - c.top) / c.height * 2]; };
  const viser = e => { const [x, y] = ou(e), h = tenue.hauteur / 2; tenue.viser?.(x * h * W / H, y * h); reveiller(); };
  const ecoute = (q, f, o) => { canvas.addEventListener(q, f, o); return () => canvas.removeEventListener(q, f, o); };
  const oublier = O.main === false ? [] : [
    ecoute('pointerdown', e => { if (e.button) return; if (tenue) { viser(e); if (e.pointerType === 'mouse') tenue.frapper?.(); return; } canvas.setPointerCapture(e.pointerId); doigts.set(e.pointerId, [e.clientX, e.clientY, e.timeStamp]); E.seul = E.vt = E.vb = 0; E.but = null; ecart = 0; canvas.dataset.tenu = ''; O.pris?.(); reveiller(); }),
    ecoute('pointerleave', () => tenue?.lacher?.()), ecoute('click', e => { if (tenue && e.pointerType !== 'mouse') tenue.frapper?.(); }),
    ecoute('pointermove', e => {
      if (tenue) return viser(e);
      const p = doigts.get(e.pointerId); if (!p) return; const dx = e.clientX - p[0], dy = e.clientY - p[1], dt = Math.max(4, e.timeStamp - p[2]) / 1000; doigts.set(e.pointerId, [e.clientX, e.clientY, e.timeStamp]);
      if (doigts.size === 1) { const k = 5.4 / canvas.clientHeight / Math.sqrt(E.zoom); E.tour += dx * k; E.bascule = borne(E.bascule + dy * k); E.vt += (dx * k / dt - E.vt) * .35; E.vb += (dy * k / dt - E.vb) * .35; }
      else { const [a, b] = [...doigts.values()], l = Math.hypot(a[0] - b[0], a[1] - b[1]); if (ecart) zoomer(l / ecart, ...ou({ clientX: (a[0] + b[0]) / 2, clientY: (a[1] + b[1]) / 2 })); ecart = l; }
      reveiller();
    }),
    ...['pointerup', 'pointercancel'].map(q => ecoute(q, e => { const p = doigts.get(e.pointerId); if (!p) return; if (e.timeStamp - p[2] > 90) E.vt = E.vb = 0; doigts.delete(e.pointerId); ecart = 0; if (!doigts.size) delete canvas.dataset.tenu; reveiller(); })),
    ecoute('wheel', e => { if (tenue) return; e.preventDefault(); zoomer(Math.exp(-e.deltaY * (e.deltaMode ? .05 : .0014)), ...ou(e)); }, { passive: false }),
    ecoute('dblclick', () => tenue || api.face()),
    ecoute('keydown', e => { if (tenue) { if (e.key === ' ' || e.key === 'Enter') { tenue.frapper?.(); e.preventDefault(); } return; } const k = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key]; if (k) { E.seul = 0; E.but = null; E.vt += k[0] * 1.1; E.vb += k[1] * 1.1; } else if (e.key === 'Home') api.face(); else if (e.key === '+') zoomer(1.15); else if (e.key === '-') zoomer(1 / 1.15); else return; e.preventDefault(); reveiller(); }),
  ];
  const taille = new ResizeObserver(() => { if (O.arrete || dort) return; if (!image) dessiner(); }); taille.observe(canvas);
  const api = {
    etat: E, dessiner, zoomer,
    vers: (v, vite) => { if (vite) { Object.assign(E, v, { but: null }); O.arrete ? dessiner() : reveiller(); } else { E.but = { tour: E.tour, bascule: E.bascule, zoom: E.zoom, x: E.x, y: E.y, ...v }; E.seul = E.vt = E.vb = 0; reveiller(); } },
    face: () => api.vers({ tour: Math.round(E.tour / (2 * Math.PI)) * 2 * Math.PI, bascule: 0, zoom: 1, x: 0, y: 0 }),
    seul: v => { E.seul = v; E.but = null; if (v && Math.abs(E.vt) < .01) E.vt = .011; reveiller(); },
    dormir: v => { dort = v; if (v && E.but) { Object.assign(E, E.but); E.but = null; } if (!v) reveiller(); }, places, avancer: d => { vieillir(d); dessiner(); },
    prendre: t => { if (t && !tenue) { garde = { ...E }; Object.assign(E, { tour: 0, bascule: 0, zoom: 1, x: 0, y: 0, vt: 0, vb: 0, seul: 0, but: null }); doigts.clear(); } if (!t && tenue) Object.assign(E, garde, { temps: E.temps }); tenue = t; if (!t) { morceaux.forEach(m => { m.r = [1, 0, 0, 0, 1, 0, 0, 0, 1]; m.t = [0, 0, 0]; m.vu = true; }); articuler(); } else { t.avancer(0, morceaux); articuler(); } O.arrete ? dessiner() : reveiller(); },
    arreter: () => { fin = true; cancelAnimationFrame(image); taille.disconnect(); oublier.forEach(f => f()); delete canvas.dataset.tenu; },
  };
  dessiner(); if (E.seul) api.seul(E.seul); else if (vit) reveiller(); return api;
}
