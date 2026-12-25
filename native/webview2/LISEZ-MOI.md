# Le lien avec le moteur de pages de Windows

`WebView2Loader.dll` vient de Microsoft : paquet NuGet `Microsoft.Web.WebView2` 1.0.4443.33, dossier `build/native/x64`. Sa licence est dans `LICENSE.txt`.

- Empreinte sha256 : `dd047a017443d2464760e48a135908e95a87d4b2a08e12e2b60ce54d94596044`
- Le fichier est inclus dans `Calque.exe`, qui le pose dans son dossier de réglages au premier usage (`crates/calque/src/web/windows.rs`). Calque reste donc un seul fichier.
- Le moteur lui-même n'est pas ici : Windows 11 l'a déjà, avec Edge. S'il manque, Calque le dit et ouvre la page dans le navigateur.
