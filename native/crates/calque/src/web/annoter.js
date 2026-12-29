/* Une note sur n'importe quel bloc d'une page.

   Calque ajoute ce programme à chaque page qu'il montre, quel que soit l'agent qui l'a écrite : la page n'a rien à
   prévoir. Sous la souris, un bloc (un paragraphe, une ligne de tableau, une image…) propose « Note ». Le clic est dit
   à Calque, qui ouvre la note dans sa colonne de droite ; il renvoie la liste des blocs annotés, et chacun porte ici
   son numéro. Rien de ce qui est dessiné n'entre dans la page elle-même : tout vit dans un coin à part (shadow DOM).

   Ce qui se dit (web.rs) :
     vers Calque : lire ; annoter { bloc: { ancre, extrait, section, rang } }
     de Calque   : notes { notes: [{ numero, ancre, extrait }], ici } ; aller { ancre, extrait } ou aller { question } */
(() => {
  const pont = window.chrome?.webview;
  if (!pont || window !== window.top || !location.hostname.endsWith('.example') || window[Symbol.for('calque.notes')]) return;
  window[Symbol.for('calque.notes')] = true;

  const ATTENTE = 140;                       // avant de proposer : la souris ne fait souvent que passer
  const ENTIERS = 'tr, li, figure, blockquote, label, button, [role="button"], [data-bloc]';
  const SIMPLES = 'h1, h2, h3, h4, h5, h6, p, pre, dt, dd, summary, picture, img, video, svg, canvas';

  const mots = (texte) => (texte ?? '').replace(/\s+/g, ' ').trim();
  const court = (texte, max) => (texte.length > max ? `${texte.slice(0, max - 1).trimEnd()}…` : texte);
  const lettres = (texte) => (texte ?? '').replace(/[^\p{L}\p{N}]/gu, '').toLowerCase();

  /* ---------- quel bloc est sous la souris ---------- */

  const tient = (e) => {
    const r = e.getBoundingClientRect();
    return r.width >= 24 && r.height >= 12 && r.height <= innerHeight * 0.85;
  };
  function blocDe(cible) {
    if (!(cible instanceof Element) || cible === document.body || cible === document.documentElement) return null;
    // Un dessin en SVG se prend entier, pas trait par trait.
    const dessin = cible.closest('svg');
    let bloc = (dessin ?? cible).closest(SIMPLES);
    // Une petite icône n'est pas un bloc : c'est ce qui la porte.
    if (bloc?.matches('svg, img') && bloc.getBoundingClientRect().height < 40) bloc = bloc.parentElement;
    if (!bloc) {
      // Une page écrite autrement : l'élément le plus proche qui a du texte à lui.
      for (let e = cible; e && e !== document.body; e = e.parentElement) {
        if ([...e.childNodes].some((n) => n.nodeType === 3 && mots(n.data))) { bloc = e; break; }
      }
    }
    while (bloc && bloc !== document.body && !bloc.matches('img, svg, video, canvas') && getComputedStyle(bloc).display.startsWith('inline')) {
      bloc = bloc.parentElement;
    }
    // Un petit bouton n'est pas un bloc non plus ; une grande option à choisir, si.
    const petit = (bloc ?? cible).closest('button, [role="button"], label');
    if (petit && petit.getBoundingClientRect().height < 44) bloc = petit.parentElement;
    const entier = (bloc ?? cible).closest(ENTIERS);
    if (entier && tient(entier)) bloc = entier;
    return bloc && bloc !== document.body && tient(bloc) ? bloc : null;
  }

  /* ---------- le nommer, et le retrouver ---------- */

  function ancreDe(bloc) {
    const pas = [];
    for (let e = bloc; e && e !== document.documentElement; e = e.parentElement) {
      if (e.id && document.querySelectorAll(`#${CSS.escape(e.id)}`).length === 1) { pas.unshift(`#${CSS.escape(e.id)}`); break; }
      if (e === document.body) { pas.unshift('body'); break; }
      pas.unshift(`${e.localName}:nth-child(${[...e.parentElement.children].indexOf(e) + 1})`);
    }
    return pas.join('>');
  }
  function extraitDe(bloc) {
    if (bloc.matches('tr')) return court([...bloc.cells].map((c) => mots(c.innerText)).filter(Boolean).join(' · '), 200);
    const texte = mots(bloc.innerText);
    if (texte) return court(texte, 200);
    const image = bloc.matches('img') ? bloc : bloc.querySelector('img');
    return court(mots(image?.alt || bloc.getAttribute('aria-label') || bloc.querySelector('title')?.textContent)
      || (bloc.matches('video') ? 'Video' : 'Image'), 200);
  }
  function sectionDe(bloc) {
    let avant = '';
    for (const titre of document.querySelectorAll('h1, h2, h3')) {
      if (titre === bloc || titre.contains(bloc) || bloc.contains(titre)) break;
      if (!(titre.compareDocumentPosition(bloc) & Node.DOCUMENT_POSITION_FOLLOWING)) break;
      avant = mots(titre.innerText) || avant;
    }
    return court(avant, 120);
  }
  const decrire = (bloc) => ({
    ancre: ancreDe(bloc), extrait: extraitDe(bloc), section: sectionDe(bloc),
    rang: [...document.querySelectorAll('*')].indexOf(bloc),
  });

  const trouves = new Map();                 // l'ancre, et son bloc
  function trouver({ ancre, extrait }) {
    const deja = trouves.get(ancre);
    if (deja?.isConnected) return deja;
    let bloc = null;
    try { bloc = document.querySelector(ancre); } catch { /* une ancre d'une autre version */ }
    // La page a pu changer d'elle-même : les mots passent avant la place.
    const dit = lettres(extrait), pareil = (e) => lettres(e.textContent).startsWith(dit);
    if (dit && bloc?.textContent.trim() && !pareil(bloc)) {
      bloc = [...document.querySelectorAll(`${ENTIERS}, ${SIMPLES}`)].find(pareil) ?? bloc;
    }
    if (bloc) trouves.set(ancre, bloc);
    return bloc;
  }

  /* ---------- le dessin, dans son coin ---------- */

  const hote = document.createElement('calque-notes');
  hote.style.cssText = 'all:initial;position:absolute;left:0;top:0;width:0;height:0;z-index:2147483647;pointer-events:none';
  const coin = hote.attachShadow({ mode: 'open' });
  coin.innerHTML = `<style>
    :host { --bleu: #7fa9e6; }
    @media print { .cadre, button { display: none !important; } }
    .cadre { position: absolute; border-radius: 8px; box-sizing: border-box; pointer-events: none; }
    .note { background: color-mix(in srgb, var(--bleu) 9%, transparent); border: 1px solid color-mix(in srgb, var(--bleu) 34%, transparent); }
    .note.ici { background: color-mix(in srgb, var(--bleu) 14%, transparent); border: 1.5px solid var(--bleu); }
    .survol { background: rgb(128 128 140 / .07); border: 1px solid rgb(128 128 140 / .3); opacity: 0; transition: opacity .12s; }
    .survol.la { opacity: 1; }
    button { all: unset; position: absolute; box-sizing: border-box; pointer-events: auto; cursor: pointer; white-space: nowrap;
      font: 600 11px/20px Geist, 'Segoe UI', system-ui, sans-serif; user-select: none; }
    button:focus-visible { outline: 2px solid var(--bleu); outline-offset: 2px; }
    .numero { min-width: 20px; height: 20px; padding: 0 5px; border-radius: 10px 10px 10px 3px; background: var(--bleu); color: #0e1420; text-align: center;
      box-shadow: 0 1px 4px rgb(0 0 0 / .25); }
    .ajouter { display: flex; align-items: center; gap: 6px; height: 28px; padding: 0 11px 0 9px; border-radius: 14px; font-weight: 500; font-size: 12px;
      background: #18181b; color: #fff; box-shadow: 0 3px 12px rgb(0 0 0 / .3); opacity: 0; visibility: hidden; transform: translateY(2px); transition: opacity .12s, transform .12s; }
    .ajouter.la { opacity: 1; visibility: visible; transform: none; }
    @media (prefers-color-scheme: dark) { .ajouter { background: #ededef; color: #18181b; box-shadow: 0 3px 12px rgb(0 0 0 / .45); } }
    @media (prefers-reduced-motion: reduce) { .survol, .ajouter { transition: none; } }
    svg { width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
  </style><div class="cadre survol"></div><div class="notes"></div>
  <button class="ajouter" aria-label="Add a note here"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M21 11.500a8.500 8.500 0 0 1-12.300 7.600L3 21l1.900-5.700A8.500 8.500 0 1 1 21 11.500z"/><path d="M12.500 8.500v6M9.500 11.500h6"/></svg>Note</button>`;
  const survol = coin.querySelector('.survol'), ajouter = coin.querySelector('.ajouter'), boite = coin.querySelector('.notes');

  let notes = [], ici = null, vise = null, pret = false;

  /* la place d'un bloc, avec un peu d'air. Rien, s'il est caché (un onglet, un détail replié). */
  function place(bloc) {
    if (!bloc?.isConnected || !bloc.checkVisibility()) return null;
    const r = bloc.getBoundingClientRect();
    if (!r.width || !r.height) return null;
    const m = 6, v = 3, o = hote.getBoundingClientRect();
    const gauche = Math.max(r.left - m, 2), droite = Math.min(r.right + m, document.documentElement.clientWidth - 2);
    return { x: gauche - o.left, y: r.top - v - o.top, l: droite - gauche, h: r.height + 2 * v, haut: r.top - v, decale: o.top };
  }
  const poser = (e, p) => Object.assign(e.style, { left: `${p.x}px`, top: `${p.y}px`, width: `${p.l}px`, height: `${p.h}px` });

  function dessiner() {
    for (const n of notes) {
      const p = place(trouver(n));
      n.cadre.hidden = n.bouton.hidden = !p;
      n.cadre.style.display = n.bouton.style.display = p ? '' : 'none';
      if (!p) continue;
      poser(n.cadre, p);
      n.cadre.classList.toggle('ici', n.ancre === ici);
      Object.assign(n.bouton.style, { left: `${p.x + p.l - 14}px`, top: `${Math.max(p.y - 8, -p.decale + 2)}px` });
    }
    const p = vise && place(vise);
    survol.classList.toggle('la', !!p && pret);
    ajouter.classList.toggle('la', !!p && pret);
    if (p) {
      poser(survol, p);
      // Posé sur le bord du haut, pour ne pas couvrir le texte ; ou dedans, si ce bord n'est pas à l'écran.
      const y = Math.max(p.haut - 21, 4);
      Object.assign(ajouter.style, { left: `${Math.max(p.x + p.l - ajouter.offsetWidth - 14, 0)}px`, top: `${y - p.decale}px` });
    }
  }
  let prevu = 0;
  const redessiner = () => { prevu ||= requestAnimationFrame(() => { prevu = 0; dessiner(); }); };

  function montrer(recues, ou) {
    ici = ou;
    boite.replaceChildren();
    notes = recues.map((n) => {
      const cadre = document.createElement('div'), bouton = document.createElement('button');
      cadre.className = 'cadre note';
      bouton.className = 'numero';
      bouton.textContent = n.numero;
      bouton.setAttribute('aria-label', `Note ${n.numero}: ${n.extrait}`);
      bouton.addEventListener('click', () => { const bloc = trouver(n); if (bloc) annoter(bloc, n); });
      boite.append(cadre, bouton);
      return { ...n, cadre, bouton };
    });
    redessiner();
  }

  /* ---------- les gestes ---------- */

  // Un bloc déjà annoté garde le nom sous lequel Calque le connaît.
  const annoter = (bloc, connu) => pont.postMessage({ calque: 'annoter', bloc: connu
    ? { ancre: connu.ancre, extrait: connu.extrait } : decrire(bloc) });
  let attente = 0, dernier = null;
  function viser(bloc) {
    if (bloc === vise) return;
    clearTimeout(attente);
    pret = false;
    vise = bloc && !notes.some((n) => trouver(n) === bloc) ? bloc : null;
    if (vise) attente = setTimeout(() => { pret = true; redessiner(); }, ATTENTE);
    redessiner();
  }
  addEventListener('pointermove', (e) => {
    // La page joue avec la souris, ou on sélectionne du texte : ce n'est pas le moment.
    if (e.pointerType !== 'mouse' || e.buttons || document.pointerLockElement || document.fullscreenElement) return viser(null);
    if (e.composedPath()[0] === dernier) return;
    dernier = e.composedPath()[0];
    if (!e.composedPath().includes(hote)) viser(blocDe(e.target));
  }, { capture: true, passive: true });
  document.addEventListener('pointerleave', () => { dernier = null; viser(null); });
  ajouter.addEventListener('click', () => { const bloc = vise; viser(null); if (bloc) annoter(bloc); });

  let cible = null;                          // où l'on allait, tant que la page n'a pas fini d'arriver
  function aller(bloc) {
    if (!bloc) return;
    cible = document.readyState === 'complete' ? null : bloc;
    for (let d = bloc.closest('details'); d; d = d.parentElement?.closest('details')) d.open = true;
    const doux = !matchMedia('(prefers-reduced-motion: reduce)').matches;
    bloc.scrollIntoView({ block: 'center', behavior: doux ? 'smooth' : 'auto' });
    redessiner();
  }
  const laQuestion = (nom) => document.querySelector(`[data-question="${CSS.escape(nom)}"]`)
    ?? [...document.querySelectorAll('h1, h2, h3, h4, label, legend, .demande span')].find((e) => mots(e.textContent) === mots(nom));

  pont.addEventListener('message', ({ data }) => {
    if (data?.calque === 'notes') montrer(data.notes, data.ici);
    if (data?.calque === 'aller') aller(data.question ? laQuestion(data.question) : trouver(data));
  });

  function commencer() {
    document.documentElement.append(hote);
    addEventListener('resize', redessiner);
    addEventListener('scroll', () => { dernier = null; redessiner(); }, { capture: true, passive: true });
    addEventListener('load', () => { if (cible?.isConnected) cible.scrollIntoView({ block: 'center' }); cible = null; });
    for (const geste of ['wheel', 'pointerdown', 'keydown']) addEventListener(geste, () => { cible = null; }, { capture: true, passive: true });
    addEventListener('load', redessiner, true);          // une image qui arrive pousse ce qui la suit
    document.addEventListener('transitionend', redessiner, true);
    new ResizeObserver(redessiner).observe(document.body);
    new MutationObserver(() => {
      if (!hote.isConnected) document.documentElement.append(hote);
      if (notes.length || vise) redessiner();
    }).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'open', 'hidden', 'style'] });
    pont.postMessage({ calque: 'lire' });
  }
  if (document.readyState === 'loading') addEventListener('DOMContentLoaded', commencer, { once: true }); else commencer();
})();
