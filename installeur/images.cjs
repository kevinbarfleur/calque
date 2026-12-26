// Dessine les images de l'installeur : son icône, le paysage derrière ses pages, et l'icône de Calque dessus.
//   NODE_PATH=$(npm root -g) node installeur/images.cjs
// Le paysage est celui du mode d'emploi, à la tombée de la nuit : le texte blanc s'y lit partout.
const { chromium } = require('playwright');
const { readFileSync, writeFileSync, mkdirSync } = require('node:fs');
const { join } = require('node:path');

const ici = join(__dirname, 'images');
const dessin = readFileSync(join(__dirname, '..', 'branding', 'icon.svg'), 'utf8');

// Le format de la fenêtre d'Inno Setup, 497 sur 360. Les collines passent derrière les boutons.
const paysage = `
<svg xmlns="http://www.w3.org/2000/svg" width="100%" height="100%" viewBox="0 0 497 360" preserveAspectRatio="none">
  <defs>
    <linearGradient id="ciel" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#161a30"/><stop offset=".5" stop-color="#262a4e"/>
      <stop offset=".7" stop-color="#4a3f68"/><stop offset=".84" stop-color="#8f5f72"/>
    </linearGradient>
    <radialGradient id="lueur" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="translate(358 288) scale(230 104)">
      <stop offset="0" stop-color="#ffc894" stop-opacity=".9"/><stop offset=".22" stop-color="#e89a80" stop-opacity=".62"/>
      <stop offset=".55" stop-color="#a8647c" stop-opacity=".3"/><stop offset="1" stop-color="#5a4674" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="497" height="360" fill="url(#ciel)"/>
  <rect width="497" height="360" fill="url(#lueur)"/>
  <circle cx="358" cy="281" r="15" fill="#ffe3bd"/>
  <path d="M0 306 Q250 262 497 300 V360 H0 Z" fill="#54507a"/>
  <path d="M0 304 Q250 344 497 296 V360 H0 Z" fill="#363a5c"/>
  <path d="M0 334 Q250 310 497 342 V360 H0 Z" fill="#1c2138"/>
</svg>`;

const icone = (cote) => dessin.replace('width="1024" height="1024"', `width="${cote}" height="${cote}"`);

// Un fichier .ico garde chaque PNG tel quel, après une table qui dit sa taille et sa place.
function ranger(images) {
  const table = Buffer.alloc(6 + 16 * images.length);
  table.writeUInt16LE(1, 2);
  table.writeUInt16LE(images.length, 4);
  let place = table.length;
  images.forEach(({ cote, png }, rang) => {
    const ligne = 6 + 16 * rang;
    // Une taille de 256 s'écrit 0.
    table[ligne] = table[ligne + 1] = cote % 256;
    table.writeUInt16LE(1, ligne + 4);
    table.writeUInt16LE(32, ligne + 6);
    table.writeUInt32LE(png.length, ligne + 8);
    table.writeUInt32LE(place, ligne + 12);
    place += png.length;
  });
  return Buffer.concat([table, ...images.map(({ png }) => png)]);
}

(async () => {
  mkdirSync(ici, { recursive: true });
  const navigateur = await chromium.launch();
  const dessiner = async (large, haut, contenu) => {
    const page = await navigateur.newPage({ viewport: { width: large, height: haut } });
    await page.setContent(`<style>html,body{margin:0;height:100%;overflow:hidden}svg{display:block}</style>${contenu}`);
    const png = await page.screenshot({ omitBackground: true });
    await page.close();
    return png;
  };
  writeFileSync(join(ici, 'paysage.png'), await dessiner(1272, 922, paysage));
  // À droite du titre de chaque page.
  writeFileSync(join(ici, 'icone.png'), await dessiner(159, 159, icone(159)));
  // À gauche de la dernière page, au format de 164 sur 314.
  writeFileSync(join(ici, 'fin.png'), await dessiner(534, 1022, `<div style="padding:150px 97px">${icone(340)}</div>`));
  const tailles = [16, 20, 24, 32, 40, 48, 64, 128, 256];
  writeFileSync(join(ici, 'installeur.ico'), ranger(await Promise.all(tailles.map(async (cote) => ({ cote, png: await dessiner(cote, cote, icone(cote)) })))));
  await navigateur.close();
})();
