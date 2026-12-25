# Ouvre Calque dans un Windows simulé, et y fait des gestes. Voir LISEZ-MOI.md. À lire dans son terminal :
#   . essais/wine/gestes.sh
#   ouvrir <Calque.exe> <dossier des livrables> [arguments]
#   clic 657 21 ; ctrltab ; photo carte.png ; fermer

ICI=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
export BANC=${BANC:-/tmp/calque-wine}
export PATH=${WINE:-/opt/wine-devel}/bin:$PATH
export WINEPREFIX=$BANC/prefixe WINEDEBUG=${WINEDEBUG:--all} WINEDLLOVERRIDES="mscoree,mshtml=" DISPLAY=${ECRAN:-:79}
# Pas de carte graphique ici : c'est le processeur qui dessine.
export LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe GPUI_DISABLE_DIRECT_COMPOSITION=1
# Sans quoi xdotool ne trouve pas une fenêtre dont le nom a un accent.
export LANG=C.UTF-8
[ -f /opt/lavapipe/lvp_icd.json ] && export VK_ICD_FILENAMES=/opt/lavapipe/lvp_icd.json

comme_windows() { local chemin; chemin=$(realpath -m "$1"); echo "Z:${chemin//\//\\}"; }

# Ouvre Calque et attend sa fenêtre. Il se ferme tout seul après DUREE secondes. PROFIL garde ses réglages.
ouvrir() {
    local exe=$1 livrables; livrables=$(comme_windows "$2"); shift 2
    mkdir -p "$BANC/programme" "$WINEPREFIX"
    xprop -root > /dev/null 2>&1 || { Xvfb "$DISPLAY" -screen 0 1920x1080x24 > /dev/null 2>&1 & sleep 1; }
    # Sans gestionnaire de fenêtres, Calque ne reçoit jamais le clavier.
    xprop -root _NET_SUPPORTING_WM_CHECK | grep -q window || { openbox > /dev/null 2>&1 & sleep 1; }
    x86_64-w64-mingw32-gcc -O2 -w -shared -o "$BANC/programme/icuuc.dll" "$ICI/manques.c" -ldwrite -luuid -lole32 || return
    cp "$exe" "$BANC/programme/Calque.exe"
    CALQUE_PROFIL=$(comme_windows "$BANC/${PROFIL:-profil}") timeout "${DUREE:-280}" \
        wine "$BANC/programme/Calque.exe" --livrables "$livrables" --muet "$@" > "$BANC/calque.log" 2>&1 &
    CALQUE=$!
    local essai fenetre
    for essai in $(seq 240); do
        fenetre=$(xdotool search --onlyvisible --name '^Calque$' 2> /dev/null | tail -1)
        [ -n "$fenetre" ] && break
        sleep 0.25
    done
    sleep 2
    eval "$(xdotool getwindowgeometry --shell "$fenetre")"
    echo "fenêtre de $WIDTH x $HEIGHT en $X,$Y"
}

# Les places se comptent depuis le coin de la fenêtre.
clic() { xdotool mousemove $((X + $1)) $((Y + $2)); sleep 0.15; xdotool click 1; sleep 0.3; }
photo() { import -window root -crop "${WIDTH}x$HEIGHT+$X+$Y" +repage "$1"; }
ctrltab() { xdotool keydown ctrl key Tab keyup ctrl; }
qui_a_le_clavier() { xdotool getwindowname "$(xdotool getwindowfocus)"; }

# Ferme le Calque ouvert par « ouvrir », et lui seul.
fermer() { pkill -TERM -P "$CALQUE"; wait "$CALQUE" 2> /dev/null; }
