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
                log::warn!("l'icône {numero} manque au programme");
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
        return Err("la vue est trop petite".to_string());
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
        return Err("Windows n'a pas donné l'image de l'écran".to_string());
    }
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    en_png(largeur as u32, hauteur as u32, pixels)
}

#[cfg(not(windows))]
pub fn photographier(_: ScreenRect) -> Result<Vec<u8>, String> {
    Err("les photos ne marchent que sous Windows".to_string())
}

#[cfg_attr(not(windows), allow(dead_code))]
fn en_png(largeur: u32, hauteur: u32, pixels: Vec<u8>) -> Result<Vec<u8>, String> {
    let image = image::RgbaImage::from_raw(largeur, hauteur, pixels)
        .ok_or("l'image n'a pas la bonne taille")?;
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
