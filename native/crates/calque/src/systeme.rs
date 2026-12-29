//! Ce que Calque demande à Windows : sa propre fenêtre, une photo de l'écran, un programme.

use gpui_kit::{Bounds, Pixels, Window};
use live::ScreenRect;
use std::path::{Path, PathBuf};

/// La fenêtre, telle que Windows la nomme. `None` sur un autre système.
#[cfg(windows)]
pub fn poignee(window: &Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(fenetre) => Some(fenetre.hwnd.get()),
        _ => None,
    }
}

#[cfg(not(windows))]
pub fn poignee(_: &Window) -> Option<isize> {
    None
}

/// Un programme à fenêtre n'a pas de sortie quand on le lance d'un terminal : il écrit alors dans ce
/// terminal. Une sortie déjà branchée, par un outil ou par un `|`, reste la sienne.
#[cfg(windows)]
pub fn rejoindre_le_terminal() {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
    };
    unsafe {
        let sortie = GetStdHandle(STD_OUTPUT_HANDLE);
        if sortie.is_null() || sortie == INVALID_HANDLE_VALUE {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

#[cfg(not(windows))]
pub fn rejoindre_le_terminal() {}

/// Met devant une fenêtre déjà ouverte. Windows le permet à un programme qu'on vient de lancer.
#[cfg(windows)]
pub fn ramener_devant(fenetre: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindowAsync,
    };
    let fenetre = fenetre as windows_sys::Win32::Foundation::HWND;
    unsafe {
        if IsIconic(fenetre) != 0 {
            ShowWindowAsync(fenetre, SW_RESTORE);
        }
        SetForegroundWindow(fenetre);
    }
}

#[cfg(not(windows))]
pub fn ramener_devant(_: isize) {}

/// Demande à Windows de confier à Calque les adresses `<protocole>://…`, pour cette personne seulement.
/// L'installeur l'écrit aussi ; mais Calque se met à jour sans lui, et peut changer de dossier.
#[cfg(windows)]
pub fn recevoir_les_liens(protocole: &str, argument: &str) -> std::io::Result<()> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    let large = |texte: &str| -> Vec<u16> { texte.encode_utf16().chain([0]).collect() };
    let racine = format!("Software\\Classes\\{protocole}");
    let programme = std::env::current_exe()?;
    let commande = format!("\"{}\" {argument} \"%1\"", programme.display());
    let valeurs = [
        (racine.clone(), "", "URL:Calque".to_string()),
        (racine.clone(), "URL Protocol", String::new()),
        (
            format!("{racine}\\DefaultIcon"),
            "",
            format!("\"{}\",0", programme.display()),
        ),
        (format!("{racine}\\shell\\open\\command"), "", commande),
    ];
    for (cle, nom, valeur) in valeurs {
        let (cle, nom, valeur) = (large(&cle), large(nom), large(&valeur));
        let erreur = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                cle.as_ptr(),
                nom.as_ptr(),
                REG_SZ,
                valeur.as_ptr().cast(),
                (valeur.len() * 2) as u32,
            )
        };
        if erreur != 0 {
            return Err(std::io::Error::from_raw_os_error(erreur as i32));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn recevoir_les_liens(_: &str, _: &str) -> std::io::Result<()> {
    Ok(())
}

/// On se sert de Calque en ce moment : la fenêtre de devant est la sienne, ou celle d'une page qu'il
/// montre.
#[cfg(windows)]
pub fn est_devant(_: &Window) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };
    let mut programme = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut programme) };
    programme == std::process::id()
}

#[cfg(not(windows))]
pub fn est_devant(window: &Window) -> bool {
    window.is_window_active()
}

/// La fenêtre est dans la barre des tâches : personne ne la voit.
#[cfg(windows)]
pub fn est_reduite(window: &Window) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsIconic;
    poignee(window).is_some_and(|fenetre| unsafe { IsIconic(fenetre as _) != 0 })
}

#[cfg(not(windows))]
pub fn est_reduite(_: &Window) -> bool {
    false
}

/// De quoi ranger dans la barre des tâches une fenêtre pas encore montrée, sans prendre la main. `cadre`
/// est la place qu'elle prendra quand on l'ouvrira.
#[cfg(windows)]
pub fn place_reduite(
    window: &Window,
    cadre: Bounds<Pixels>,
    agrandie: bool,
) -> Option<impl FnOnce() + use<>> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetSystemMetrics, GetWindowRect, HWND_BOTTOM, SM_CYVIRTUALSCREEN,
        SM_YVIRTUALSCREEN, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
        SetWindowPlacement, SetWindowPos, ShowWindow, WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED,
    };
    let fenetre = poignee(window)?;
    let echelle = window.scale_factor();
    let pixel = |cote: Pixels| (cote.as_f32() * echelle).round() as i32;
    let mut dehors: RECT = unsafe { std::mem::zeroed() };
    let mut dedans = dehors;
    unsafe {
        GetWindowRect(fenetre as _, &mut dehors);
        GetClientRect(fenetre as _, &mut dedans);
    }
    // Les bords invisibles par où l'on tire la fenêtre : ils se partagent entre les deux côtés.
    let large = (dehors.right - dehors.left) - (dedans.right - dedans.left);
    let haut = (dehors.bottom - dehors.top) - (dedans.bottom - dedans.top);
    let place = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        flags: if agrandie { WPF_RESTORETOMAXIMIZED } else { 0 },
        showCmd: SW_SHOWMINNOACTIVE as u32,
        rcNormalPosition: RECT {
            left: pixel(cadre.left()) - large / 2,
            top: pixel(cadre.top()) - haut / 2,
            right: pixel(cadre.right()) + large - large / 2,
            bottom: pixel(cadre.bottom()) + haut - haut / 2,
        },
        ..unsafe { std::mem::zeroed() }
    };
    // À la première apparition d'une fenêtre, Windows lui redit deux fois ce qu'elle est. Deux fois
    // « réduite », et le moteur perd de quoi dessiner : elle resterait vide en se rouvrant. Elle apparaît
    // donc d'abord à sa taille, sous l'écran, où personne ne la voit.
    let sous_l_ecran =
        unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) + GetSystemMetrics(SM_CYVIRTUALSCREEN) } + 100;
    Some(move || unsafe {
        let normale = place.rcNormalPosition;
        SetWindowPos(
            fenetre as _,
            HWND_BOTTOM,
            normale.left,
            sous_l_ecran,
            normale.right - normale.left,
            normale.bottom - normale.top,
            SWP_NOACTIVATE,
        );
        ShowWindow(fenetre as _, SW_SHOWNOACTIVATE);
        SetWindowPlacement(fenetre as _, &place);
    })
}

#[cfg(not(windows))]
pub fn place_reduite(_: &Window, _: Bounds<Pixels>, _: bool) -> Option<fn()> {
    None
}

/// Une zone de la fenêtre, en pixels de l'écran.
#[cfg(windows)]
pub fn sur_ecran(window: &Window, zone: Bounds<Pixels>) -> Option<ScreenRect> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    let echelle = window.scale_factor();
    let pixel = |cote: Pixels| (cote.as_f32() * echelle).round() as i32;
    let (x, y) = (pixel(zone.origin.x), pixel(zone.origin.y));
    let (droite, bas) = (pixel(zone.right()), pixel(zone.bottom()));
    let mut origine = POINT { x, y };
    if unsafe { ClientToScreen(poignee(window)? as _, &mut origine) } == 0 {
        return None;
    }
    Some(ScreenRect {
        x: origine.x,
        y: origine.y,
        width: droite - x,
        height: bas - y,
    })
}

#[cfg(not(windows))]
pub fn sur_ecran(_: &Window, _: Bounds<Pixels>) -> Option<ScreenRect> {
    None
}

/// Donne à la fenêtre celle des deux icônes du programme qui se voit sur la barre des tâches
/// (`build.rs`) : ses feuilles sombres disparaîtraient sur une barre sombre.
#[cfg(windows)]
pub fn choisir_l_icone(window: &Window) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_SHARED, LoadImageW, PostMessageW,
        SM_CXICON, SM_CXSMICON, WM_SETICON,
    };
    let Some(fenetre) = poignee(window) else {
        return;
    };
    let large = |texte: &str| -> Vec<u16> { texte.encode_utf16().chain([0]).collect() };
    let cle = large("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let nom = large("SystemUsesLightTheme");
    let mut claire: u32 = 1;
    let mut taille = std::mem::size_of::<u32>() as u32;
    // Sans réponse de Windows, la barre est claire : c'était le cas avant que ce choix existe.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            cle.as_ptr(),
            nom.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut claire).cast(),
            &mut taille,
        );
        let numero = if claire == 0 { 2usize } else { 1 };
        let programme = GetModuleHandleW(std::ptr::null());
        for (sorte, cote) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let cote = GetSystemMetrics(cote);
            let icone = LoadImageW(
                programme,
                numero as *const u16,
                IMAGE_ICON,
                cote,
                cote,
                LR_SHARED,
            );
            if icone.is_null() {
                log::warn!("the icon {numero} is missing from the program");
                return;
            }
            PostMessageW(fenetre as _, WM_SETICON, sorte as usize, icone as isize);
        }
    }
}

#[cfg(not(windows))]
pub fn choisir_l_icone(_: &Window) {}

/// Photographie une partie de l'écran, telle qu'on la voit. Rend une image PNG.
#[cfg(windows)]
pub fn photographier(zone: ScreenRect) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap,
        CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC,
        SRCCOPY, SelectObject,
    };
    let (largeur, hauteur) = (zone.width, zone.height);
    if largeur <= 0 || hauteur <= 0 {
        return Err("the view is too small".to_string());
    }
    let mut pixels = vec![0u8; largeur as usize * hauteur as usize * 4];
    let lues = unsafe {
        let ecran = GetDC(std::ptr::null_mut());
        let memoire = CreateCompatibleDC(ecran);
        let image = CreateCompatibleBitmap(ecran, largeur, hauteur);
        let avant = SelectObject(memoire, image);
        let copie = BitBlt(
            memoire,
            0,
            0,
            largeur,
            hauteur,
            ecran,
            zone.x,
            zone.y,
            SRCCOPY | CAPTUREBLT,
        );
        SelectObject(memoire, avant);
        let mut infos: BITMAPINFO = std::mem::zeroed();
        infos.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: largeur,
            // Une hauteur négative donne les lignes de haut en bas.
            biHeight: -hauteur,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let lues = if copie == 0 {
            0
        } else {
            GetDIBits(
                memoire,
                image,
                0,
                hauteur as u32,
                pixels.as_mut_ptr().cast(),
                &mut infos,
                DIB_RGB_COLORS,
            )
        };
        DeleteObject(image);
        DeleteDC(memoire);
        ReleaseDC(std::ptr::null_mut(), ecran);
        lues
    };
    if lues != hauteur {
        return Err("Windows did not give the image of the screen".to_string());
    }
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    en_png(largeur as u32, hauteur as u32, pixels)
}

#[cfg(not(windows))]
pub fn photographier(_: ScreenRect) -> Result<Vec<u8>, String> {
    Err("photos only work on Windows".to_string())
}

#[cfg_attr(not(windows), allow(dead_code))]
fn en_png(largeur: u32, hauteur: u32, pixels: Vec<u8>) -> Result<Vec<u8>, String> {
    let image = image::RgbaImage::from_raw(largeur, hauteur, pixels)
        .ok_or("the image does not have the right size")?;
    let image = image::DynamicImage::ImageRgba8(image).into_rgb8();
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|erreur| erreur.to_string())?;
    Ok(png)
}

/// Le premier programme qui existe : dans le dossier du dépôt, ou ailleurs sur l'ordinateur.
pub fn trouver_programme(depot: &Path, candidats: &[String]) -> Option<PathBuf> {
    candidats
        .iter()
        .map(|candidat| chemin_du_programme(depot, candidat))
        .find(|chemin| chemin.is_file())
}

/// Le chemin d'un programme écrit dans un dépôt. `%LOCALAPPDATA%` et les autres variables de
/// l'ordinateur y sont remplacées.
pub fn chemin_du_programme(depot: &Path, ecrit: &str) -> PathBuf {
    let ecrit = remplacer_variables(ecrit, |nom| std::env::var(nom).ok());
    // `join` garde un chemin complet tel quel.
    depot.join(ecrit)
}

fn remplacer_variables(texte: &str, valeur: impl Fn(&str) -> Option<String>) -> String {
    let mut sortie = String::new();
    let mut reste = texte;
    while let Some(debut) = reste.find('%') {
        let apres = &reste[debut + 1..];
        let Some(fin) = apres.find('%') else { break };
        let nom = &apres[..fin];
        match valeur(nom).filter(|_| !nom.is_empty()) {
            Some(valeur) => {
                sortie.push_str(&reste[..debut]);
                sortie.push_str(&valeur);
            }
            None => sortie.push_str(&reste[..debut + fin + 2]),
        }
        reste = &apres[fin + 1..];
    }
    sortie.push_str(reste);
    sortie
}

/// Lance un programme dans sa propre fenêtre, sans l'attendre.
pub fn lancer_a_part(programme: &Path, arguments: &[String]) -> std::io::Result<()> {
    let mut commande = std::process::Command::new(programme);
    if let Some(dossier) = programme.parent() {
        commande.current_dir(dossier);
    }
    commande
        .args(arguments)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(drop)
}

/// Lance Calque pour un agent, sans rien lui faire garder : ni la sortie du terminal, qui attendrait la
/// fermeture de Calque pour se refermer, ni le dossier où l'agent travaille, ni sa fin s'il s'arrête.
#[cfg(windows)]
pub fn lancer_pour_un_agent(programme: &Path, argument: &str) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        CREATE_BREAKAWAY_FROM_JOB, CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW,
    };
    let large = |texte: &std::ffi::OsStr| -> Vec<u16> { texte.encode_wide().chain([0]).collect() };
    let dossier = large(programme.parent().unwrap_or(Path::new(".")).as_os_str());
    let ligne = format!("\"{}\" {argument}", programme.display());
    let mut erreur = None;
    // Tous les terminaux ne laissent pas un programme leur survivre : à défaut, il s'ouvre quand même.
    for drapeaux in [CREATE_BREAKAWAY_FROM_JOB, 0] {
        let mut ligne = large(ligne.as_ref());
        let mut lance: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        let mut depart: STARTUPINFOW = unsafe { std::mem::zeroed() };
        depart.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        let fait = unsafe {
            CreateProcessW(
                large(programme.as_os_str()).as_ptr(),
                ligne.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                drapeaux,
                std::ptr::null(),
                dossier.as_ptr(),
                &depart,
                &mut lance,
            )
        };
        if fait != 0 {
            unsafe {
                CloseHandle(lance.hThread);
                CloseHandle(lance.hProcess);
            }
            return Ok(());
        }
        erreur = Some(std::io::Error::last_os_error());
    }
    Err(erreur.unwrap_or_else(std::io::Error::last_os_error))
}

#[cfg(not(windows))]
pub fn lancer_pour_un_agent(_: &Path, _: &str) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_variables_de_l_ordinateur_sont_remplacees() {
        let valeur = |nom: &str| (nom == "LOCALAPPDATA").then(|| r"C:\Users\k\Local".to_string());
        assert_eq!(
            remplacer_variables(r"%LOCALAPPDATA%\Jeu\jeu.exe", valeur),
            r"C:\Users\k\Local\Jeu\jeu.exe"
        );
        assert_eq!(remplacer_variables("%INCONNUE%/a", valeur), "%INCONNUE%/a");
        assert_eq!(remplacer_variables("100 % sûr", valeur), "100 % sûr");
        assert_eq!(remplacer_variables("%%", valeur), "%%");
    }

    #[test]
    fn le_premier_programme_qui_existe_est_choisi() {
        let dossier = tempfile::tempdir().unwrap();
        let ailleurs = tempfile::tempdir().unwrap();
        let autre = ailleurs.path().join("autre.exe");
        std::fs::write(&autre, "").unwrap();
        let candidats = ["niveau.exe".to_string(), autre.display().to_string()];
        assert_eq!(trouver_programme(dossier.path(), &candidats), Some(autre));
        let premier = dossier.path().join("niveau.exe");
        std::fs::write(&premier, "").unwrap();
        assert_eq!(trouver_programme(dossier.path(), &candidats), Some(premier));
        assert_eq!(
            trouver_programme(dossier.path(), &["rien.exe".to_string()]),
            None
        );
    }
}
