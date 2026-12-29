/* Les gestes communs à tous les documents de Calque : répondre, juger, écouter, voir en grand, lire un nombre.

   Ce fichier appartient à Calque, qui le remet à jour dans chaque document qu'il montre : une correction faite ici,
   dans un dépôt, disparaîtrait. Comment s'en servir : document.md, dans la skill.
   C'est un script ordinaire, posé à la fin de la page, juste avant le sien. Il donne « Calque » :
       const { $, $$, el } = Calque; */

window.Calque = (() => {
  const $ = (choix, ou = document) => ou.querySelector(choix);
  const $$ = (choix, ou = document) => [...ou.querySelectorAll(choix)];
  /* du HTML, en vrai morceau de page */
  const el = (html) => {
    const t = document.createElement('template');
    t.innerHTML = html.trim();
    return t.content.firstElementChild;
  };
  const echappe = (t) => String(t).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
  const enfonce = (b) => b.getAttribute('aria-pressed') === 'true';
  const calme = matchMedia('(prefers-reduced-motion: reduce)');

  /* ---------- les signes, du même trait que ceux de l'application : ic('joue'), ou data-ic="joue" sur un bouton ---------- */

  const PLEINS = {
    joue: 'M5 3.2v9.6a.6.6 0 0 0 .92.5l7.3-4.8a.6.6 0 0 0 0-1L5.92 2.7A.6.6 0 0 0 5 3.2Z',
    pause: 'M4.5 3h2.2v10H4.5zM9.3 3h2.2v10H9.3z',
  };
  const TRAITS = {
    avant: 'm10 3.5-4.5 4.5 4.5 4.5',
    coche: 'm3.5 8.5 3 3 6-7',
    ferme: 'm4 4 8 8M12 4l-8 8',
    fleche: 'M3 8h10M9 4l4 4-4 4',
    ouvre: 'M9.5 3H13v3.5M13 3 8.5 7.5M6.5 13H3V9.5M3 13l4.5-4.5',
    plus: 'M8 3.5v9M3.5 8h9',
    recommence: 'M13 8a5 5 0 1 1-1.6-3.7M13 2.6v2.6h-2.6',
    suivant: 'm6 3.5 4.5 4.5L6 12.5',
  };
  const ic = (nom) => `<svg class="i${PLEINS[nom] ? ' plein' : ''}" viewBox="0 0 16 16" aria-hidden="true"><path d="${PLEINS[nom] ?? TRAITS[nom]}"/></svg>`;

  /* ---------- la langue de la page : celle de <html lang="…"> ----------
     Calque connaît ces deux-là. Pour une autre, la page donne les mêmes mots avant ce script :
       window.MOTS_DE_CALQUE = { trancher: 'Per decidere', ... }. Ce qui manque reste en anglais. */

  const LANGUE = document.documentElement.lang || 'en';
  const MOTS = {
    en: {
      trancher: 'To decide', tranche: 'Decided', attend: 'Nothing changes before your answer.',
      repos: 'Your answer will be saved in your note.', repos_tous: 'Your answers will be saved in your note.',
      notee: 'Saved in your note.', notee_tous: 'Saved in your note.',
      dehors: 'Outside Calque, your answer is not saved. You will be able to copy it.', dehors_tous: 'Outside Calque, your answers are not saved. You will be able to copy them.',
      seule: 'Outside Calque, your answer is not saved.', seule_tous: 'Outside Calque, your answers are not saved.',
      copier: 'Copy my answer', copier_tous: 'Copy my answers', copie: 'Copied',
      efface: 'Clear all', change: 'Change my mind', remet: 'Put it back', facon: 'In your own words', sans_titre: 'Untitled',
      oui: 'Good', non: 'To change', deux_points: ': ',
      ecouter: 'Play', arreter: 'Stop', moment: 'Go to another moment',
      image: 'Large image', image_avant: 'Previous image', image_apres: 'Next image', image_ferme: 'Close the image',
      fiche_avant: 'Previous card', fiche_apres: 'Next card', fiche_ferme: 'Close the card',
    },
    fr: {
      trancher: 'À trancher', tranche: 'Tranché', attend: 'Rien ne change avant ta réponse.',
      repos: 'Ta réponse s’enregistrera dans ta note.', repos_tous: 'Tes réponses s’enregistreront dans ta note.',
      notee: 'C’est enregistré dans ta note.', notee_tous: 'C’est enregistré dans ta note.',
      dehors: 'Hors de Calque, ta réponse ne s’enregistre pas. Tu pourras la copier.', dehors_tous: 'Hors de Calque, tes réponses ne s’enregistrent pas. Tu pourras les copier.',
      seule: 'Hors de Calque, ta réponse ne s’enregistre pas.', seule_tous: 'Hors de Calque, tes réponses ne s’enregistrent pas.',
      copier: 'Copier ma réponse', copier_tous: 'Copier mes réponses', copie: 'Copié',
      efface: 'Tout effacer', change: 'Changer d’avis', remet: 'Remettre comme avant', facon: 'À ta façon', sans_titre: 'Sans titre',
      oui: 'Ça va', non: 'À changer', deux_points: ' : ',
      ecouter: 'Écouter', arreter: 'Arrêter', moment: 'Aller à un autre moment',
      image: 'Image en grand', image_avant: 'Image précédente', image_apres: 'Image suivante', image_ferme: 'Fermer l’image',
      fiche_avant: 'Fiche précédente', fiche_apres: 'Fiche suivante', fiche_ferme: 'Fermer la fiche',
    },
  };
  const M = { ...MOTS.en, ...MOTS[LANGUE.slice(0, 2).toLowerCase()], ...window.MOTS_DE_CALQUE };
  /* un nombre, écrit comme dans cette langue, et relu */
  const nombre = (v, chiffres = 1) => {
    try { return (+v).toLocaleString(LANGUE, { maximumFractionDigits: chiffres, numberingSystem: 'latn' }).replace('\u2212', '-'); } catch { return String(+v); }
  };
  const VIRGULE = nombre(1.5).replace(/\d/g, '') || '.';
  const relis = (t) => [...t].filter((c) => /[-\d]/.test(c) || c === VIRGULE).join('').replace(VIRGULE, '.');

  /* ---------- les espaces qu'on ne coupe pas : avant « : » et « ? », entre un nombre et son unité ---------- */

  const UNITES = 'm|cm|km|s|ms|min|h|px|ans?|fois|combats?|parties?';
  const colle = (t) => t
    .replace(/ (?=[:;?!»%€])/g, '\u00a0')
    .replace(/« /g, '«\u00a0')
    .replace(new RegExp(`(\\d) (?=(?:${UNITES})\\b)`, 'g'), '$1\u00a0')
    .replace(/(\d) (?=\d{3}(?!\d))/g, '$1\u202f');
  function espaces(n) {
    if (n.nodeType === 3) {
      const t = colle(n.data);
      if (t !== n.data) n.data = t;
    } else if (!/^(SCRIPT|STYLE|TEXTAREA|PRE|CODE)$/.test(n.nodeName)) {
      for (const x of n.childNodes) espaces(x);
    }
  }
  /* les mots d'un morceau de page, sans « Conseillé » ni les espaces qu'on vient de poser */
  const simple = (t) => t.replace(/[\s\u00a0\u202f]+/g, ' ').trim();
  function mots(n) {
    if (!n) return '';
    const c = n.cloneNode(true);
    for (const x of $$('.conseil, .etat, .champ, output, svg', c)) x.remove();
    return simple(c.textContent);
  }

  /* ==========================================================================================================
     Répondre. Ce que la personne choisit dans la page s'enregistre dans sa note, à droite dans Calque.
     Une question est une carte .trancher, ou une pièce qui porte data-question="Ce qu'on demande".
     Une réponse est un texte, mot pour mot : une ligne par chose choisie.
     Hors de Calque, dans un navigateur, rien ne s'enregistre : un bouton copie les réponses.
     ========================================================================================================== */

  const pont = window.chrome?.webview;      // absent dans un navigateur
  const dis = (message) => {
    try { pont?.postMessage(message); } catch { /* un Calque d'avant la version 0.8 n'écoute pas les pages */ }
  };
  const questions = [];
  const lignes = [];                        // les .suite : ce que devient la réponse, écrit sous la question
  let dites = new Map();                    // la question, et sa réponse
  let relie = false;                        // Calque nous a répondu : il sait recevoir

  /* chaque réponse, dans l'ordre des questions sur la page */
  function enOrdre() {
    questions.sort((a, b) => (a.ou.compareDocumentPosition(b.ou) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1));
    const rang = (nom) => { const i = questions.findIndex((q) => q.nom === nom); return i < 0 ? questions.length : i; };
    return [...dites].sort((a, b) => rang(a[0]) - rang(b[0])).map(([question, reponse]) => ({ question, reponse }));
  }
  function envoie() {
    dis({ calque: 'reponses', reponses: enOrdre() });
    suites();
  }

  /* pour une pièce que la page a inventée : repondre('La question', 'la réponse'). Sans réponse, on l'enlève. */
  function repondre(question, reponse) {
    const r = String(reponse ?? '').trim();
    if ((dites.get(question) ?? '') === r) return;
    if (r) dites.set(question, r); else dites.delete(question);
    envoie();
  }

  /* toutes les réponses de la page, comme Calque les redit à l'agent */
  async function copie(b) {
    const texte = [document.title, ...enOrdre().map((r) => `${r.question}\n→ ${r.reponse.replaceAll('\n', '\n→ ')}`)].filter(Boolean).join('\n\n');
    try { await navigator.clipboard.writeText(texte); } catch {
      const c = document.body.appendChild(el('<textarea style="position:fixed;opacity:0"></textarea>'));
      c.value = texte;
      c.select();
      document.execCommand('copy');
      c.remove();
      b.focus();
    }
    b.textContent = M.copie;
  }

  function suites() {
    for (const l of lignes) {
      const la = l.questions.some((q) => dites.has(q.nom)), etat = la ? (relie ? 'notee' : 'seule') : pont ? 'repos' : 'dehors';
      const phrase = `<span>${colle(M[l.questions.length > 1 ? `${etat}_tous` : etat])}</span>`;
      const copier = relie ? '' : `<button type="button" data-copie>${dites.size > 1 ? M.copier_tous : M.copier}</button>`;
      const html = la ? `${phrase}${copier}<button type="button">${l.effacer}</button>` : l.repos || phrase;
      if (l.html !== html || $('[data-copie]', l.ou)) l.ou.innerHTML = l.html = html;
    }
  }
  /* la ligne d'une question : celle que la page a écrite, ou une nouvelle, juste dessous. Les champs d'un formulaire
     se partagent la même, sous le dernier. */
  function ligne(q, ou, suite, effacer) {
    const avant = ou.matches('.demande') ? lignes.find((l) => l.ou === ou.previousElementSibling && l.questions[0].ou.matches('.champ')) : null;
    if (avant) {
      ou.after(avant.ou);
      avant.questions.push(q);
      avant.effacer = M.efface;
      return;
    }
    const repos = suite?.innerHTML.trim(), l = { ou: suite ?? el('<p class="suite"></p>'), questions: [q], repos, effacer, html: repos };
    if (!suite) (ou.nextElementSibling?.matches('[data-tout]') ? ou.nextElementSibling : ou).after(l.ou);
    l.ou.setAttribute('role', 'status');
    l.ou.addEventListener('click', (e) => {
      const b = e.target.closest('button');
      if (!b) return;
      if (b.hasAttribute('data-copie')) return copie(b);
      for (const x of l.questions.filter((y) => dites.has(y.nom))) {
        x.montre([]);
        repondre(x.nom, null);
        (x.ou.matches('.champ') ? x.ou : $('button, .champ, input', x.ou))?.focus();
      }
    });
    lignes.push(l);
  }

  /* lit : la réponse telle qu'elle est dans la page. montre : la remet dans la page, donnée ligne par ligne. */
  function question(ou, { nom, lit, montre, suite, effacer = 'Effacer', sous = ou }) {
    nom ||= M.sans_titre;
    if (questions.some((q) => q.nom === nom)) console.warn(`Deux questions s'appellent « ${nom} » : donne à l'une un autre data-question.`);
    const q = { ou, nom, montre, note: () => repondre(nom, lit()) };
    ligne(q, sous, suite, effacer);
    questions.push(q);
    if (dites.has(nom)) montre(dites.get(nom).split('\n'));
    suites();
    return q;
  }

  /* Calque redit ce qu'il sait à chaque ouverture de la page */
  pont?.addEventListener('message', ({ data }) => {
    if (data?.calque !== 'reponses') return;
    const avant = dites;
    relie = true;
    dites = new Map(data.reponses.map((r) => [r.question, r.reponse]));
    for (const q of questions) {
      if (avant.get(q.nom) !== dites.get(q.nom)) q.montre(dites.has(q.nom) ? dites.get(q.nom).split('\n') : []);
    }
    suites();
    dispatchEvent(new CustomEvent('reponses', { detail: Object.fromEntries(dites) }));
  });

  /* une saisie se note quand on s'arrête un instant, pas à chaque lettre */
  function quandOnEcrit(champ, note) {
    let attente = 0;
    champ.addEventListener('input', () => { clearTimeout(attente); attente = setTimeout(note, 350); });
    champ.addEventListener('blur', () => { clearTimeout(attente); note(); });
  }

  /* une carte .trancher, ou des .options seules : on touche une réponse, on la retouche pour l'enlever.
     data-plusieurs permet d'en garder plusieurs. Un .champ dans la carte laisse répondre à sa façon.
     La page écoute « tranche », dont detail est la value de la réponse, ou ses mots. */
  function trancher(T) {
    const carte = T.matches('.trancher'), O = $('.options', T) ?? T, libre = carte ? $('.champ', T) : null;
    const close = $('.close', T), ouverte = $('.ouverte', T);
    const plusieurs = O.hasAttribute('data-plusieurs'), options = () => $$('.option', O), dit = (o) => mots($('b', o) ?? o);
    if (carte && !$('.rubrique', T)) $('h2', T)?.before(el(`<p class="rubrique">${T.matches('.fait') ? M.tranche : M.trancher}</p>`));
    const rouvre = () => {
      if (!close || close.hidden) return;
      T.classList.remove('fait');
      $('.rubrique', T).textContent = M.trancher;
      close.hidden = true;
      if (ouverte) ouverte.hidden = false;
    };
    if (close) $('button', close)?.addEventListener('click', () => { rouvre(); (options().find(enfonce) ?? options()[0] ?? libre)?.focus(); });
    if (!options().length && !libre) return;

    const annonce = () => {
      const L = options().filter(enfonce).map((o) => o.value || dit(o));
      T.dispatchEvent(new CustomEvent('tranche', { detail: plusieurs ? L : L[0] ?? null, bubbles: true }));
    };
    const nom = T.dataset.question ?? O.dataset.question ?? mots($('h2', T));
    const q = question(T, {
      nom,
      effacer: M.change,
      suite: carte ? $$('.suite', T).find((s) => !s.closest('.close')) ?? (ouverte ?? T).appendChild(el(`<p class="suite">${M.attend}</p>`)) : null,
      lit: () => [...options().filter(enfonce).map(dit), libre?.value.trim()].filter(Boolean).join('\n'),
      montre: (lignes) => {
        if (lignes.length) rouvre();
        for (const o of options()) o.setAttribute('aria-pressed', lignes.includes(dit(o)));
        if (libre && libre !== document.activeElement) libre.value = lignes.filter((l) => !options().some((o) => dit(o) === l)).join('\n');
        annonce();
      },
    });
    if (libre) {
      if (!libre.hasAttribute('aria-label')) libre.setAttribute('aria-label', `${nom} ${M.facon}`);
      quandOnEcrit(libre, q.note);
    }
    O.addEventListener('click', (e) => {
      const o = e.target.closest('.option');
      if (!o) return;
      const oui = !enfonce(o);
      if (!plusieurs) for (const x of options()) x.setAttribute('aria-pressed', false);
      o.setAttribute('aria-pressed', oui);
      annonce();
      q.note();
    });
  }

  /* juger : un <span class="juge"> vide reçoit ses deux boutons. La page écoute « juge » : { nom, avis }.
     Dans une liste .a-juger qui porte data-question, le tout devient une réponse : « Ça va : … », « À changer : … ».
     Ailleurs dans la page, un .juge qui porte le data-nom d'une chose de la liste est le même : l'un change avec
     l'autre. Une fiche du même nom reçoit le sien toute seule. */
  const jugement = (J) => $$('button', J).find(enfonce)?.value ?? null;
  const marque = (J, avis) => { for (const b of $$('button', J)) b.setAttribute('aria-pressed', b.value === avis); };
  const annonce = (J) => J.dispatchEvent(new CustomEvent('juge', { detail: { nom: J.dataset.nom, avis: jugement(J) }, bubbles: true }));
  const memes = (J) => $$('.juge').filter((x) => x !== J && x.dataset.nom === J.dataset.nom && !(x.closest('.a-juger') && J.closest('.a-juger')));
  function juge(J) {
    const ligne = J.closest('[data-nom], li') ?? J.parentElement, liste = J.closest('.a-juger');
    const nom = J.dataset.nom = simple(ligne.dataset.nom ?? mots($('b', ligne) ?? ligne)), signes = { oui: 'coche', non: 'ferme' };
    if (liste && $$('.juge', liste).some((x) => x !== J && x.dataset.nom === nom)) console.warn(`Deux choses à juger s'appellent « ${nom} » : une seule réponse vaudrait pour les deux.`);
    const autre = memes(J)[0], disent = (liste ?? autre?.closest('.a-juger'))?.dataset;
    J.innerHTML = Object.keys(signes).map((v) => {
      const dit = disent?.[v] ?? (M[v]);
      return `<button type="button" value="${v}" aria-pressed="false" title="${echappe(dit)}" aria-label="${echappe(`${nom} : ${dit}`)}">${ic(signes[v])}</button>`;
    }).join('');
    J.addEventListener('click', (e) => {
      const b = e.target.closest('button');
      if (!b) return;
      marque(J, enfonce(b) ? null : b.value);
      for (const x of memes(J)) { marque(x, jugement(J)); annonce(x); }
      annonce(J);
    });
    if (autre) marque(J, jugement(autre));
    /* la page a réécrit sa liste : ce qui était jugé le reste */
    const q = questions.find((x) => x.ou === liste);
    if (q && dites.has(q.nom)) q.montre(dites.get(q.nom).split('\n'));
  }
  /* un bouton data-tout="La question de la liste" : tout ce qui n'est pas encore marqué est bon. Vide : toutes les listes. */
  document.addEventListener('click', (e) => {
    const question = e.target.closest('[data-tout]')?.dataset.tout;
    if (question == null) return;
    const listes = $$('.a-juger').filter((L) => !question || L.dataset.question === question);
    const restent = listes.flatMap((L) => $$('.juge', L)).filter((J) => !jugement(J));
    for (const J of restent) for (const x of [J, ...memes(J)]) marque(x, 'oui');
    for (const J of restent) annonce(J);
  });
  function aJuger(L) {
    const verdicts = [['oui', L.dataset.oui ?? M.oui], ['non', L.dataset.non ?? M.non]];
    const pris = (v) => $$('.juge', L).filter((J) => jugement(J) === v).map((J) => J.dataset.nom);
    const q = question(L, {
      nom: L.dataset.question,
      effacer: M.efface,
      lit: () => verdicts.map(([v, dit]) => [dit, pris(v)]).filter(([, noms]) => noms.length).map(([dit, noms]) => `${dit}${M.deux_points}${noms.join(', ')}`).join('\n'),
      montre: (lignes) => {
        const noms = verdicts.map(([v, dit]) => [v, `, ${lignes.find((l) => l.startsWith(dit + M.deux_points))?.slice(dit.length + M.deux_points.length) ?? ''}, `]);
        for (const J of $$('.juge', L)) {
          const avis = noms.find(([, dits]) => dits.includes(`, ${J.dataset.nom}, `))?.[0] ?? null;
          for (const x of [J, ...memes(J)]) marque(x, avis);
        }
      },
    });
    L.addEventListener('juge', q.note);
  }

  /* un curseur dit toujours sa valeur, avec data-unite. Avec data-question, celle qu'on laisse est la réponse. */
  function curseur(C) {
    const I = $('input', C), unite = C.dataset.unite ?? '', sortie = $('output', C) ?? C.appendChild(document.createElement('output'));
    const [bas, haut] = [+(I.min || 0), +(I.max || 100)], chiffres = (String(I.step).split('.')[1] ?? '').length;
    const dit = () => nombre(I.value, chiffres) + unite;
    const montre = () => {
      I.style.setProperty('--v', (I.value - bas) / (haut - bas) * 100);
      sortie.textContent = colle(dit());
    };
    I.addEventListener('input', montre);
    montre();
    if (!C.dataset.question) return;
    const q = question(C, {
      nom: C.dataset.question,
      effacer: M.remet,
      lit: () => simple(dit()),
      montre: ([ligne]) => {
        const v = ligne ? relis(ligne.slice(0, ligne.length - simple(unite ? `0${unite}` : '0').length + 1)) : I.defaultValue;
        if (v === I.value) return;
        I.value = v;
        I.dispatchEvent(new Event('input', { bubbles: true }));
      },
    });
    I.addEventListener('change', q.note);
  }

  /* un champ : celui d'une .demande, ou seul avec data-question */
  function champ(C) {
    const demande = C.closest('.demande'), liste = C.matches('select');
    const q = question(C, {
      nom: C.dataset.question ?? demande?.dataset.question ?? mots($('span', demande)),
      sous: demande ?? C,
      lit: () => (liste ? (C.value ? mots(C.selectedOptions[0]) : '') : C.value.trim()),
      montre: (lignes) => {
        if (liste) C.value = ([...C.options].find((o) => mots(o) === lignes[0]) ?? C.options[0])?.value ?? '';
        else if (C !== document.activeElement || !lignes.length) C.value = lignes.join('\n');
      },
    });
    if (liste) C.addEventListener('change', q.note); else quandOnEcrit(C, q.note);
  }

  /* ---------- .choix : ce qu'on regarde. La page écoute « choix », dont detail est la value du bouton ---------- */

  function prends(b) {
    const C = b.closest('.choix');
    for (const x of $$('button', C)) x.setAttribute('aria-pressed', x === b);
    C.dispatchEvent(new CustomEvent('choix', { detail: b.value, bubbles: true }));
  }
  function choix(C) {
    const pris = () => $$('button', C).find(enfonce), depart = pris();
    const q = question(C, {
      nom: C.dataset.question,
      lit: () => mots(pris()),
      montre: ([ligne]) => {
        const b = ligne ? $$('button', C).find((x) => mots(x) === ligne) : depart;
        if (b && b !== pris()) prends(b);
      },
    });
    C.addEventListener('click', (e) => { if (e.target.closest('button')) q.note(); });
  }
  document.addEventListener('click', (e) => {
    const b = e.target.closest('.choix button');
    if (b) prends(b);
  }, true);
  document.addEventListener('keydown', (e) => {              // les flèches passent d'un bouton à l'autre
    const b = e.target.closest?.('.choix button');
    if (!b || (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight')) return;
    const L = $$('button', b.closest('.choix')), n = L[(L.indexOf(b) + (e.key === 'ArrowRight' ? 1 : L.length - 1)) % L.length];
    n.focus();
    n.click();
    e.preventDefault();
  });

  /* ---------- écouter. Un seul son à la fois ---------- */

  let enCours = null;
  const minutes = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
  const bascule = (a) => { if (a.paused) a.play().catch(() => {}); else a.pause(); };
  function son(fichier, change) {
    const a = new Audio(fichier);
    a.preload = 'metadata';
    const suit = () => { change(a); if (!a.paused) requestAnimationFrame(suit); };
    a.addEventListener('play', () => { if (enCours !== a) enCours?.pause(); enCours = a; suit(); });
    a.addEventListener('ended', () => { a.currentTime = 0; });
    for (const quand of ['pause', 'loadedmetadata', 'seeked', 'error']) a.addEventListener(quand, () => change(a));
    return a;
  }
  /* <div class="lecteur" data-son="sons/pluie.mp3" data-nom="La pluie"></div> */
  function lecteur(L) {
    const nom = L.dataset.nom ?? '', suite = nom ? M.deux_points + nom : '';
    L.innerHTML = `<button type="button" class="bouton fort seul">${ic('joue')}</button>${nom ? `<span class="nom">${echappe(nom)}</span>` : ''}`
      + `<span class="fil"><button type="button" aria-label="${echappe(M.moment + suite)}"><i></i></button></span><span class="ou-est"></span>`;
    const [joue, fil] = $$('button', L), ou = $('.ou-est', L);
    let arrete = null;
    const a = son(L.dataset.son, () => {
      if (arrete !== a.paused) {
        arrete = a.paused;
        joue.innerHTML = ic(arrete ? 'joue' : 'pause');
        joue.setAttribute('aria-label', (arrete ? M.ecouter : M.arreter) + suite);
      }
      $('i', fil).style.setProperty('--p', a.duration ? a.currentTime / a.duration : 0);
      ou.textContent = a.error ? 'absent' : minutes(a.currentTime || a.duration || 0);
    });
    const va = (t) => { if (a.duration) a.currentTime = Math.max(0, Math.min(a.duration - .05, t)); };
    joue.setAttribute('aria-label', `Écouter${suite}`);
    joue.onclick = () => bascule(a);
    fil.onclick = (e) => {
      if (!e.detail) return bascule(a);                      // au clavier : comme le bouton
      const r = fil.getBoundingClientRect();
      va((e.clientX - r.left) / r.width * a.duration);
      if (a.paused) a.play().catch(() => {});
    };
    fil.onkeydown = (e) => {
      if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return;
      va(a.currentTime + (e.key === 'ArrowRight' ? 2 : -2));
      e.preventDefault();
    };
  }
  /* une réponse qui s'écoute : <button class="option" data-son="sons/a.mp3">. Son bouton est posé dessus */
  function reponseQuiSEcoute(o) {
    const nom = mots($('b', o)), boite = el('<div class="avec-son"></div>');
    const b = el(`<button type="button" class="bouton seul" aria-label="${echappe(`Écouter : ${nom}`)}">${ic('joue')}</button>`);
    o.replaceWith(boite);
    boite.append(o, b);
    let arrete = true;
    const a = son(o.dataset.son, () => {
      if (arrete === a.paused) return;
      arrete = a.paused;
      b.innerHTML = ic(arrete ? 'joue' : 'pause');
      b.setAttribute('aria-label', (arrete ? M.ecouter : M.arreter) + M.deux_points + nom);
    });
    b.onclick = () => bascule(a);
  }

  /* ---------- les dessins de nombres ---------- */

  /* la petite bulle qui suit la souris. bulle(null) la cache */
  let B = null;
  function bulle(html, x, y) {
    B ??= document.body.appendChild(el('<div class="bulle"></div>'));
    if (html == null) return B.classList.remove('la');
    if (B.dit !== html) B.innerHTML = B.dit = html;
    B.classList.add('la');
    const { width: l, height: h } = B.getBoundingClientRect();
    B.style.left = `${Math.max(8, x + 16 + l > innerWidth - 8 ? x - l - 16 : x + 16)}px`;
    B.style.top = `${Math.min(innerHeight - h - 8, Math.max(8, y - h / 2))}px`;
  }
  /* un dessin refait à la largeur qu'il a, pour que ses lettres gardent leur taille */
  function aLaLargeur(boite, dessine) {
    let avant = 0;
    new ResizeObserver(([e]) => {
      const l = Math.round(e.contentRect.width);
      if (l && l !== avant) dessine(avant = l);
    }).observe(boite);
  }
  /* le premier nombre rond qui couvre v : le haut d'un dessin */
  const rond = (v) => {
    const p = 10 ** Math.floor(Math.log10(v || 1));
    return p * [1, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10].find((k) => k * p >= v - 1e-9);
  };

  /* des courbes. Une seule est « ici » : la bleue, celle dont on parle. Chacune porte son nom au bout.
       Calque.courbes('#or', { x: ['Manche 1', 'Manche 2'], unite: ' pièces',
         series: [{ nom: 'Tout dépenser', valeurs: [5, 9], ici: true }, { nom: 'Économiser', valeurs: [5, 7] }] }); */
  function courbes(boite, { x, series, unite = '', min = 0, max, hauteur = 280, titre }) {
    const D = typeof boite === 'string' ? $(boite) : boite, n = Math.max(...series.map((s) => s.valeurs.length));
    const sommet = max ?? rond(Math.max(...series.flatMap((s) => s.valeurs))), grises = series.filter((s) => !s.ici);
    const couleur = (s) => (s.ici ? 'var(--bleu)' : `var(--serie-${Math.min(3, grises.indexOf(s) + 1)})`);
    const dit = (v) => (v == null ? '–' : nombre(v) + colle(unite));
    const fin = (s) => s.valeurs.findLastIndex((v) => v != null), auBout = (s) => `${s.nom}, ${dit(s.valeurs[fin(s)])}`;

    aLaLargeur(D, (L) => {
      const gauche = 14 + 7 * Math.max(dit(min).length, dit(sommet).length), droite = 20 + 7 * Math.max(...series.map((s) => auBout(s).length));
      const haut = 12, bas = hauteur - 32, X = (i) => gauche + (L - gauche - droite) * (n < 2 ? .5 : i / (n - 1));
      const Y = (v) => haut + (bas - haut) * (1 - (v - min) / (sommet - min || 1));
      let t = '';
      for (const v of [min, (min + sommet) / 2, sommet]) {
        t += `<line class="axe" x1="${gauche}" x2="${L - droite}" y1="${Y(v)}" y2="${Y(v)}"/><text x="0" y="${Y(v) + 4}">${v === sommet ? dit(v) : nombre(v)}</text>`;
      }
      /* les noms du bas : autant qu'il en tient, toujours le premier et le dernier */
      const large = 16 + 7 * Math.max(...x.map((m) => String(m).length)), pas = Math.max(1, Math.ceil((n - 1) * large / (L - gauche - droite)));
      x.forEach((m, i) => {
        if (i === n - 1 || (i % pas === 0 && n - 1 - i >= pas)) t += `<text x="${X(i)}" y="${hauteur - 8}" text-anchor="middle">${echappe(m)}</text>`;
      });
      /* deux courbes qui finissent au même endroit : leurs noms s'écartent */
      const noms = series.map((s) => ({ s, y: Y(s.valeurs[fin(s)]) })).sort((a, b) => a.y - b.y);
      for (let k = 1; k < noms.length; k++) noms[k].y = Math.max(noms[k].y, noms[k - 1].y + 17);
      for (let k = noms.length - 1, plafond = bas; k >= 0; k--) { noms[k].y = Math.min(noms[k].y, plafond); plafond = noms[k].y - 17; }
      for (const s of [...grises, ...series.filter((q) => q.ici)]) {
        const trait = s.valeurs.map((v, i) => (v == null ? '' : `${i && s.valeurs[i - 1] != null ? 'L' : 'M'}${X(i).toFixed(1)} ${Y(v).toFixed(1)}`)).join('');
        t += `<path d="${trait}" fill="none" stroke="${couleur(s)}" stroke-width="${s.ici ? 2.75 : 2}" stroke-linejoin="round" stroke-linecap="round"/>`
          + `<circle cx="${X(fin(s))}" cy="${Y(s.valeurs[fin(s)])}" r="${s.ici ? 4.5 : 3.5}" fill="${couleur(s)}"/>`
          + `<text class="fin${s.ici ? ' ici' : ''}" x="${X(fin(s)) + 12}" y="${noms.find((q) => q.s === s).y + 4.5}">${echappe(auBout(s))}</text>`;
      }
      D.innerHTML = `<svg class="courbe" viewBox="0 0 ${L} ${hauteur}" height="${hauteur}" role="img" aria-label="${echappe(titre ?? series.map(auBout).join(' ; '))}">`
        + `<line class="mire" y1="${haut}" y2="${bas}" visibility="hidden"/>${t}</svg>`;
      const mire = $('.mire', D);
      D.onpointerleave = () => { mire.setAttribute('visibility', 'hidden'); bulle(null); };
      D.onpointermove = (e) => {
        const r = D.getBoundingClientRect(), ici = e.clientX - r.left;
        if (ici > L - droite + 20) return D.onpointerleave();
        const i = Math.max(0, Math.min(n - 1, Math.round((ici - gauche) / (L - gauche - droite) * (n - 1))));
        for (const [a, v] of [['x1', X(i)], ['x2', X(i)], ['visibility', 'visible']]) mire.setAttribute(a, v);
        const rangees = [...series].sort((a, b) => (b.valeurs[i] ?? -Infinity) - (a.valeurs[i] ?? -Infinity));
        bulle(`<b>${echappe(x[i] ?? '')}</b>${rangees.map((s) => `<div><span>${echappe(s.nom)}</span><i>${dit(s.valeurs[i])}</i></div>`).join('')}`, r.left + X(i), e.clientY);
      };
    });
  }

  /* ---------- ce qui bouge ----------
     anime : dessine(crayon, largeur, hauteur, temps, durée depuis la dernière image). Rien ne tourne quand on ne la
     voit pas. Si Windows demande moins de mouvement, l'image est dessinée une fois, avec une durée de 0. */
  function anime(toile, dessine) {
    const c = toile.getContext('2d');
    let L = 0, H = 0, vu = false, avant = 0, tour = 0;
    const image = (t) => {
      const fixe = calme.matches || document.hidden || !vu, d = fixe ? 0 : Math.min(.05, Math.max(.001, (t - avant) / 1000));
      avant = t;
      dessine(c, L, H, fixe ? 0 : t / 1000, d);
      tour = fixe ? 0 : requestAnimationFrame(image);
    };
    const redessine = () => { cancelAnimationFrame(tour); if (L && H) tour = requestAnimationFrame(image); };
    new ResizeObserver(([e]) => {
      const k = Math.min(2, devicePixelRatio || 1);
      L = e.contentRect.width; H = e.contentRect.height;
      toile.width = L * k; toile.height = H * k;
      c.setTransform(k, 0, 0, k, 0, 0);
      redessine();
    }).observe(toile);
    new IntersectionObserver(([e]) => { vu = e.isIntersecting; redessine(); }).observe(toile);
    document.addEventListener('visibilitychange', redessine);
    calme.addEventListener('change', redessine);
    return { redessine };
  }
  /* ce qui tombe devant une image : des feuilles, de la neige, de la pluie, de la cendre */
  function tombe(toile, { nombre = 40, dessine, bouge }) {
    const G = Array.from({ length: nombre }, () => ({ x: Math.random(), y: Math.random(), z: .4 + Math.random() * .6, a: Math.random() * 7, v: Math.random() }));
    return anime(toile, (c, L, H, t, d) => {
      c.clearRect(0, 0, L, H);
      for (const g of G) {
        bouge(g, d, t);
        if (g.y > 1.08) { g.y = -.08; g.x = Math.random(); }
        g.x = (g.x + 1.1) % 1.1;
        c.save();
        c.translate(g.x * L * 1.1 - L * .05, g.y * H);
        dessine(c, g, t);
        c.restore();
      }
    });
  }

  /* ---------- voir en grand : on touche une .vignette, les flèches passent à la suivante, Échap referme ---------- */

  const passe = (quoi) => ['avant', 'suivant'].map((s, i) => `<button type="button" class="bouton seul" data-va="${i ? 1 : -1}" aria-label="${M[`${quoi}_${i ? 'apres' : 'avant'}`]}">${ic(s)}</button>`).join('');
  let G = null, vues = [], vue = 0;
  function enGrand(i) {
    vue = (i + vues.length) % vues.length;
    const v = vues[vue], image = $('img', v), b = $('b', v);
    G.innerHTML = `<img src="${echappe(v.dataset.grand || image.getAttribute('src'))}" alt="${echappe(image.alt || mots(b))}"><div class="bas"><p><b>${b?.innerHTML ?? ''}</b> ${$('i', v)?.innerHTML ?? ''}</p>`
      + `${vues.length > 1 ? passe('image') : ''}<button type="button" class="bouton seul" data-va="0" aria-label="${M.image_ferme}">${ic('ferme')}</button></div>`;
  }
  document.addEventListener('click', (e) => {
    const v = e.target.closest('.vignette');
    if (!v) return;
    if (!G) {
      G = document.body.appendChild(el(`<dialog class="grand" tabindex="-1" aria-label="${M.image}"></dialog>`));
      G.addEventListener('click', (x) => {
        const va = x.target.closest('[data-va]')?.dataset.va;
        if (x.target === G || va === '0') G.close(); else if (va) { enGrand(vue + +va); G.focus(); }
      });
    }
    vues = $$('.vignette', v.closest('.galerie') ?? v.parentElement);
    enGrand(vues.indexOf(v));
    G.showModal();
    G.focus();
  });

  /* ---------- la fiche d'une chose, qu'un bouton data-fiche="geant" ouvre. Les flèches passent à la suivante ----------
       Calque.fiches([{ id: 'geant', sur: 'Unité rare', nom: 'Le géant', dit: 'Il frappe trois cases à la fois.', image: 'images/geant.webp',
         fond: 'images/plaine.webp', faits: [['Vie', '900']], bas: '<span class="etat propose">Le dessin</span>' }]); */
  let F = null, fichier = [], fiche = 0;
  function montreFiche(i) {
    fiche = (i + fichier.length) % fichier.length;
    const f = fichier[fiche], si = (a, html) => (a ? html : '');
    F.innerHTML = `<div class="fiche"><div class="vue">${si(f.fond, `<img src="${echappe(f.fond)}" alt="">`)}${si(f.image, `<img${f.pleine ? '' : ' class="lui"'} src="${echappe(f.image)}" alt="${echappe(f.nom)}">`)}</div>`
      + `<div class="mots">${si(f.sur, `<p class="sur">${f.sur}</p>`)}<h2 id="nom-de-la-fiche">${f.nom}</h2>${si(f.dit, `<p class="dit">${f.dit}</p>`)}`
      + `${si(f.faits?.length, `<dl class="faits">${(f.faits ?? []).map(([a, b]) => `<div><dt>${a}</dt><dd>${b}</dd></div>`).join('')}</dl>`)}`
      + `<div class="bas"><span>${f.bas ?? ''}</span>${fichier.length > 1 ? passe('fiche') : ''}</div></div>`
      + `<button type="button" class="bouton seul fermer" data-va="0" aria-label="${M.fiche_ferme}">${ic('ferme')}</button></div>`;
    const nom = simple(mots($('h2', F)));
    if (!$('.juge', F) && $$('.a-juger .juge').some((J) => J.dataset.nom === nom)) {
      $('.bas > span', F).prepend(el(`<span class="juge" data-nom="${echappe(nom)}"></span>`));
    }
    F.scrollTop = 0;
  }
  function fiches(liste) {
    fichier = liste;
    if (F) return;
    F = document.body.appendChild(el('<dialog tabindex="-1" aria-labelledby="nom-de-la-fiche"></dialog>'));
    F.addEventListener('click', (e) => {
      const va = e.target.closest('[data-va]')?.dataset.va;
      if (e.target === F || va === '0') F.close(); else if (va) { montreFiche(fiche + +va); $(`[data-va="${va}"]`, F).focus(); }
    });
    document.addEventListener('click', (e) => {
      const b = e.target.closest('[data-fiche]'), i = b ? fichier.findIndex((f, k) => String(f.id ?? k) === b.dataset.fiche) : -1;
      if (i < 0) return;
      montreFiche(i);
      if (!F.open) F.showModal();
      F.focus();
      F.scrollTop = 0;                                       // s'ouvrir déroule jusqu'à son premier bouton
    });
  }
  document.addEventListener('keydown', (e) => {
    const pas = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!pas) return;
    if (G?.open && vues.length > 1) enGrand(vue + pas);
    else if (F?.open && fichier.length > 1) { montreFiche(fiche + pas); F.focus(); }
  });

  /* ---------- ce que l'on ajoute à chaque pièce, au départ, puis à chaque morceau que la page écrit ---------- */

  const PIECES = {
    '[data-ic]': (x) => x.insertAdjacentHTML('afterbegin', ic(x.dataset.ic)),
    '.option': (o) => {
      o.type = 'button';
      if (!o.hasAttribute('aria-pressed')) o.setAttribute('aria-pressed', false);
      if (!$('.rond', o)) ($('b', o) ?? o.firstElementChild)?.before(el('<span class="rond"></span>'));
    },
    '.option[data-son]': reponseQuiSEcoute,
    '.trancher': trancher,
    '.options[data-question]': (O) => { if (!O.closest('.trancher')) trancher(O); },
    '.juge': juge,
    '.a-juger[data-question]': aJuger,
    '.curseur': curseur,
    '.demande .champ, .champ[data-question]': (C) => { if (!C.closest('.trancher')) champ(C); },
    '.choix[data-question]': choix,
    '.lecteur[data-son]': lecteur,
  };
  const faites = new WeakMap();
  function habille(n) {
    if (n.nodeType !== 1 && n.nodeType !== 3) return;
    espaces(n);
    if (n.nodeType === 3 || !n.isConnected) return;
    for (const [quoi, ajoute] of Object.entries(PIECES)) {
      for (const x of [...(n.matches(quoi) ? [n] : []), ...$$(quoi, n)]) {
        if (!faites.has(x)) faites.set(x, new Set());
        if (faites.get(x).has(quoi)) continue;
        faites.get(x).add(quoi);
        ajoute(x);
      }
    }
  }
  habille(document.body);
  new MutationObserver((M) => { for (const m of M) for (const n of m.addedNodes) habille(n); }).observe(document.body, { childList: true, subtree: true });

  /* la largeur de la page sans sa barre : une .bande va ainsi d'un bord à l'autre */
  const racine = document.documentElement;
  new ResizeObserver(() => racine.style.setProperty('--page', `${racine.clientWidth}px`)).observe(racine);

  dis({ calque: 'lire' });

  return { $, $$, el, ic, habille, repondre, reponse: (q) => dites.get(q) ?? null, bulle, aLaLargeur, courbes, anime, tombe, fiches };
})();
