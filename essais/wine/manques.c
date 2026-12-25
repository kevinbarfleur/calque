/* Ce que Wine 12 ne sait pas encore faire, et sans quoi Calque ne s'ouvre pas. Pour les essais seulement : Calque.exe
   n'est pas changé, et ce fichier n'est jamais livré.

   Calque charge icuuc.dll en démarrant. Windows l'a, Wine non. Celui-ci prend sa place à côté du programme, et répare
   deux choses au passage :
   - chercher une police par son nom dans un IDWriteFontSet, la seule façon dont GPUI cherche les siennes ;
   - les gestes du pavé tactile, dont Wine n'a que l'ossature : on répond « d'accord » à tout. */
#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <dwrite_3.h>
#include <directmanipulation.h>
#include <stdint.h>
#include <stdio.h>

/* La seule fonction d'icuuc.dll dont Calque se sert. */
__declspec(dllexport) int32_t u_strlen(const uint16_t *texte) {
    int32_t n = 0;
    while (texte[n]) n++;
    return n;
}

/* Met une fonction à nous dans la table d'un objet de Wine. */
static void remplacer(void *ou, void *fonction) {
    DWORD avant;
    if (!VirtualProtect(ou, sizeof(void *), PAGE_READWRITE, &avant)) return;
    *(void **)ou = fonction;
    VirtualProtect(ou, sizeof(void *), avant, &avant);
}

static IDWriteFactory5 *fabrique;

/* Le détour que Wine connaît : une collection, la famille, la police qui s'approche le plus de la demande. */
static HRESULT STDMETHODCALLTYPE chercher_une_police(IDWriteFontSet *ensemble, const WCHAR *nom, DWRITE_FONT_WEIGHT graisse,
                                                     DWRITE_FONT_STRETCH largeur, DWRITE_FONT_STYLE style,
                                                     IDWriteFontSet **trouve) {
    IDWriteFactory3 *f3 = (IDWriteFactory3 *)fabrique;
    IDWriteFontCollection1 *collection = NULL;
    IDWriteFontFamily *famille = NULL;
    IDWriteFont *police = NULL;
    IDWriteFont3 *police3 = NULL;
    IDWriteFontFaceReference *face = NULL;
    IDWriteFontSetBuilder *nouveau = NULL;
    UINT32 rang;
    BOOL la = FALSE;
    HRESULT hr;

    *trouve = NULL;
    if (FAILED(hr = IDWriteFactory3_CreateFontSetBuilder(f3, &nouveau))) return hr;
    if (SUCCEEDED(IDWriteFactory3_CreateFontCollectionFromFontSet(f3, ensemble, &collection)) &&
        SUCCEEDED(IDWriteFontCollection_FindFamilyName((IDWriteFontCollection *)collection, nom, &rang, &la)) && la &&
        SUCCEEDED(IDWriteFontCollection_GetFontFamily((IDWriteFontCollection *)collection, rang, &famille)) &&
        SUCCEEDED(IDWriteFontFamily_GetFirstMatchingFont(famille, graisse, largeur, style, &police)) &&
        SUCCEEDED(IDWriteFont_QueryInterface(police, &IID_IDWriteFont3, (void **)&police3)) &&
        SUCCEEDED(IDWriteFont3_GetFontFaceReference(police3, &face)))
        IDWriteFontSetBuilder_AddFontFaceReference(nouveau, face);
    hr = IDWriteFontSetBuilder_CreateFontSet(nouveau, trouve);
    if (face) IDWriteFontFaceReference_Release(face);
    if (police3) IDWriteFont3_Release(police3);
    if (police) IDWriteFont_Release(police);
    if (famille) IDWriteFontFamily_Release(famille);
    if (collection) IDWriteFontCollection1_Release(collection);
    IDWriteFontSetBuilder_Release(nouveau);
    return hr;
}

static void reparer_les_polices(void) {
    IDWriteFontSetBuilder *b = NULL;
    IDWriteFontSet *vide = NULL;
    HRESULT hr = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, &IID_IDWriteFactory5, (IUnknown **)&fabrique);
    if (SUCCEEDED(hr)) hr = IDWriteFactory3_CreateFontSetBuilder((IDWriteFactory3 *)fabrique, &b);
    if (SUCCEEDED(hr)) hr = IDWriteFontSetBuilder_CreateFontSet(b, &vide);
    if (SUCCEEDED(hr)) remplacer((void *)&((IDWriteFontSetVtbl *)vide->lpVtbl)->GetMatchingFonts_, chercher_une_police);
    fprintf(stderr, "manques : polices %08lx\n", hr);
}

static HRESULT STDMETHODCALLTYPE oui_seul(void *objet) { (void)objet; return S_OK; }
static HRESULT STDMETHODCALLTYPE oui(void *objet, void *demande) { (void)objet; (void)demande; return S_OK; }
static HRESULT STDMETHODCALLTYPE oui_j_ecoute(void *objet, HWND fenetre, void *qui, DWORD *numero) {
    (void)objet; (void)fenetre; (void)qui;
    *numero = 1;
    return S_OK;
}

static void reparer_les_gestes(void) {
    HRESULT (WINAPI *classe)(REFCLSID, REFIID, void **);
    IClassFactory *usine = NULL;
    IDirectManipulationManager *gestes = NULL;
    IDirectManipulationUpdateManager *rythme = NULL;
    IDirectManipulationViewport *vue = NULL;
    HMODULE dll = LoadLibraryA("directmanipulation.dll");
    if (!dll) return;
    classe = (void *)GetProcAddress(dll, "DllGetClassObject");
    if (FAILED(classe(&CLSID_DirectManipulationManager, &IID_IClassFactory, (void **)&usine)) ||
        FAILED(IClassFactory_CreateInstance(usine, NULL, &IID_IDirectManipulationManager, (void **)&gestes)))
        return;
    remplacer((void *)&gestes->lpVtbl->Activate, oui);
    remplacer((void *)&gestes->lpVtbl->Deactivate, oui);
    if (SUCCEEDED(IDirectManipulationManager_GetUpdateManager(gestes, &IID_IDirectManipulationUpdateManager, (void **)&rythme)))
        remplacer((void *)&rythme->lpVtbl->Update, oui);
    if (FAILED(IDirectManipulationManager_CreateViewport(gestes, NULL, NULL, &IID_IDirectManipulationViewport, (void **)&vue)))
        return;
    remplacer((void *)&vue->lpVtbl->ActivateConfiguration, oui);
    remplacer((void *)&vue->lpVtbl->SetViewportOptions, oui);
    remplacer((void *)&vue->lpVtbl->SetViewportRect, oui);
    remplacer((void *)&vue->lpVtbl->Enable, oui_seul);
    remplacer((void *)&vue->lpVtbl->Stop, oui_seul);
    remplacer((void *)&vue->lpVtbl->Abandon, oui_seul);
    remplacer((void *)&vue->lpVtbl->AddEventHandler, oui_j_ecoute);
}

BOOL WINAPI DllMain(HINSTANCE dll, DWORD raison, void *reserve) {
    (void)dll; (void)reserve;
    if (raison == DLL_PROCESS_ATTACH) {
        reparer_les_polices();
        reparer_les_gestes();
    }
    return TRUE;
}
