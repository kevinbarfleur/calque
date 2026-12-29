//! Le moteur de pages de Windows, dans une fenêtre à lui.
//!
//! Tout se passe sur un seul fil d'exécution : il crée la fenêtre, y met le moteur, et suit les
//! ordres de Calque, qui arrivent dans une file. Un message réveille le fil à chaque ordre.
//!
//! Le moteur est déjà sur l'ordinateur ; seul le petit programme qui le trouve,
//! `WebView2Loader.dll`, voyage avec Calque (`native/webview2`). Il est écrit à côté des réglages au
//! premier besoin, pour que Calque reste un seul fichier.

use super::{Chez, Dit, Etat, Evenement, Ordre, Raccourci, Teintes};
use live::ScreenRect;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DocumentTitleChangedEventHandler,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, ProcessFailedEventHandler, WebMessageReceivedEventHandler,
    take_pwstr,
};
use windows::Win32::Foundation::{
    COLORREF, E_POINTER, HMODULE, HWND, LPARAM, LRESULT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, HDC};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    IDC_ARROW, LoadCursorW, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SW_HIDE, SW_SHOWNA,
    SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SetForegroundWindow,
    SetWindowPos, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_APP, WM_DESTROY, WM_ERASEBKGND,
    WM_MOVE, WM_SETFOCUS, WM_SIZE, WNDCLASSW, WS_CLIPCHILDREN, WS_POPUP,
};
use windows::core::{BOOL, HRESULT, HSTRING, Interface as _, PCWSTR, PWSTR, Result, s, w};

/// Le programme qui trouve le moteur de Windows. Sa licence est à côté de lui.
const CHARGEUR: &[u8] = include_bytes!("../../../../webview2/WebView2Loader.dll");
/// Les notes sur les blocs, ajoutées à chaque page.
const ANNOTER: &str = include_str!("annoter.js");
/// Réveille le fil : des ordres l'attendent.
const DES_ORDRES: u32 = WM_APP + 1;

type CreerLEnvironnement = unsafe extern "system" fn(
    PCWSTR,
    PCWSTR,
    *mut core::ffi::c_void,
    *mut core::ffi::c_void,
) -> HRESULT;

type EtatPartage = Arc<Mutex<Etat>>;

fn noter(etat: &EtatPartage, nouveau: Etat) {
    if let Etat::Rate(raison) | Etat::Absent(raison) = &nouveau {
        log::error!("page: {raison}");
    }
    let mut etat = etat.lock().unwrap_or_else(PoisonError::into_inner);
    // Sans moteur, aucune page ne réussira.
    if !matches!(*etat, Etat::Absent(_)) {
        *etat = nouveau;
    }
}

pub struct Moteur {
    ordres: Sender<Ordre>,
    /// La fenêtre du moteur, zéro tant qu'elle n'existe pas.
    fenetre: Arc<AtomicIsize>,
    etat: EtatPartage,
    /// Où en est le film ou le morceau, en millisecondes.
    moment: Arc<AtomicU64>,
}

impl Moteur {
    pub fn demarrer(
        proprietaire: isize,
        profil: PathBuf,
        muet: bool,
        prevenir: impl Fn(Evenement) + Send + 'static,
    ) -> Self {
        let (ordres, a_faire) = channel();
        let fenetre = Arc::new(AtomicIsize::new(0));
        let etat = Arc::new(Mutex::new(Etat::Ouverture));
        let moment = Arc::new(AtomicU64::new(0));
        let lance = std::thread::Builder::new().name("page".into()).spawn({
            let (fenetre, etat, moment) = (fenetre.clone(), etat.clone(), moment.clone());
            move || {
                let demande = Demande {
                    proprietaire: HWND(proprietaire as _),
                    muet,
                    moment,
                    prevenir: Box::new(prevenir),
                };
                if let Err(erreur) = tourner(demande, &profil, a_faire, &fenetre, etat.clone()) {
                    noter(&etat, Etat::Absent(dire(&erreur)));
                }
                fenetre.store(0, Ordering::SeqCst);
            }
        });
        if let Err(erreur) = lance {
            noter(&etat, Etat::Absent(erreur.to_string()));
        }
        Self {
            ordres,
            fenetre,
            etat,
            moment,
        }
    }

    pub fn ordonner(&self, ordre: Ordre) {
        // L'ordre d'abord, le réveil ensuite : le fil vide sa file dès que sa fenêtre existe, donc un
        // ordre arrivé trop tôt pour le réveiller n'est pas perdu.
        if self.ordres.send(ordre).is_err() {
            return;
        }
        let fenetre = self.fenetre.load(Ordering::SeqCst);
        if fenetre != 0 {
            let _ =
                unsafe { PostMessageW(Some(HWND(fenetre as _)), DES_ORDRES, WPARAM(0), LPARAM(0)) };
        }
    }

    /// Une autre page est demandée : l'échec de la précédente ne compte plus, ni où elle en était.
    pub fn recommencer(&self) {
        noter(&self.etat, Etat::Ouverture);
        self.moment.store(0, Ordering::Relaxed);
    }

    pub fn rater(&self, raison: String) {
        noter(&self.etat, Etat::Rate(raison));
    }

    /// Où en est le film ou le morceau, en secondes.
    pub fn moment(&self) -> f64 {
        self.moment.load(Ordering::Relaxed) as f64 / 1000.
    }

    pub fn etat(&self) -> Etat {
        self.etat
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Une erreur de Windows, en une ligne.
fn dire(erreur: &windows::core::Error) -> String {
    format!("{} ({:#010x})", erreur.message().trim(), erreur.code().0)
}

/// Ce que Calque dit une fois pour toutes.
struct Demande {
    /// Sa fenêtre.
    proprietaire: HWND,
    muet: bool,
    moment: Arc<AtomicU64>,
    prevenir: Box<dyn Fn(Evenement)>,
}

/// Ce que le fil retient. Chaque champ se prend et se rend tout de suite : Windows rappelle la
/// fenêtre au milieu de presque tout ce qu'on lui demande.
struct Hote {
    fenetre: Cell<HWND>,
    ordres: Receiver<Ordre>,
    etat: EtatPartage,
    demande: Demande,
    controleur: RefCell<Option<ICoreWebView2Controller>>,
    vue: RefCell<Option<ICoreWebView2>>,
    /// La page demandée avant que le moteur ne soit prêt.
    en_attente: RefCell<Option<Ordre>>,
    /// D'où vient la page montrée, si c'est celle d'un dépôt.
    chez: RefCell<Option<Chez>>,
    teintes: Cell<Option<Teintes>>,
    /// Calque veut la page à l'écran, et elle a quelque chose à montrer.
    voulue: Cell<bool>,
    prete: Cell<bool>,
    /// Le programme qui tenait la page s'est arrêté, et rien n'a été ouvert depuis.
    arretee: Cell<bool>,
    /// La page ne fait aucun bruit. `None` : rien ne lui a encore été dit.
    silence: Cell<Option<bool>>,
}

thread_local! {
    static HOTE: RefCell<Option<Rc<Hote>>> = const { RefCell::new(None) };
}

fn hote() -> Option<Rc<Hote>> {
    HOTE.with_borrow(Clone::clone)
}

fn tourner(
    demande: Demande,
    profil: &Path,
    ordres: Receiver<Ordre>,
    partagee: &AtomicIsize,
    etat: EtatPartage,
) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let proprietaire = demande.proprietaire;
        let ici = Rc::new(Hote {
            fenetre: Cell::new(HWND::default()),
            ordres,
            etat,
            demande,
            controleur: RefCell::new(None),
            vue: RefCell::new(None),
            en_attente: RefCell::new(None),
            chez: RefCell::new(None),
            teintes: Cell::new(None),
            voulue: Cell::new(false),
            prete: Cell::new(false),
            arretee: Cell::new(false),
            silence: Cell::new(None),
        });
        HOTE.set(Some(ici.clone()));
        let fenetre = creer_la_fenetre(proprietaire)?;
        ici.fenetre.set(fenetre);
        partagee.store(fenetre.0 as isize, Ordering::SeqCst);
        let debut = std::time::Instant::now();
        if let Err(erreur) = creer_le_moteur(&ici, profil, debut) {
            noter(&ici.etat, Etat::Absent(dire(&erreur)));
        }
        ici.obeir();
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        HOTE.set(None);
        drop(ici);
        CoUninitialize();
    }
    Ok(())
}

unsafe fn creer_la_fenetre(proprietaire: HWND) -> Result<HWND> {
    unsafe {
        let programme = GetModuleHandleW(None)?;
        let classe = WNDCLASSW {
            lpfnWndProc: Some(repondre),
            hInstance: programme.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("CalquePage"),
            ..Default::default()
        };
        // Déjà inscrite si le moteur a été relancé : ce n'est pas une erreur.
        RegisterClassW(&classe);
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("CalquePage"),
            w!("Page"),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            16,
            16,
            Some(proprietaire),
            None,
            Some(programme.into()),
            None,
        )
    }
}

/// Charge le programme qui trouve le moteur, en l'écrivant d'abord s'il n'est pas déjà là.
unsafe fn charger(profil: &Path) -> Result<CreerLEnvironnement> {
    let chemin = profil.join("WebView2Loader.dll");
    if std::fs::read(&chemin).ok().as_deref() != Some(CHARGEUR) {
        std::fs::create_dir_all(profil).map_err(windows::core::Error::from)?;
        std::fs::write(&chemin, CHARGEUR).map_err(windows::core::Error::from)?;
    }
    unsafe {
        let module: HMODULE = LoadLibraryW(&HSTRING::from(chemin.as_path()))?;
        let fonction = GetProcAddress(module, s!("CreateCoreWebView2EnvironmentWithOptions"))
            .ok_or_else(windows::core::Error::from_thread)?;
        Ok(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            CreerLEnvironnement,
        >(fonction))
    }
}

unsafe fn creer_le_moteur(ici: &Rc<Hote>, profil: &Path, debut: std::time::Instant) -> Result<()> {
    let creer = unsafe { charger(profil)? };
    let donnees = HSTRING::from(profil.join("donnees").as_path());
    let suite = ici.clone();
    let environnement = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |resultat, environnement| {
            let fini = resultat.and_then(|()| {
                let environnement = environnement.ok_or(E_POINTER)?;
                let encore = suite.clone();
                let controleur = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                    move |resultat, controleur| {
                        let fini = resultat.and_then(|()| unsafe {
                            encore.installer(controleur.ok_or(E_POINTER)?)
                        });
                        match fini {
                            Ok(()) => log::info!(
                                "page engine ready in {} ms",
                                debut.elapsed().as_millis()
                            ),
                            Err(erreur) => noter(&encore.etat, Etat::Absent(dire(&erreur))),
                        }
                        Ok(())
                    },
                ));
                unsafe {
                    environnement.CreateCoreWebView2Controller(suite.fenetre.get(), &controleur)
                }
            });
            if let Err(erreur) = fini {
                noter(&suite.etat, Etat::Absent(dire(&erreur)));
            }
            Ok(())
        },
    ));
    unsafe {
        creer(
            PCWSTR::null(),
            PCWSTR(donnees.as_ptr()),
            std::ptr::null_mut(),
            environnement.as_raw(),
        )
        .ok()
    }
}

impl Hote {
    /// Le moteur est là : ses réglages, ce qu'il doit nous dire, puis la page qui attendait.
    unsafe fn installer(self: &Rc<Self>, controleur: ICoreWebView2Controller) -> Result<()> {
        unsafe {
            let vue = controleur.CoreWebView2()?;
            let reglages = vue.Settings()?;
            reglages.SetAreDevToolsEnabled(false)?;
            reglages.SetIsStatusBarEnabled(false)?;
            reglages.SetAreHostObjectsAllowed(false)?;
            reglages.SetIsWebMessageEnabled(true)?;
            vue.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(ANNOTER), None)?;
            let mut jeton = 0;

            let ici = self.clone();
            vue.add_DocumentTitleChanged(
                &DocumentTitleChangedEventHandler::create(Box::new(move |vue, _| {
                    if let Some(vue) = vue {
                        ici.suivre_la_lecture(&vue)?;
                    }
                    Ok(())
                })),
                &mut jeton,
            )?;

            let ici = self.clone();
            vue.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, recu| {
                    if let Some(recu) = recu {
                        let mut adresse = PWSTR::null();
                        recu.Source(&mut adresse)?;
                        let adresse = take_pwstr(adresse);
                        let mut message = PWSTR::null();
                        recu.WebMessageAsJson(&mut message)?;
                        let message = take_pwstr(message);
                        let chez = ici.chez.borrow().clone();
                        if let Some(parole) =
                            chez.and_then(|chez| chez.entendre(&adresse, &message))
                        {
                            // On va écrire dans la colonne : le clavier y passe.
                            if matches!(parole.dit, Dit::Annoter { .. }) {
                                let _ = SetForegroundWindow(ici.demande.proprietaire);
                            }
                            (ici.demande.prevenir)(Evenement::Parole(parole));
                        }
                    }
                    Ok(())
                })),
                &mut jeton,
            )?;

            let ici = self.clone();
            vue.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |vue, resultat| {
                    // La toute première page a pu s'ouvrir avant que le moteur ne retienne ce programme.
                    // Il ne s'installe qu'une fois.
                    if let Some(vue) = vue {
                        let _ = vue.ExecuteScript(&HSTRING::from(ANNOTER), None);
                    }
                    if let Some(resultat) = resultat {
                        ici.arriver(&resultat)?;
                    }
                    Ok(())
                })),
                &mut jeton,
            )?;

            let ici = self.clone();
            vue.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, demande| {
                    if let Some(demande) = demande {
                        let mut adresse = PWSTR::null();
                        demande.Uri(&mut adresse)?;
                        let adresse = take_pwstr(adresse);
                        let mut par_un_clic = BOOL(0);
                        demande.IsUserInitiated(&mut par_un_clic)?;
                        // Un lien vers le reste du monde s'ouvre dans le navigateur.
                        if par_un_clic.as_bool() && !ici.est_chez_elle(&adresse) {
                            demande.SetCancel(true)?;
                            ouvrir_dehors(&adresse);
                        }
                    }
                    Ok(())
                })),
                &mut jeton,
            )?;

            vue.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(move |_, demande| {
                    if let Some(demande) = demande {
                        demande.SetHandled(true)?;
                        let mut adresse = PWSTR::null();
                        demande.Uri(&mut adresse)?;
                        ouvrir_dehors(&take_pwstr(adresse));
                    }
                    Ok(())
                })),
                &mut jeton,
            )?;

            let ici = self.clone();
            vue.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, panne| {
                    let mut sorte = COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED;
                    if let Some(panne) = panne {
                        panne.ProcessFailedKind(&mut sorte)?;
                    }
                    // Le moteur a plusieurs programmes. Il relance tout seul les autres, dont celui qui
                    // dessine, le plus fragile : la page est toujours là.
                    if sorte != COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                        && sorte != COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                    {
                        log::warn!("page: a program of the engine crashed ({})", sorte.0);
                        return Ok(());
                    }
                    log::warn!("page: the engine stopped ({})", sorte.0);
                    noter(
                        &ici.etat,
                        Etat::Rate("the Windows page engine stopped".to_string()),
                    );
                    ici.arretee.set(true);
                    ici.prete.set(false);
                    ici.montrer_ou_cacher();
                    Ok(())
                })),
                &mut jeton,
            )?;

            let ici = self.clone();
            controleur.add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, touche| {
                    if let Some(touche) = touche
                        && let Some(raccourci) = raccourci(&touche)?
                    {
                        touche.SetHandled(true)?;
                        // La page se cachera, sauf pour une photo : le clavier revient d'abord à Calque.
                        if raccourci != Raccourci::Photo {
                            let _ = SetForegroundWindow(ici.demande.proprietaire);
                        }
                        (ici.demande.prevenir)(Evenement::Raccourci(raccourci));
                    }
                    Ok(())
                })),
                &mut jeton,
            )?;

            self.controleur.replace(Some(controleur));
            self.vue.replace(Some(vue));
            self.teinter();
            self.remplir();
            if let Some(ordre) = self.en_attente.take() {
                self.suivre(ordre);
            }
            Ok(())
        }
    }

    fn arriver(&self, resultat: &ICoreWebView2NavigationCompletedEventArgs) -> Result<()> {
        // Le moteur met de lui-même une page vide à la place de celle qui s'est arrêtée, et la dit arrivée.
        // Montrée, elle couvrirait « Try again ».
        if self.arretee.get() {
            log::info!("page: the engine filled in for the page that stopped");
            return Ok(());
        }
        let mut reussie = BOOL(0);
        let mut erreur = COREWEBVIEW2_WEB_ERROR_STATUS::default();
        unsafe {
            resultat.IsSuccess(&mut reussie)?;
            resultat.WebErrorStatus(&mut erreur)?;
        }
        if reussie.as_bool() {
            self.prete.set(true);
            noter(&self.etat, Etat::Pret);
        } else if erreur != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
            // Une page remplacée avant d'avoir fini n'est pas un échec.
            self.prete.set(false);
            noter(
                &self.etat,
                Etat::Rate(format!("the page did not load (error {})", erreur.0)),
            );
        }
        self.montrer_ou_cacher();
        Ok(())
    }

    /// Le lecteur écrit dans son titre où il en est. Avant de lire, ce n'est pas un nombre.
    fn suivre_la_lecture(&self, vue: &ICoreWebView2) -> Result<()> {
        let mut titre = PWSTR::null();
        unsafe { vue.DocumentTitle(&mut titre)? };
        let secondes: f64 = take_pwstr(titre).parse().unwrap_or(0.);
        let moment = (secondes * 1000.) as u64;
        self.demande.moment.store(moment, Ordering::Relaxed);
        Ok(())
    }

    /// L'adresse est celle d'une page du dépôt, ou du lecteur.
    fn est_chez_elle(&self, adresse: &str) -> bool {
        !adresse.starts_with("http")
            || self
                .chez
                .borrow()
                .as_ref()
                .is_some_and(|chez| chez.contient(adresse))
    }

    /// Fait tout ce qui est dans la file.
    fn obeir(&self) {
        while let Ok(ordre) = self.ordres.try_recv() {
            self.suivre(ordre);
        }
    }

    fn suivre(&self, ordre: Ordre) {
        let vue = self.vue.borrow().clone();
        match ordre {
            Ordre::Aller { .. } if vue.is_none() => {
                self.en_attente.replace(Some(ordre));
            }
            Ordre::Aller { adresse, chez } => {
                let Some(vue) = vue else { return };
                self.arretee.set(false);
                self.prete.set(false);
                self.montrer_ou_cacher();
                noter(&self.etat, Etat::Ouverture);
                if let Err(erreur) = unsafe { self.aller(&vue, &adresse, chez) } {
                    noter(&self.etat, Etat::Rate(dire(&erreur)));
                }
            }
            Ordre::Teinter(teintes) => {
                self.teintes.set(Some(teintes));
                self.teinter();
            }
            Ordre::Dire { chez, message } => {
                if let Some(vue) = vue
                    && let Err(erreur) = unsafe { self.dire(&vue, &chez, message) }
                {
                    log::warn!("the page did not receive its answers: {}", dire(&erreur));
                }
            }
            Ordre::Recharger => {
                if let Some(chez) = &*self.chez.borrow() {
                    chez.poser_le_style();
                }
                self.arretee.set(false);
                if let Some(vue) = vue
                    && let Err(erreur) = unsafe { vue.Reload() }
                {
                    log::warn!("the page did not reload: {}", dire(&erreur));
                }
            }
            Ordre::Poser(zone) => self.poser(zone),
            Ordre::Montrer(oui) => {
                self.voulue.set(oui);
                self.montrer_ou_cacher();
            }
            Ordre::Fermer => {
                if let Some(controleur) = self.controleur.take() {
                    let _ = unsafe { controleur.Close() };
                }
                self.vue.take();
                let _ = unsafe { DestroyWindow(self.fenetre.get()) };
            }
        }
    }

    unsafe fn aller(&self, vue: &ICoreWebView2, adresse: &str, chez: Option<Chez>) -> Result<()> {
        if let Some(chez) = &chez {
            chez.poser_le_style();
        }
        let avant = self.chez.replace(chez.clone());
        unsafe {
            let dossiers = vue.cast::<ICoreWebView2_3>()?;
            if let Some(avant) = avant {
                dossiers.ClearVirtualHostNameToFolderMapping(&HSTRING::from(avant.nom))?;
            }
            if let Some(chez) = chez {
                dossiers.SetVirtualHostNameToFolderMapping(
                    &HSTRING::from(chez.nom),
                    &HSTRING::from(chez.dossier.as_path()),
                    COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS,
                )?;
            }
            vue.Navigate(&HSTRING::from(adresse))
        }
    }

    /// Parle à cette page, si c'est encore elle qui est montrée.
    unsafe fn dire(&self, vue: &ICoreWebView2, chez: &Chez, message: String) -> Result<()> {
        let mut adresse = PWSTR::null();
        unsafe {
            vue.Source(&mut adresse)?;
            if chez.fichier(&take_pwstr(adresse)).as_ref() == Some(&chez.page) {
                vue.PostWebMessageAsJson(&HSTRING::from(message))?;
            }
        }
        Ok(())
    }

    /// Le clair ou le sombre de Calque, plutôt que celui de Windows, pour la page et pour ce qu'on voit
    /// avant elle. Le moteur le retient pour les pages suivantes.
    fn teinter(&self) {
        let (Some(teintes), Some(controleur), Some(vue)) = (
            self.teintes.get(),
            self.controleur.borrow().clone(),
            self.vue.borrow().clone(),
        ) else {
            return;
        };
        let [_, r, v, b] = teintes.fond.to_be_bytes();
        let fond = COREWEBVIEW2_COLOR {
            A: 255,
            R: r,
            G: v,
            B: b,
        };
        let couleurs = if teintes.sombre {
            COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
        } else {
            COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT
        };
        let fait = unsafe {
            controleur
                .cast::<ICoreWebView2Controller2>()
                .and_then(|controleur| controleur.SetDefaultBackgroundColor(fond))
                .and_then(|()| vue.cast::<ICoreWebView2_13>()?.Profile())
                .and_then(|profil| profil.SetPreferredColorScheme(couleurs))
        };
        if let Err(erreur) = fait {
            log::warn!("the page keeps the Windows colours: {}", dire(&erreur));
        }
    }

    fn poser(&self, zone: ScreenRect) {
        if zone.width <= 0 || zone.height <= 0 {
            return;
        }
        let pose = unsafe {
            SetWindowPos(
                self.fenetre.get(),
                None,
                zone.x,
                zone.y,
                zone.width,
                zone.height,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            )
        };
        if let Err(erreur) = pose {
            log::warn!("the page was not put in place: {}", dire(&erreur));
        }
    }

    /// La page couvre toute sa fenêtre.
    fn remplir(&self) {
        if let Some(controleur) = self.controleur.borrow().clone() {
            let mut place = RECT::default();
            unsafe {
                let _ = GetClientRect(self.fenetre.get(), &mut place);
                let _ = controleur.SetBounds(place);
            }
        }
    }

    /// La fenêtre ne se montre qu'avec une page dedans : avant, Calque dit que ça s'ouvre.
    fn montrer_ou_cacher(&self) {
        let montrer = self.voulue.get() && self.prete.get();
        if let Some(controleur) = self.controleur.borrow().clone() {
            let _ = unsafe { controleur.SetIsVisible(montrer) };
        }
        if let Some(vue) = self.vue.borrow().clone() {
            // Une fois la page cachée, on ne pourrait plus rien y arrêter. Un film ou un morceau se met
            // en pause ; une page qui fait ses sons elle-même se tait, et se réentend au retour.
            if !self.voulue.get() {
                let _ = unsafe {
                    vue.ExecuteScript(
                        w!("document.querySelectorAll('video, audio').forEach((m) => m.pause())"),
                        None,
                    )
                };
            }
            self.taire(&vue, self.demande.muet || !self.voulue.get());
        }
        let _ = unsafe {
            ShowWindow(
                self.fenetre.get(),
                if montrer { SW_SHOWNA } else { SW_HIDE },
            )
        };
    }

    /// Coupe tout le son de la page, ou le rend.
    fn taire(&self, vue: &ICoreWebView2, silence: bool) {
        if self.silence.get() == Some(silence) {
            return;
        }
        let fait = unsafe {
            vue.cast::<ICoreWebView2_8>()
                .and_then(|vue| vue.SetIsMuted(silence))
        };
        match fait {
            Ok(()) => {
                self.silence.set(Some(silence));
                log::info!(
                    "page: {}",
                    if silence {
                        "it goes quiet"
                    } else {
                        "it can be heard"
                    }
                );
            }
            Err(erreur) => log::warn!("the page's sound did not change: {}", dire(&erreur)),
        }
    }
}

/// Le raccourci de Calque que cette touche demande, la page ayant le clavier.
unsafe fn raccourci(
    touche: &ICoreWebView2AcceleratorKeyPressedEventArgs,
) -> Result<Option<Raccourci>> {
    let mut sorte = COREWEBVIEW2_KEY_EVENT_KIND::default();
    let mut place = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
    let mut numero = 0;
    unsafe {
        touche.KeyEventKind(&mut sorte)?;
        touche.PhysicalKeyStatus(&mut place)?;
        touche.VirtualKey(&mut numero)?;
        let ctrl_seul = GetKeyState(VK_CONTROL.0.into()) < 0
            && GetKeyState(VK_MENU.0.into()) >= 0
            && GetKeyState(VK_SHIFT.0.into()) >= 0;
        let pressee = sorte == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && !place.WasKeyDown.as_bool();
        Ok(Raccourci::du_numero(numero).filter(|_| pressee && ctrl_seul))
    }
}

/// Ouvre une adresse dans le navigateur, et rien d'autre qu'une adresse.
fn ouvrir_dehors(adresse: &str) {
    if !adresse.starts_with("https://") && !adresse.starts_with("http://") {
        log::warn!("address refused: {adresse}");
        return;
    }
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(adresse),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
}

unsafe extern "system" fn repondre(
    fenetre: HWND,
    message: u32,
    mots: WPARAM,
    longs: LPARAM,
) -> LRESULT {
    let ici = hote();
    match message {
        DES_ORDRES => {
            if let Some(ici) = ici {
                ici.obeir();
            }
            return LRESULT(0);
        }
        WM_SIZE => {
            if let Some(ici) = ici {
                ici.remplir();
            }
        }
        WM_MOVE => {
            if let Some(controleur) = ici.and_then(|ici| ici.controleur.borrow().clone()) {
                let _ = unsafe { controleur.NotifyParentWindowPositionChanged() };
            }
        }
        WM_SETFOCUS => {
            if let Some(controleur) = ici.and_then(|ici| ici.controleur.borrow().clone()) {
                let _ =
                    unsafe { controleur.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
            }
        }
        WM_ERASEBKGND => {
            if let Some(ici) = ici {
                let fond = ici.teintes.get().map_or(0, |teintes| teintes.fond);
                let [_, r, v, b] = fond.to_be_bytes();
                let couleur = COLORREF(u32::from_be_bytes([0, b, v, r]));
                unsafe {
                    let mut place = RECT::default();
                    let _ = GetClientRect(fenetre, &mut place);
                    let pinceau = CreateSolidBrush(couleur);
                    FillRect(HDC(mots.0 as _), &place, pinceau);
                    let _ = DeleteObject(pinceau.into());
                }
                return LRESULT(1);
            }
        }
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => {}
    }
    unsafe { DefWindowProcW(fenetre, message, mots, longs) }
}
