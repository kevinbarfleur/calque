const R = REGLAGES;
const toile = document.getElementById('cube'), suite = document.getElementById('suite'), t0 = performance.now(); let images = 0, avant = 0;
const noter = (t) => { if (suite.textContent.split('\n').length < 24) suite.textContent += ((performance.now() - t0) / 1000).toFixed(2) + ' s  ' + t + '\n'; };
noter(document.visibilityState + ' ' + innerWidth + ' x ' + innerHeight + ' ' + 'REGLAGES');
document.addEventListener('visibilitychange', () => noter('page ' + document.visibilityState));
toile.addEventListener('webglcontextlost', (e) => { e.preventDefault(); noter('PERDU apres ' + images + ' images : ' + (e.statusMessage || 'sans raison')); });
toile.addEventListener('webglcontextrestored', () => { noter('REVENU'); tourner(); });
setInterval(() => { noter((images - avant) + ' images, erreur ' + gl.getError()); avant = images; }, 1000);
// Un cube qui tourne, dessiné par la carte graphique (WebGL 2) : de quoi voir si une page en 3D marche
// dans Calque. Le fond jaune vient de la 3D aussi : l'essai le cherche à l'écran.
const dit = document.getElementById('dit');
const gl = document.getElementById('cube').getContext('webgl2', R.options);
if (gl) {
  const carte = gl.getExtension('WEBGL_debug_renderer_info');
  dit.textContent = `Un cube en 3D, dessiné par ${gl.getParameter(carte ? carte.UNMASKED_RENDERER_WEBGL : gl.RENDERER)}`;
  tourner();
} else {
  dit.textContent = "Pas de 3D ici : WebGL 2 ne s'ouvre pas.";
}

function tourner() {
  const programme = gl.createProgram();
  for (const [sorte, texte] of [
    [gl.VERTEX_SHADER, `#version 300 es
uniform float t; out vec3 teinte;
// Six faces de deux triangles, sans rien lire d'autre que le numéro du point.
void main() {
  int face = gl_VertexID / 6, coin = gl_VertexID % 6;
  vec2 c = vec2(coin == 1 || coin == 2 || coin == 4, coin == 2 || coin == 4 || coin == 5) * 2. - 1.;
  float cote = face % 2 == 0 ? 1. : -1.;
  vec3 p = vec3(c.x * cote, c.y, cote), n = vec3(0, 0, cote);
  if (face / 2 == 1) { p = p.zxy; n = n.zxy; } else if (face / 2 == 2) { p = p.yzx; n = n.yzx; }
  mat3 tour = mat3(cos(t), 0, -sin(t), 0, 1, 0, sin(t), 0, cos(t)) * mat3(1, 0, 0, 0, .8, .6, 0, -.6, .8);
  p = transpose(tour) * p; n = transpose(tour) * n;
  teinte = vec3(.17, .32, .46) * (.6 + .8 * max(0., dot(n, normalize(vec3(-.4, .6, .7)))));
  gl_Position = vec4(p.x * .75, p.y, -p.z * .2, p.z * -.3 + 3.2);
}`],
    [gl.FRAGMENT_SHADER, `#version 300 es
precision highp float; in vec3 teinte; out vec4 couleur;
void main() { couleur = vec4(teinte, 1.); }`],
  ]) {
    const morceau = gl.createShader(sorte);
    gl.shaderSource(morceau, texte);
    gl.compileShader(morceau);
    gl.attachShader(programme, morceau);
  }
  gl.linkProgram(programme);
  if (!gl.getProgramParameter(programme, gl.LINK_STATUS)) {
    dit.textContent = 'Le cube ne se dessine pas.';
    return;
  }
  gl.useProgram(programme);
  if (R.profondeur) gl.enable(gl.DEPTH_TEST);
  gl.clearColor(240 / 255, 196 / 255, 94 / 255, 1);
  const temps = gl.getUniformLocation(programme, 't');
  requestAnimationFrame(function image(ms) {
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.uniform1f(temps, ms / 1500);
    gl.drawArrays(gl.TRIANGLES, 0, 36);
    if (++images === 1) noter('premiere image, erreur ' + gl.getError());
    requestAnimationFrame(image);
  });
}
