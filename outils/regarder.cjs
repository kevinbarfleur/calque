#!/usr/bin/env node
/* Ouvre les pages d'un dépôt comme Calque les montre, et dit ce qui n'irait pas.

    node regarder.cjs <dossier du dépôt> [dossier des images]

Sans internet, à la largeur de la fenêtre de Calque puis en plein écran. Il cherche les fichiers qui
manquent, ce qui vient d'internet, les erreurs, ce qui dépasse de la page, et ce qu'une bande cache
sur le côté sans qu'on puisse y aller. Il range une image de chaque : les regarder. Il ne clique sur
rien : ce que font les boutons reste à essayer. */

const fs = require("fs");
const os = require("os");
const path = require("path");
const { chromium } = require("playwright");

// La zone du centre quand Calque s'ouvre, puis en plein écran sur un écran de 1920.
const TAILLES = [
  { width: 852, height: 835 },
  { width: 1284, height: 950 },
];
const SORTES = {
  ".html": "text/html", ".htm": "text/html", ".js": "text/javascript", ".mjs": "text/javascript",
  ".css": "text/css", ".json": "application/json", ".wasm": "application/wasm", ".svg": "image/svg+xml",
  ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".webp": "image/webp", ".gif": "image/gif",
  ".woff2": "font/woff2", ".mp3": "audio/mpeg", ".ogg": "audio/ogg", ".wav": "audio/wav",
  ".mp4": "video/mp4", ".webm": "video/webm",
};

/** Dit de combien la page glisse de côté, et à cause de quoi : le dernier élément qui en sort. */
function quiDepasse() {
  const large = document.documentElement.clientWidth;
  if (document.documentElement.scrollWidth <= large) return null;
  const coupe = (e) => {
    for (let p = e.parentElement; p && p !== document.body; p = p.parentElement)
      if (getComputedStyle(p).overflowX !== "visible") return true;
    return e.closest("svg") !== null && e.tagName !== "svg";
  };
  const qui = [...document.querySelectorAll("body *")].filter((e) => e.getBoundingClientRect().right > large + 1 && !coupe(e));
  const nom = (e) => `<${e.tagName.toLowerCase()}${e.id ? ` id="${e.id}"` : ""}${typeof e.className === "string" && e.className ? ` class="${e.className}"` : ""}>`;
  const dernier = qui.at(-1);
  return `la page glisse de côté, de ${document.documentElement.scrollWidth - large} pixels` +
    (dernier ? ` : ${nom(dernier)} « ${dernier.textContent.trim().slice(0, 40)} », dans ${nom(dernier.parentElement)}` : "");
}

/** Les bandes qui cachent une suite sur le côté, sans barre pour y aller. */
function bandesSansBarre() {
  return [...document.querySelectorAll("body *")].flatMap((e, rang) => {
    const style = getComputedStyle(e);
    const cache = e.scrollWidth - e.clientWidth;
    const barre = e.offsetHeight - e.clientHeight - parseFloat(style.borderTopWidth) - parseFloat(style.borderBottomWidth);
    if (!/auto|scroll/.test(style.overflowX) || !e.clientWidth || cache < 9 || barre > 1) return [];
    return [{ rang, cache, nom: `<${e.tagName.toLowerCase()}${e.id ? ` id="${e.id}"` : ""}${typeof e.className === "string" && e.className ? ` class="${e.className}"` : ""}>` }];
  });
}

/** Celles que la molette ne fait pas glisser non plus : à la souris, leur suite est hors d'atteinte. */
async function horsDAtteinte(page) {
  const dites = [];
  for (const { rang, cache, nom } of await page.evaluate(bandesSansBarre)) {
    const bande = page.locator("body *").nth(rang);
    const glisse = () => bande.evaluate((e) => e.scrollLeft);
    await bande.scrollIntoViewIfNeeded({ timeout: 2000 }).catch(() => {});
    const [avant, boite] = [await glisse(), await bande.boundingBox()];
    if (!boite) continue;
    await page.mouse.move(boite.x + boite.width / 2, boite.y + boite.height / 2);
    await page.mouse.wheel(0, 300);
    await page.waitForTimeout(600);
    if ((await glisse()) === avant) dites.push(`${nom} cache ${cache} pixels sur le côté, sans barre : à la souris, on ne peut pas y aller`);
  }
  return dites;
}

async function regarder(navigateur, depot, fichier, taille, image) {
  const hote = `${path.basename(depot)}.${path.basename(path.dirname(depot))}.example`.toLowerCase().replace(/[^a-z0-9.-]/g, "-");
  const defauts = new Set();
  const page = await navigateur.newPage({ viewport: taille });
  page.on("pageerror", (erreur) => defauts.add(`erreur : ${erreur.message.split("\n")[0]}`));
  page.on("console", (m) => {
    // Un fichier qui manque est déjà dit, avec son nom.
    if (m.type() === "error" && !m.text().startsWith("Failed to load resource")) defauts.add(`erreur : ${m.text().split("\n")[0].slice(0, 200)}`);
  });
  let servis = 0;
  await page.route(/^https?:/, (demande) => {
    const adresse = new URL(demande.request().url());
    if (adresse.host !== hote) {
      defauts.add(`vient d'internet, à mettre dans le dossier : ${adresse.origin}${adresse.pathname}`);
      return demande.abort();
    }
    const nom = decodeURIComponent(adresse.pathname).slice(1);
    const chemin = path.join(depot, nom);
    if (!fs.existsSync(chemin) || !fs.statSync(chemin).isFile()) {
      // Le navigateur la demande de lui-même.
      if (nom !== "favicon.ico") defauts.add(`il manque « ${nom} »`);
      return demande.fulfill({ status: 404, body: "" });
    }
    servis += 1;
    return demande.fulfill({ body: fs.readFileSync(chemin), contentType: SORTES[path.extname(nom).toLowerCase()] ?? "application/octet-stream" });
  });
  await page.goto(`https://${hote}/${fichier.split("/").map(encodeURIComponent).join("/")}`, { waitUntil: "load", timeout: 45000 });
  // Une page peut charger encore longtemps derrière son écran d'attente.
  await page.waitForLoadState("networkidle", { timeout: 30000 }).catch(() => defauts.add("elle charge encore après trente secondes"));
  await page.waitForTimeout(3000);
  const depasse = await page.evaluate(quiDepasse);
  if (depasse) defauts.add(depasse);
  await page.screenshot({ path: image });
  for (const bande of await horsDAtteinte(page)) defauts.add(bande);
  await page.close();
  return { servis, defauts: [...defauts] };
}

async function main() {
  const [dossier, images] = process.argv.slice(2);
  if (!dossier || dossier.startsWith("-")) throw new Error("node regarder.cjs <dossier du dépôt> [dossier des images]");
  const depot = path.resolve(dossier);
  const vues = JSON.parse(fs.readFileSync(path.join(depot, "depot.json"), "utf8").replace(/^\uFEFF/, "")).vues ?? [];
  const pages = vues.filter((v) => v.vue === "page").flatMap((v) => v.elements ?? [v]).map((e) => e.fichier).filter(Boolean);
  if (!pages.length) return console.log("Aucune page dans ce dépôt : rien à ouvrir.");
  const sortie = images ? path.resolve(images) : fs.mkdtempSync(path.join(os.tmpdir(), "regarder-"));
  fs.mkdirSync(sortie, { recursive: true });
  // La barre de défilement prend sa place, comme dans Calque ; la 3D se dessine sans carte graphique.
  const navigateur = await chromium.launch({ ignoreDefaultArgs: ["--hide-scrollbars"], args: ["--enable-unsafe-swiftshader", "--use-angle=swiftshader"] });
  let mauvais = 0;
  for (const [rang, fichier] of pages.entries()) {
    for (const taille of TAILLES) {
      const image = path.join(sortie, `page-${rang + 1}-${taille.width}.png`);
      const { servis, defauts } = await regarder(navigateur, depot, fichier, taille, image);
      mauvais += defauts.length;
      console.log(`${fichier}, à ${taille.width} pixels de large. Fichiers lus : ${servis}. À corriger : ${defauts.length || "rien"}.`);
      for (const defaut of defauts) console.log(`  - ${defaut}`);
      console.log(`  image : ${image}`);
    }
  }
  await navigateur.close();
  process.exitCode = mauvais ? 1 : 0;
}

main().catch((erreur) => {
  console.error(String(erreur.message ?? erreur).split("\n")[0]);
  process.exit(2);
});
