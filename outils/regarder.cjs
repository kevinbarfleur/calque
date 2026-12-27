#!/usr/bin/env node
/* Ouvre les pages d'un dépôt comme Calque les montre, et dit ce qui n'irait pas.

    node regarder.cjs <dossier du dépôt> [dossier des images]

Sans internet, à la largeur de la fenêtre de Calque puis en plein écran, en clair et, si la page le
suit, en sombre. Il cherche les fichiers qui manquent, ce qui vient d'internet, les erreurs, deux
questions du même nom, ce qui dépasse de la page, et ce qu'une bande cache sur le côté sans qu'on puisse
y aller. Il range une image
de chaque, et toute la page à la largeur de Calque : les regarder. Il ne clique sur rien : ce que font
les boutons reste à essayer.

Une page qui demande le style des documents (skill/document.md) le reçoit de lui, comme de Calque. */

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
// Le style des documents, dans le dossier partagé des fils ou dans le dépôt de Calque.
const STYLE = ["skill/document", "../skill/document"].map((d) => path.join(__dirname, d)).find((d) => fs.existsSync(path.join(d, "document.css")));
// La hauteur d'un morceau de la page, quand elle continue sous le premier écran.
const MORCEAU = 1600;

/** Ce qu'un document a oublié, ou rien du tout si la page n'a pas le style des documents. */
function oublisDuDocument() {
  if (!document.querySelector('link[href*="calque/document.css"]')) return null;
  const oublis = [];
  const image = [...document.querySelectorAll(".ouverture :is(img, canvas, video, svg)")].some((e) => e.getBoundingClientRect().width > 300);
  if (!image) oublis.push("il ne s'ouvre pas sur une image de son sujet");
  if (!document.querySelector(".ouverture h1")) oublis.push("l'ouverture n'a pas de titre");
  const etats = { valide: "validé", propose: "proposé", "pas-teste": "pas testé" };
  const tus = Object.keys(etats).filter((etat) => !document.querySelector(`.ou .etat.${etat}`));
  if (tus.length) oublis.push(`« où ça en est » ne dit pas ce qui est ${tus.map((etat) => etats[etat]).join(", ")}`);
  const questions = document.querySelectorAll(".trancher:not(.fait)").length;
  if (questions > 2) oublis.push(`il pose ${questions} questions d'un coup : garde les deux qui font avancer`);
  if (!window.Calque) oublis.push("il ne charge pas calque/document.js : ses questions ne répondront pas");
  return oublis;
}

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

async function regarder(navigateur, depot, fichier, taille, sombre, image) {
  const hote = `${path.basename(depot)}.${path.basename(path.dirname(depot))}.example`.toLowerCase().replace(/[^a-z0-9.-]/g, "-");
  const defauts = new Set();
  const page = await navigateur.newPage({ viewport: taille, colorScheme: sombre ? "dark" : "light" });
  page.on("pageerror", (erreur) => defauts.add(`erreur : ${erreur.message.split("\n")[0]}`));
  page.on("console", (m) => {
    // Un fichier qui manque est déjà dit, avec son nom.
    if (m.type() === "error" && !m.text().startsWith("Failed to load resource")) defauts.add(`erreur : ${m.text().split("\n")[0].slice(0, 200)}`);
    // Le style des documents dit lui-même ce qu'une page fait de travers.
    if (m.type() === "warning" && m.location().url.endsWith("/calque/document.js")) defauts.add(m.text());
  });
  let servis = 0;
  let suitLaTeinte = false;
  await page.route(/^https?:/, (demande) => {
    const adresse = new URL(demande.request().url());
    if (adresse.host !== hote) {
      defauts.add(`vient d'internet, à mettre dans le dossier : ${adresse.origin}${adresse.pathname}`);
      return demande.abort();
    }
    const nom = decodeURIComponent(adresse.pathname).slice(1);
    // Le style est celui de Calque, quel que soit celui qui est dans le dépôt.
    const prete = STYLE && /(?:^|\/)calque\/([^/]+)$/.exec(nom);
    const chemin = prete && fs.existsSync(path.join(STYLE, prete[1])) ? path.join(STYLE, prete[1]) : path.join(depot, nom);
    if (!fs.existsSync(chemin) || !fs.statSync(chemin).isFile()) {
      // Le navigateur la demande de lui-même.
      if (nom !== "favicon.ico") defauts.add(`il manque « ${nom} »`);
      return demande.fulfill({ status: 404, body: "" });
    }
    servis += 1;
    const contenu = fs.readFileSync(chemin);
    if (/\.(html?|css|m?js)$/i.test(nom) && contenu.includes("prefers-color-scheme")) suitLaTeinte = true;
    return demande.fulfill({ body: contenu, contentType: SORTES[path.extname(nom).toLowerCase()] ?? "application/octet-stream" });
  });
  const attendus = new Set();
  let dernier = Date.now();
  page.on("request", (demande) => {
    // Un son ou un film reste ouvert tant que personne ne l'écoute : l'attendre prendrait quinze secondes à chaque fois.
    if (demande.resourceType() !== "media") attendus.add(demande);
  });
  for (const fin of ["requestfinished", "requestfailed"]) {
    page.on(fin, (demande) => {
      if (attendus.delete(demande)) dernier = Date.now();
    });
  }
  await page.goto(`https://${hote}/${fichier.split("/").map(encodeURIComponent).join("/")}`, { waitUntil: "load", timeout: 45000 });
  // Une page peut charger encore longtemps derrière son écran d'attente.
  const limite = Date.now() + 30000;
  while (attendus.size || Date.now() - dernier < 500) {
    if (Date.now() > limite) {
      defauts.add("elle charge encore après trente secondes");
      break;
    }
    await page.waitForTimeout(100);
  }
  await page.waitForTimeout(3000);
  const depasse = await page.evaluate(quiDepasse);
  if (depasse) defauts.add(depasse);
  const oublis = await page.evaluate(oublisDuDocument);
  const images = [`${image}.png`];
  await page.screenshot({ path: images[0] });
  // Une fois suffit pour lire la page jusqu'en bas.
  if (taille === TAILLES[0] && !sombre) {
    const haut = await page.evaluate(() => document.documentElement.scrollHeight);
    for (let y = taille.height; y < haut; y += MORCEAU) {
      images.push(`${image}-suite-${images.length}.png`);
      await page.screenshot({ path: images.at(-1), fullPage: true, clip: { x: 0, y, width: taille.width, height: Math.min(MORCEAU, haut - y) } });
    }
  }
  if (!sombre) for (const bande of await horsDAtteinte(page)) defauts.add(bande);
  await page.close();
  return { servis, suitLaTeinte, oublis, images, defauts: [...defauts] };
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
      for (const sombre of [false, true]) {
        const image = path.join(sortie, `page-${rang + 1}-${taille.width}${sombre ? "-sombre" : ""}`);
        const vu = await regarder(navigateur, depot, fichier, taille, sombre, image);
        mauvais += vu.defauts.length;
        const teinte = sombre ? ", en sombre" : vu.suitLaTeinte ? ", en clair" : "";
        console.log(`${fichier}, à ${taille.width} pixels de large${teinte}. Fichiers lus : ${vu.servis}. À corriger : ${vu.defauts.length || "rien"}.`);
        for (const defaut of vu.defauts) console.log(`  - ${defaut}`);
        for (const chemin of vu.images) console.log(`  image : ${chemin}`);
        if (taille === TAILLES[0] && !sombre) {
          if (!vu.oublis) console.log("  À savoir : sans le style des documents. C'est normal pour une scène du jeu ; pour un document, lis skill/document.md.");
          for (const oubli of vu.oublis ?? []) console.log(`  À savoir : ${oubli}.`);
        }
        // Une page qui ne regarde pas la teinte est la même en sombre.
        if (!vu.suitLaTeinte) break;
      }
    }
  }
  console.log("À savoir : seul le premier écran de chaque page a été ouvert. Si un clic en ouvre d'autres, essaie-les toi-même.");
  await navigateur.close();
  process.exitCode = mauvais ? 1 : 0;
}

main().catch((erreur) => {
  console.error(String(erreur.message ?? erreur).split("\n")[0]);
  process.exit(2);
});
