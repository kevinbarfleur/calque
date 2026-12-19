"""Draw every view of the Levelsmith editor mockup, round 1 (17 December 2026).

    python -X utf8 -B docs/mockups/views.py [view ...]

Each view is written to docs/mockups/views/<name>.png at 3200 x 2000 (twice its logical size).
Data: the game project as it was on 17 December 2026 (scene v06_moulin_pastorale, its changes, runs, styles,
GPU measures, filmed walks). Views marked SCENARIO in VIEWS stage an interaction that has not happened.
"""
import json
import math
import sys
from pathlib import Path

from PIL import Image

from kit import (ADDED, DANGER, DEFAULT_FACTS, DOCK_TABS, GAME, GROUND, HAIR, HERE, INK_ON_LIGHT, OUTPUT, PLATE,
                 PROGRESS, REMOVED, RP, S, SB, SCRIM, SELECTED, STATUS, SUCCESS, SURFACE, TB, TEXT, TEXT2, TEXT3,
                 WAITING, Canvas, board_pickers, bracket, composer, dock_tabs, filters, outliner, right_panel,
                 sidebar, status, tint, toolbar, white)

OUT = HERE / "views"
V06 = OUTPUT / "vignettes" / "v06_moulin_pastorale"
RUN13, RUN12 = V06 / "20261217-031606-946", V06 / "20261217-023423-422"
BEFORE_C6, AFTER_C6 = V06 / "20261216-220648", V06 / "20261216-220741"
STYLE_JEU = V06 / "20261216-233510-215"
WALKS = OUTPUT / "marches" / "moulin-de-la-basse-vive"
SCENE = json.loads((GAME / "experiences/levelsmith/scenes/v06_moulin_pastorale.scene.json").read_text("utf8"))
PROFILE = json.loads((OUTPUT / "diagnostics/profil-actuel.json").read_text("utf8"))
VIEWS_ORDER = ["arrivee", "champs", "du-moulin", "la-ferme"]
LIGHTS = ["fin-d-apres-midi", "matin-de-brume"]
VX, VY = SB + 1, TB
VW = RP - SB - 1


def shell(c, title, selected="V06 Moulin, pastorale", facts=None, rendering=False, follow=False, style="doux_fleurs",
          **side):
    sidebar(c, selected=selected, sub={"V06 Moulin, pastorale": "Dresses Moulin de la Basse-Vive"}, **side)
    toolbar(c, title, style=style, rendering=rendering)
    status(c, facts or DEFAULT_FACTS, follow=follow)


def thumbs(c, x, y, run, selected=(0, 0), pending=()):
    c.scrim(x, y, 4 * 62 + 18, 94, 8)
    for li, light in enumerate(LIGHTS):
        for vi, view in enumerate(VIEWS_ORDER):
            px, py = x + 8 + vi * 62, y + 10 + li * 40
            if (li, vi) in pending:
                c.box(px, py, 58, 33, white(.06), 3)
                c.box(px + 8, py + 15, 42, 3, white(.10), 1.5)
                continue
            c.paste(c.picture(run / f"{light}__{view}.png", 58, 33), px, py, 3)
            if (li, vi) == selected:
                c.box(px - 2, py - 2, 62, 37, None, 4, outline=TEXT, ow=1.5)


def activity_rows(c, y, x0=SB, x1=RP, rows=None):
    rows = rows or [
        ("07:01", "ok", "Main changed V06: le style « doux_fleurs »", "rev_7873a68a", True),
        ("07:01", "step", "Style doux_fleurs written into Moulin de la Basse-Vive", None, False),
        ("06:38", "step", "Style doux_pre written into Moulin de la Basse-Vive", None, False),
        ("05:26", "ok", "Main changed V06: le style « doux_pre »", "rev_0a8a07f2", True),
        ("04:08", "ok", "Main changed V06: le style « doux_sols »", "rev_a13ecd21", True),
        ("03:16", "render", "Main rendered V06: 8 images in 10.4 s", "run 13", False),
        ("02:34", "ok", "main changed V06: le style « doux »", "rev_2ee5d3d9", True),
        ("23:35", "ok", "main changed V06: les vues à la focale du marcheur (62°)", "rev_a922c0ba", True),
    ]
    for t, kind, label, ref, revertable in rows:
        if y > STATUS - 26:
            break
        c.text(x0 + 14, y + 12, t, 12, TEXT3, mono=True, anchor="lm")
        if kind == "ok":
            c.check(x0 + 62, y + 12)
        elif kind == "render":
            c.box(x0 + 61, y + 6, 13, 12, None, 2, outline=PROGRESS, ow=1.3)
        elif kind == "run":
            c.ring(x0 + 67, y + 12, 5, PROGRESS, 1.6)
        elif kind == "fail":
            c.line([(x0 + 62, y + 7), (x0 + 72, y + 17)], DANGER, 1.6)
            c.line([(x0 + 62, y + 17), (x0 + 72, y + 7)], DANGER, 1.6)
        else:
            c.text(x0 + 64, y + 11, "···", 12, TEXT3, anchor="lm")
        lw = c.text(x0 + 86, y + 12, label, 13, TEXT if kind != "step" else TEXT2, anchor="lm", maxw=x1 - x0 - 330)
        if ref:
            c.text(x0 + 86 + lw + 10, y + 12, ref, 11.5, TEXT3, mono=True, anchor="lm")
        if kind == "render":
            for k, view in enumerate(VIEWS_ORDER):
                c.paste(c.picture(RUN13 / f"fin-d-apres-midi__{view}.png", 34, 19), x1 - 170 + k * 38, y + 3, 2)
        if revertable:
            c.button(x1 - 124, y + 1, "Diff", size=11.5, pad=9, h=22)
            c.button(x1 - 76, y + 1, "Revert", size=11.5, pad=9, h=22)
        y += 30
    return y


def activity_dock(c, y, active_filter=0):
    dock_tabs(c, y, DOCK_TABS, "Activity")
    x = filters(c, SB + 12, y + 44, [("All", 40), ("Changes", 11), ("Renders", 24), ("Styles", 5), ("Failures", 0)],
                active_filter)
    c.select(x + 8, y + 43, 110, "All agents", h=24, size=12)
    c.hline(SB + 1, y + 74, VW)
    activity_rows(c, y + 78)


def inspector_tabs(c, x0, y, active):
    c.hline(RP + 1, y, c.w - RP - 1)
    c.segmented(x0, y + 12, ["Details", "Style", "Place"], ["Details", "Style", "Place"].index(active))
    return y + 52


def noyer_details(c, x0, pw, y):
    c.text(x0, y + 10, "Le vieux noyer", 15, TEXT, "SemiBold", anchor="lm")
    c.text(x0 + c.width("Le vieux noyer", 15, "SemiBold") + 10, y + 10, "#noyer", 12, TEXT3, mono=True, anchor="lm")
    y += 26
    w = c.chip(x0, y, "feuillu", TEXT2)
    c.chip(x0 + w + 6, y, "Repoussoir of Arrival", TEXT, white(.12))
    y += 34

    def label(t):
        c.text(x0, y + 12, t, 12, TEXT2, anchor="lm")

    label("Position")
    c.field(x0 + 92, y, 116, "6.0", "x")
    c.field(x0 + 214, y, pw - 214, "36.0", "z")
    y += 32
    label("Lean")
    c.field(x0 + 92, y, 116, "-1.0", "x")
    c.field(x0 + 214, y, pw - 214, "-0.6", "z")
    y += 32
    label("Height")
    c.slider(x0 + 92, y, pw - 92, 10 / 18, "10.0")
    y += 32
    label("Crown")
    c.slider(x0 + 92, y, pw - 92, 5 / 9, "5.0")
    y += 32
    label("Foliage")
    c.box(x0 + 92, y, 24, 24, (41, 71, 31), 5)
    c.text(x0 + 126, y + 12, "0.16  0.28  0.12", 12, TEXT, mono=True, anchor="lm")
    y += 40
    c.hline(x0, y, pw)
    y += 12
    c.text(x0, y + 8, "Last change", 11, TEXT3, "SemiBold", anchor="lm")
    y += 22
    c.text(x0, y + 9, "c5  déclare le vieux noyer comme repoussoir de l'arrivée", 12.5, TEXT, anchor="lm", maxw=pw)
    y += 20
    c.text(x0, y + 9, "Main · 16 Dec 22:07 · rev_35a9708d", 11.5, TEXT3, anchor="lm")
    y += 26
    bx = x0
    bx += c.button(bx, y, "Frame in board", size=12) + 6
    bx += c.button(bx, y, "Isolate", size=12) + 6
    c.button(bx, y, "Revert c5", size=12)


# ====================================================================== views
def view_board():
    c = Canvas()
    shell(c, "V06 Moulin, pastorale")
    dock = 636
    vh = dock - TB
    c.paste(c.picture(RUN13 / "fin-d-apres-midi__arrivee.png", VW, vh), VX, VY)
    board_pickers(c, VX, VY, VW)
    c.scrim(VX + 10, VY + 46, 334, 28)
    c.dot(VX + 22, VY + 60, 3.5, WAITING)
    c.text(VX + 32, VY + 60, "Rendered at rev_2ee5d3d9, scene is 3 changes ahead", 12, TEXT, anchor="lm")
    c.button(VX + 350, VY + 47, "Render now", size=12, h=26)
    bracket(c, 948, 120, 1222, 500, "Le vieux noyer", "noyer")
    thumbs(c, VX + 10, VY + vh - 104, RUN13)
    composer(c, VX + 292, VY + vh - 52, VW - 302)
    activity_dock(c, dock)
    x0, pw = right_panel(c)
    y = outliner(c, x0, pw, TB, selected=("noyer",), open_groups=("Buildings", "Trees"))
    y = inspector_tabs(c, x0, y + 8, "Details")
    noyer_details(c, x0, pw, y)
    return c


def view_changes():
    c = Canvas()
    shell(c, "V06 Moulin, pastorale")
    dock = 560
    vh = dock - TB
    half = VW // 2
    c.paste(c.picture(BEFORE_C6 / "fin-d-apres-midi__la-ferme.png", half - 1, vh), VX, VY)
    c.paste(c.picture(AFTER_C6 / "fin-d-apres-midi__la-ferme.png", VW - half, vh), VX + half, VY)
    c.box(VX + half - 1, VY, 2, vh, TEXT)
    c.box(VX + half - 9, VY + vh / 2 - 18, 18, 36, TEXT, 9)
    c.line([(VX + half - 3, VY + vh / 2 - 6), (VX + half - 6, VY + vh / 2), (VX + half - 3, VY + vh / 2 + 6)],
           INK_ON_LIGHT, 1.4)
    c.line([(VX + half + 3, VY + vh / 2 - 6), (VX + half + 6, VY + vh / 2), (VX + half + 3, VY + vh / 2 + 6)],
           INK_ON_LIGHT, 1.4)
    for x, label, ref in [(VX + 10, "Before c6", "run 20261216-220648 · rev_35a9708d"),
                          (VX + half + 10, "After c6", "run 20261216-220741 · rev_1c0034a3")]:
        w = c.width(label, 12.5, "SemiBold") + c.width(ref, 11.5, mono=True) + 34
        c.scrim(x, VY + 10, w, 28)
        c.text(x + 10, VY + 24, label, 12.5, TEXT, "SemiBold", anchor="lm")
        c.text(x + 20 + c.width(label, 12.5, "SemiBold"), VY + 24, ref, 11.5, TEXT2, mono=True, anchor="lm")
    seg = ["Board", "Live", "Map"]
    sw = c.seg_width(seg)
    c.box(VX + VW - sw - 16, VY + vh - 42, sw + 6, 32, SCRIM, 9)
    c.segmented(VX + VW - sw - 13, VY + vh - 39, seg, 0)
    c.scrim(VX + 10, VY + vh - 40, 380, 30)
    c.text(VX + 20, VY + vh - 25, "La ferme  ·  Late afternoon", 12.5, TEXT, "Medium", anchor="lm")
    c.chip(VX + 200, VY + vh - 35, "Views linked", TEXT, white(.10), 11.5, 20, dot_color=SUCCESS)
    c.chip(VX + 304, VY + vh - 35, "Swipe", TEXT2, white(.06), 11.5, 20)
    # dock: the changes, c6 open
    dock_tabs(c, dock, DOCK_TABS, "Changes")
    y = dock + 44
    rows = [("c11", "le style « doux_fleurs »", "Main", "17 Dec 07:01", 1),
            ("c10", "le style « doux_pre »", "Main", "17 Dec 05:26", 1),
            ("c9", "le style « doux_sols »", "Main", "17 Dec 04:08", 1),
            ("c8", "le style « doux »", "main", "17 Dec 02:34", 1),
            ("c7", "les vues à la focale du marcheur (62°), pour que la composition tienne en jeu", "main",
             "16 Dec 23:35", 1),
            ("c6", "ouvre la vue de la ferme : trouée dans la haie du nord, saules derrière la mare", "Main",
             "16 Dec 22:07", 3)]
    for ident, label, actor, t, ops in rows:
        open_ = ident == "c6"
        if open_:
            c.box(SB + 6, y, VW - 12, 140, white(.04), 8)
        c.chevron(SB + 20, y + 14, down=open_, size=3.5)
        c.text(SB + 32, y + 14, ident, 12, TEXT3, mono=True, anchor="lm")
        c.text(SB + 64, y + 14, label, 13, TEXT, "Medium" if open_ else "Regular", anchor="lm", maxw=520)
        c.text(RP - 250, y + 14, f"{actor} · {t}", 11.5, TEXT3, anchor="lm")
        c.text(RP - 132, y + 14, f"{ops} op" + ("s" if ops > 1 else ""), 11.5, TEXT3, anchor="lm")
        if open_:
            c.button(RP - 84, y + 3, "Revert", size=11.5, pad=9, h=22)
            yy = y + 34
            ops_rows = [("#haie-nord", "trouees", [("[8, -30, 16]  [-4, 22, 2.5]", TEXT2), ("+ [-8, 3, 6]", ADDED)]),
                        ("#saule-1", "at", [("[-15, 6]", REMOVED), ("→", TEXT3), ("[-19, 0]", ADDED)]),
                        ("#saule-2", "at", [("[-17, -1]", REMOVED), ("→", TEXT3), ("[-9, -6]", ADDED)])]
            for ent, key, parts in ops_rows:
                c.text(SB + 64, yy + 10, "set", 12, TEXT3, mono=True, anchor="lm")
                c.text(SB + 100, yy + 10, ent, 12, TEXT, mono=True, anchor="lm")
                c.text(SB + 210, yy + 10, key, 12, TEXT2, mono=True, anchor="lm")
                px = SB + 290
                for t2, col in parts:
                    px += c.text(px, yy + 10, t2, 12, col, mono=True, anchor="lm") + 10
                yy += 24
            c.text(SB + 64, yy + 12, "rev_35a9708d → rev_1c0034a3 · rendered as run 20261216-220741",
                   11.5, TEXT3, anchor="lm")
            y += 146
        else:
            y += 28
    x0, pw = right_panel(c)
    y = outliner(c, x0, pw, TB, selected=("haie-nord", "saule-1", "saule-2"), marked=("haie-nord", "saule-1", "saule-2"),
                 open_groups=("Trees", "Hedges"))
    y = inspector_tabs(c, x0, y + 8, "Details")
    c.text(x0, y + 10, "3 entities in c6", 15, TEXT, "SemiBold", anchor="lm")
    y += 30
    c.para(x0, y, pw, "Selecting a change selects what it touched. The Board shows the run rendered just before it "
                      "beside the run rendered with it, on the same view and light.", 12.5, TEXT2)
    y += 70
    bx = x0
    bx += c.button(bx, y, "Show on Map", size=12) + 6
    c.button(bx, y, "Revert c6", size=12)
    return c


def view_map():
    c = Canvas()
    shell(c, "V06 Moulin, pastorale")
    dock = 760
    vh = dock - TB
    c.box(VX, VY, VW, vh, (14, 15, 15))
    x0w, x1w, z0w, z1w = -80, 80, -90, 50
    scale = min((VW - 120) / (x1w - x0w), (vh - 110) / (z1w - z0w))
    cx = VX + VW / 2 - (x0w + x1w) / 2 * scale
    cy = VY + vh / 2 + 18 - (z0w + z1w) / 2 * scale

    def P(x, z):
        return cx + x * scale, cy + z * scale

    # ground bands of the scene's soil palette, darkened for the plan
    sol = SCENE["sol"]
    cols = sol["palette"]["couleurs"]
    dx, dz = sol["palette"]["direction"]
    n = math.hypot(dx, dz)
    dx, dz = dx / n, dz / n
    band = sol["palette"]["largeur"]
    gw, gh = x1w - x0w, z1w - z0w
    g = Image.new("RGB", (gw * 2, gh * 2))
    px = g.load()
    for i in range(gw * 2):
        for j in range(gh * 2):
            x, z = x0w + i / 2, z0w + j / 2
            k = int(math.floor((x * dx + z * dz) / band)) % len(cols)
            r, gg, b = cols[k]
            px[i, j] = (int(24 + r * 26), int(25 + gg * 26), int(24 + b * 26))
    g = g.resize((round(gw * scale * S), round(gh * scale * S)), Image.NEAREST)
    gx, gy = P(x0w, z0w)
    c.paste(g, gx, gy, 6)
    # grid every 10 m
    for x in range(-80, 81, 10):
        c.vline(P(x, 0)[0], gy, gh * scale, white(.05))
    for z in range(-90, 51, 10):
        c.hline(gx, P(0, z)[1], gw * scale, white(.05))
    # the butte, as contour rings
    for k in range(4):
        bx, bz = P(8, -30)
        c.ring(bx, bz, 16.1 * scale * (1 - k * .22), white(.18 - k * .03), 1)
    ents = {e["id"]: e for e in SCENE["entities"]}
    # path
    c.line([P(*p) for p in ents["chemin-de-la-butte"]["points"]], (200, 180, 140), 1.6 * scale)
    # pond
    c.line([P(*p) for p in ents["mare"]["points"]], (90, 130, 170), 4.5 * scale)
    # hedges with their gaps
    for hid in ("haie-nord", "haie-sud", "haie-ouest"):
        e = ents[hid]
        (ax, az), (bx_, bz) = e["points"]
        steps = 160
        seg = []
        for s in range(steps + 1):
            t = s / steps
            x, z = ax + (bx_ - ax) * t, az + (bz - az) * t
            outside = not (x0w <= x <= x1w and z0w <= z <= z1w)
            gap = outside or any(math.hypot(x - g0, z - g1) < gr for g0, g1, gr in e["trouees"])
            if gap:
                if len(seg) > 1:
                    c.line(seg, (78, 112, 60) if hid != "haie-nord" else (110, 170, 90), 2.2 * scale)
                seg = []
            else:
                seg.append(P(x, z))
        if len(seg) > 1:
            c.line(seg, (78, 112, 60) if hid != "haie-nord" else (110, 170, 90), 2.2 * scale)
        for g0, g1, gr in e["trouees"]:
            if hid == "haie-nord" and [g0, g1, gr] == [-8, 3, 6]:
                gx_, gz_ = P(g0, g1)
                c.ring(gx_, gz_, gr * scale, ADDED, 1.4)
                c.text(gx_ + gr * scale + 6, gz_ - 8, "gap c6", 11, ADDED, "Medium", anchor="lm")
    # trees
    for e in SCENE["entities"]:
        if e["kind"] == "feuillu":
            tx, tz = P(*e["at"])
            sel = e["id"] == "noyer"
            c.dot(tx, tz, e["couronne"] * scale, (70, 110, 60, 220) if not sel else (110, 160, 90, 240))
            if sel:
                c.ring(tx, tz, e["couronne"] * scale + 3, TEXT, 1.6)
    # buildings
    for bid in ("logis", "fournil", "grange"):
        e = ents[bid]
        bx_, bz = e["at"]
        w, d = e["largeur"], e["largeur"] * .6
        a = e["cap"]
        pts = []
        for sx, sz in ((-w / 2, -d / 2), (w / 2, -d / 2), (w / 2, d / 2), (-w / 2, d / 2)):
            pts.append(P(bx_ + sx * math.cos(a) - sz * math.sin(a), bz + sx * math.sin(a) + sz * math.cos(a)))
        c.polygon(pts, fill=(200, 196, 186, 255), outline=(60, 60, 64, 255))
        short = {"logis": "Logis", "fournil": "Fournil", "grange": "Grange"}[bid]
        lx, lz = P(bx_ - w / 2, bz)
        tw = c.width(short, 11, "Medium") + 12
        c.scrim(lx - tw - 6, lz - 9, tw, 18, 5)
        c.text(lx - tw, lz, short, 11, TEXT2, "Medium", anchor="lm")
    mx, mz = P(*ents["moulin"]["at"])
    c.dot(mx, mz, 3 * scale, (230, 226, 214))
    for k in range(4):
        a = .5 + k * math.pi / 2
        c.line([(mx, mz), (mx + math.cos(a) * 6 * scale, mz + math.sin(a) * 6 * scale)], (230, 226, 214), 1.6)
    c.text(mx, mz + 3 * scale + 12, "Moulin", 11, TEXT, "Medium", anchor="mm")
    # views: eye, cone of 62 degrees towards the target
    for v in SCENE["views"]:
        ex, ez = v["eye"]
        tgt = ents[v["target"]["entity"]]["at"] if isinstance(v["target"], dict) else (v["target"][0], v["target"][2])
        ang = math.atan2(tgt[1] - ez, tgt[0] - ex)
        sel = v["name"] == "la-ferme"
        L = 26
        half = math.radians(31)
        e1 = P(ex + L * math.cos(ang - half), ez + L * math.sin(ang - half))
        e2 = P(ex + L * math.cos(ang + half), ez + L * math.sin(ang + half))
        E = P(ex, ez)
        c.polygon([E, e1, e2], fill=tint(PROGRESS, .34 if sel else .08), outline=tint(PROGRESS, 1 if sel else .35),
                  w=1.8 if sel else 1)
        c.dot(E[0], E[1], 5, PROGRESS if sel else TEXT2)
        names = {"arrivee": "Arrival", "la-ferme": "La ferme", "du-moulin": "Du moulin", "champs": "Champs"}
        c.scrim(E[0] + 8, E[1] - 11, c.width(names[v["name"]], 11.5, "Medium") + 14, 22, 6)
        c.text(E[0] + 15, E[1], names[v["name"]], 11.5, TEXT, "Medium", anchor="lm")
    # overlays
    seg = ["Board", "Live", "Map"]
    sw = c.seg_width(seg)
    c.box(VX + VW / 2 - sw / 2 - 3, VY + 8, sw + 6, 32, SCRIM, 9)
    c.segmented(VX + VW / 2 - sw / 2, VY + 11, seg, 2)
    pw_ = c.width("Plan  rev_7873a68a", 12.5, "Medium") + 20
    c.scrim(VX + 10, VY + 10, pw_, 28)
    c.text(VX + 20, VY + 24, "Plan", 12.5, TEXT, "Medium", anchor="lm")
    c.text(VX + 20 + c.width("Plan  ", 12.5, "Medium"), VY + 24, "rev_7873a68a", 11.5, TEXT2, mono=True, anchor="lm")
    lx = VX + VW - 300
    c.scrim(lx, VY + 10, 290, 28)
    tx = lx + 10
    for label, on in (("Entities", True), ("Gaps", True), ("Views", True), ("Walk", False), ("Grid", True)):
        tx += c.chip(tx, VY + 14, label, TEXT if on else TEXT3, white(.12) if on else white(.04), 11, 20) + 4
    # scale bar and north
    sx0, sy0 = VX + 20, VY + vh - 30
    c.box(sx0, sy0, 10 * scale, 3, TEXT)
    c.text(sx0 + 10 * scale + 8, sy0 + 2, "10 m", 11.5, TEXT2, "Medium", anchor="lm")
    c.text(VX + VW - 24, VY + vh - 28, "N ↑", 12, TEXT2, "Medium", anchor="rm")
    activity_dock(c, dock)
    x0, pw = right_panel(c)
    y = outliner(c, x0, pw, TB, selected=("noyer",), open_groups=("Trees",), max_y=420)
    y = inspector_tabs(c, x0, y + 8, "Place")
    c.text(x0, y + 10, "View  La ferme", 15, TEXT, "SemiBold", anchor="lm")
    y += 30

    def row(label, val, unit=""):
        nonlocal y
        c.text(x0, y + 12, label, 12, TEXT2, anchor="lm")
        c.text(x0 + pw, y + 12, val + unit, 12, TEXT, mono=True, anchor="rm")
        y += 28

    row("Eye", "[-6, 8]")
    row("Target", "[-24, 3, -10]")
    row("Focal", "62°", "  (walker)")
    row("Lights", "2")
    y += 6
    bx = x0
    bx += c.button(bx, y, "Open on Board", size=12) + 6
    c.button(bx, y, "Walk from here", size=12)
    return c


def view_live():
    c = Canvas()
    shell(c, "Moulin de la Basse-Vive", selected="Moulin de la Basse-Vive", facts=[
        ("Service 127.0.0.1:47830", SUCCESS), ("Godot 4.8 stable", None), ("Playing, sound on", SUCCESS),
        ("1 agent: Main", PROGRESS)])
    dock = 690
    # Godot's window sits above Levelsmith's (spike of 17 December): nothing is drawn over the game, the controls
    # live in a strip above it and the hints below it.
    strip = 44
    c.box(VX, VY, VW, strip, (22, 22, 25))
    c.hline(VX, VY + strip - 1, VW)
    c.dot(VX + 18, VY + 22, 4, SUCCESS)
    c.text(VX + 30, VY + 22, "Live", 12.5, TEXT, "SemiBold", anchor="lm")
    c.text(VX + 64, VY + 22, "res://ateliers/assemblage_tuiles/moulin-de-la-basse-vive/Visiter.tscn", 11.5, TEXT2,
           mono=True, anchor="lm", maxw=330)
    seg = ["Board", "Live", "Map"]
    sw = c.seg_width(seg)
    c.segmented(VX + VW / 2 - sw / 2 + 60, VY + 9, seg, 1)
    bx = VX + VW - 10
    for label, kind in (("Eject", "plate"), ("1x", "plate"), ("Restart", "plate"), ("Pause", "plate")):
        w = c.width(label, 12, "Medium") + 20
        bx -= w
        c.button(bx, VY + 9, label, kind, size=12)
        bx -= 6
    gy, gh = VY + strip, dock - VY - strip - 30
    # captured by the spike at exactly this viewport's size (run-2: 1926 x 1144 pixels, the view at 2x)
    c.paste(c.picture(HERE.parents[1] / "spikes/live-embed/run-2/1-godot-alone.png", VW, gh), VX, gy)
    c.box(VX, gy, VW, gh, None, 0, outline=tint(SUCCESS, .55), ow=1.5)
    c.box(VX, dock - 30, VW, 30, (22, 22, 25))
    c.text(VX + 14, dock - 15, "Click the game to play  ·  Shift+Escape gives the keyboard back to Levelsmith", 12,
           TEXT2, "Medium", anchor="lm")
    c.text(VX + VW - 14, dock - 15, "Godot 4.8 in this window, first picture in 5.6 s", 11.5, TEXT3, anchor="rm")
    # dock: the filmed walks
    frames = sorted((WALKS / "20261217-aller").glob("*.jpg"))
    film = (0, 0, 1, .86)  # the filmed frames carry the place's name at the bottom
    dock_tabs(c, dock, DOCK_TABS, "Walks")
    y = dock + 44
    walks = [("aller", "Way there", 974), ("arrivee", "Arrival", 982), ("retour", "Way back", 1099)]
    for i, (name, desc, n) in enumerate(walks):
        if i == 0:
            c.box(SB + 6, y, 300, 52, SELECTED, 7)
        c.text(SB + 18, y + 16, f"20261217-{name}", 12.5, TEXT, "Medium", mono=False, anchor="lm")
        c.text(SB + 18, y + 36, f"{desc} · {n} frames · {n / 15:.0f} s at 15 fps", 11.5, TEXT3, anchor="lm")
        y += 58
    # strip of the selected walk
    sx0, sy0, sw0 = SB + 322, dock + 48, RP - SB - 340
    k = 9
    tw = (sw0 - (k - 1) * 4) / k
    for i in range(k):
        f = frames[int(i * (len(frames) - 1) / (k - 1))]
        c.paste(c.picture(f, tw, tw * 9 / 16, box=film), sx0 + i * (tw + 4), sy0, 3)
    ty = sy0 + tw * 9 / 16 + 18
    c.box(sx0, ty, sw0, 4, TRACK if False else white(.14), 2)
    c.box(sx0, ty, sw0 * .52, 4, PROGRESS, 2)
    c.dot(sx0 + sw0 * .52, ty + 2, 6, TEXT)
    for frac, label in ((0.0, "Arrival"), (.52, "Now 0:34"), (1.0, "Mill")):
        c.text(sx0 + sw0 * frac, ty + 18, label, 11.5, TEXT2 if label != "Now 0:34" else TEXT, "Medium",
               anchor="ma" if 0 < frac < 1 else ("la" if frac == 0 else "ra"))
    by = ty + 44
    bx = sx0
    bx += c.button(bx, by, "Replay", icon="play", size=12) + 6
    bx += c.button(bx, by, "Film again", size=12) + 6
    c.button(bx, by, "Open as clip", size=12)
    x0, pw = right_panel(c)
    y = outliner(c, x0, pw, TB, selected=(), open_groups=("Buildings",), max_y=380)
    y = inspector_tabs(c, x0, y + 8, "Place")
    c.text(x0, y + 10, "Moulin de la Basse-Vive", 15, TEXT, "SemiBold", anchor="lm")
    y += 28
    w = c.chip(x0, y, "Semi-open", TEXT2)
    c.chip(x0 + w + 6, y, "Dressed from V06", TEXT, white(.12))
    y += 34
    for label, val in (("Style", "doux_fleurs"), ("Focal", "62° (walker)"), ("Walks filmed", "3")):
        c.text(x0, y + 12, label, 12, TEXT2, anchor="lm")
        c.text(x0 + pw, y + 12, val, 12, TEXT, mono=True, anchor="rm")
        y += 28
    # the mini map moved here from the game: nothing can be drawn over the running game
    y += 8
    mh = STATUS - y - 16
    c.box(x0, y, pw, mh, (16, 17, 17), 8)
    c.text(x0 + 10, y + 14, "Player on the plan", 11.5, TEXT2, "Medium", anchor="lm")
    pts = [(-6, 48), (-4, 24), (0, 4), (4, -12), (7, -22)]
    P = lambda x, z: (x0 + pw / 2 + x * 3.2, y + mh / 2 + 8 + (z - 13) * (mh - 40) / 80)  # noqa: E731
    c.line([P(*p) for p in pts], (200, 180, 140), 3)
    c.dot(*P(8, -30), 6, TEXT)
    c.text(P(8, -30)[0] + 10, P(8, -30)[1], "Moulin", 11, TEXT2, "Medium", anchor="lm")
    px, pz = P(-2.5, 30)
    c.dot(px, pz, 5, PROGRESS)
    c.ring(px, pz, 10, tint(PROGRESS, .5), 1.2)
    return c


def view_style():
    c = Canvas()
    shell(c, "V06 Moulin, pastorale")
    dock = 700
    vh = dock - TB
    half = VW // 2
    c.paste(c.picture(STYLE_JEU / "fin-d-apres-midi__du-moulin.png", half - 1, vh), VX, VY)
    c.paste(c.picture(RUN13 / "fin-d-apres-midi__du-moulin.png", VW - half, vh), VX + half, VY)
    c.box(VX + half - 1, VY, 2, vh, TEXT)
    for x, label, ref in [(VX + 10, "Style jeu", "run 20261216-233510"), (VX + half + 10, "Style doux", "run 13")]:
        w = c.width(label, 12.5, "SemiBold") + c.width(ref, 11.5, mono=True) + 34
        c.scrim(x, VY + 10, w, 28)
        c.text(x + 10, VY + 24, label, 12.5, TEXT, "SemiBold", anchor="lm")
        c.text(x + 20 + c.width(label, 12.5, "SemiBold"), VY + 24, ref, 11.5, TEXT2, mono=True, anchor="lm")
    c.scrim(VX + 10, VY + vh - 40, 300, 30)
    c.text(VX + 20, VY + vh - 25, "Du moulin  ·  Late afternoon", 12.5, TEXT, "Medium", anchor="lm")
    c.chip(VX + 210, VY + vh - 35, "Zoom 100 %", TEXT2, white(.06), 11.5, 20)
    activity_dock(c, dock, active_filter=3)
    x0, pw = right_panel(c)
    y = TB
    c.segmented(x0, y + 12, ["Details", "Style", "Place"], 1)
    y += 52
    c.text(x0, y + 10, "Style chain of V06", 15, TEXT, "SemiBold", anchor="lm")
    y += 30
    chain = ["jeu", "doux", "doux_sols", "doux_pre", "doux_fleurs"]
    styles = {n: json.loads((GAME / f"experiences/levelsmith/styles/{n}.json").read_text("utf8")) for n in chain}
    for i, n in enumerate(chain):
        st = styles[n]
        cur = n == "doux_fleurs"
        sel = n == "doux"
        h = 52
        if sel:
            c.box(RP + 8, y, c.w - RP - 16, h, SELECTED, 7)
        c.dot(x0 + 6, y + 16, 5, TEXT if cur else (TEXT2 if not sel else TEXT))
        if i < len(chain) - 1:
            c.box(x0 + 5.5, y + 22, 1, h - 12, white(.25))
        c.text(x0 + 22, y + 16, n, 13, TEXT, "Medium", mono=True, anchor="lm")
        if cur:
            c.chip(x0 + 30 + c.width(n, 13, "Medium", True), y + 6, "current", TEXT, white(.12), 11, 20)
        c.text(x0 + 22, y + 36, st.get("titre", ""), 11.5, TEXT3, anchor="lm", maxw=pw - 30)
        y += h + 4
    c.hline(x0, y + 4, pw)
    y += 16
    c.text(x0, y + 10, "doux", 15, TEXT, "SemiBold", mono=True, anchor="lm")
    c.text(x0 + 52, y + 10, "on jeu", 12, TEXT3, anchor="lm")
    y += 28
    y = c.para(x0, y, pw, "Same style as the game, a cleaner canvas: no paper grain, no sharpening, hollows halved, "
                          "ink at 60 %.", 12.5, TEXT2) + 8
    for label, frac, val in (("Grain", 0.0, "0.0"), ("Hollows", .5, "0.5"), ("Ink", .6, "0.6")):
        c.text(x0, y + 12, label, 12, TEXT2, anchor="lm")
        c.slider(x0 + 80, y, pw - 80, frac, val)
        y += 32
    y += 6
    c.text(x0, y + 8, "Reason", 11, TEXT3, "SemiBold", anchor="lm")
    y += 22
    y = c.para(x0, y, pw, "Le joueur, le 17 décembre 2026 : le style est magnifique mais « un peu trop "
                          "photoréaliste », « plein de petits points partout ».", 12.5, TEXT) + 10
    bx = x0
    bx += c.button(bx, y, "Compare with jeu", size=12) + 6
    c.button(bx, y, "Apply to V06", "primary", size=12)
    return c


def view_cost():
    c = Canvas()
    shell(c, "Moulin de la Basse-Vive", selected="Moulin de la Basse-Vive")
    dock = 430
    vh = dock - TB
    c.paste(c.picture(OUTPUT / "styles/rendu/moulin-de-la-basse-vive/20261217-065533/modulaires/du-moulin.jpg", VW, vh,
                      box=(.06, .1, 1, 1)), VX, VY)
    board_pickers(c, VX, VY, VW, view="Du moulin", light="Late afternoon", run="Place render, 17 Dec", compare=None)
    dock_tabs(c, dock, DOCK_TABS, "Cost")
    st = PROFILE["stations"]
    fam = {}
    for station in ("arrivee", "du-moulin"):
        for k, v in st[station]["familles"].items():
            fam.setdefault(k, {})[station] = v["gpu_ms"]
    a, m = st["arrivee"]["gpu_ms"], st["du-moulin"]["gpu_ms"]
    grass_a = st["arrivee"]["familles"]["herbe_touffes.gdshader"]["gpu_ms"]
    grass_m = st["du-moulin"]["familles"]["herbe_touffes.gdshader"]["gpu_ms"]
    y = dock + 46
    sentence = (f"Bound by grass: {grass_m / m * 100:.0f} % of Du moulin ({m:.2f} ms GPU at 1920 × 1080) and "
                f"{grass_a / a * 100:.0f} % of Arrival ({a:.2f} ms). Glass adds 3.17 ms at Du moulin only.")
    c.text(SB + 14, y + 8, sentence, 13, TEXT, "Medium", anchor="lm", maxw=VW - 28)
    y += 26
    x = filters(c, SB + 12, y, [("GPU", None), ("CPU", None)], 0)
    x += 10
    for label in ("Measure again", "Compare with …", "Source: profil-actuel.json"):
        x += c.button(x, y - 2, label, size=12, h=26) + 6
    y += 36
    c.hline(SB + 1, y, VW)
    y += 8
    c.text(SB + 14, y + 10, "Shader family", 11.5, TEXT3, "SemiBold", anchor="lm")
    colx = {"arrivee": SB + 330, "du-moulin": SB + 640}
    c.text(colx["arrivee"], y + 10, f"Arrival  {a:.2f} ms", 11.5, TEXT3, "SemiBold", anchor="lm")
    c.text(colx["du-moulin"], y + 10, f"Du moulin  {m:.2f} ms", 11.5, TEXT3, "SemiBold", anchor="lm")
    y += 24
    order = sorted(fam, key=lambda k: -max(fam[k].values()))
    names = {"herbe_touffes.gdshader": "grass tufts", "lieu.scn::Shader_f0xx3": "place shader f0xx3",
             "lieu.scn::Shader_rogca": "place shader rogca", "verre.gdshader": "glass",
             "lieu.scn::Shader_ik7fl": "place shader ik7fl", "shader_inclus:": "included shader",
             "cultures.gdshader": "crops", "ecorce.gdshader": "bark", "terre.gdshader": "earth"}
    inv = PROFILE["inventaire"]
    for k in order:
        if y > STATUS - 24:
            break
        c.text(SB + 14, y + 10, names.get(k, k.replace(".gdshader", "")), 12.5, TEXT, anchor="lm", maxw=170)
        inst = inv.get(k, {}).get("instances")
        if inst:
            c.text(SB + 200, y + 10, f"{inst:,} inst.".replace(",", " "), 11, TEXT3, mono=True, anchor="lm")
        for station, x0 in colx.items():
            v = fam[k].get(station, 0)
            full = 260
            if v > .5:
                c.box(x0, y + 4, full * v / 14, 12, tint(WAITING if v > 5 else TEXT2, .7 if v > 5 else .35), 3)
            c.text(x0 + (full * max(v, 0) / 14 if v > .5 else 0) + 8, y + 10, f"{v:.2f}", 11.5,
                   TEXT if v > .5 else TEXT3, mono=True, anchor="lm")
        y += 22
    c.text(RP - 14, dock + 87, "Under 0.5 ms: within the noise (±0.5 ms)", 11.5, TEXT3, anchor="rm")
    x0, pw = right_panel(c)
    y = outliner(c, x0, pw, TB, open_groups=("Buildings",), max_y=420)
    y = inspector_tabs(c, x0, y + 8, "Place")
    c.text(x0, y + 10, "Budget", 15, TEXT, "SemiBold", anchor="lm")
    y += 30
    for label, val, col in (("Target", "16.7 ms (60 fps)", TEXT), ("Arrival", f"{a:.2f} ms", SUCCESS),
                            ("Du moulin", f"{m:.2f} ms", WAITING)):
        c.text(x0, y + 12, label, 12, TEXT2, anchor="lm")
        c.dot(x0 + pw - c.width(val, 12, mono=True) - 12, y + 12, 3.5, col) if col != TEXT else None
        c.text(x0 + pw, y + 12, val, 12, TEXT, mono=True, anchor="rm")
        y += 28
    y += 8
    c.para(x0, y, pw, "Measured by outils/profiler_lieu.gd: one shader family hidden at a time, two passes per variant.",
           12, TEXT3)
    return c


def view_agent():
    c = Canvas()
    shell(c, "V06 Moulin, pastorale", rendering=True, follow=True,
          facts=[("Service 127.0.0.1:47830", SUCCESS), ("Godot 4.8 stable", None), ("Rendering 5 of 8", PROGRESS),
                 ("1 agent: Main", PROGRESS)], working=("V06 Moulin, pastorale",), attention=())
    dock = 520
    vh = dock - TB
    c.paste(c.picture(RUN13 / "fin-d-apres-midi__arrivee.png", VW, vh), VX, VY)
    board_pickers(c, VX, VY, VW, run="Run 14, rendering", compare="Compare with run 13")
    bracket(c, 948, 110, 1222, 440, "Le vieux noyer", "noyer", color=PROGRESS)
    thumbs(c, VX + 10, VY + vh - 104, RUN13, pending=((1, 1), (1, 2), (1, 3)))
    # dock: the conversation with Main, Hideout's transcript
    tabs = [("Main", None)] + DOCK_TABS
    dock_tabs(c, dock, tabs, "Main")
    y = dock + 48
    bubble = "@noyer le feuillage est trop sombre à l'arrivée, il bouche la lecture du moulin. Éclaircis-le un peu."
    bw = min(560, c.width(bubble, 13) + 28)
    c.box(RP - 16 - bw, y, bw, 52, white(.07), 12)
    c.para(RP - 16 - bw + 14, y + 9, bw - 28, bubble, 13, TEXT)
    y += 66
    steps = [("ok", "Read #noyer: feuillage [0.16, 0.28, 0.12], repoussoir of Arrival"),
             ("ok", "Change c12 « éclaircit le feuillage du vieux noyer », 1 op, rev_7873a68a → rev_5d10c2e4"),
             ("ok", "Critics: none on Arrival or La ferme"),
             ("run", "Rendering run 14: 5 of 8 images")]
    for kind, label in steps:
        if kind == "ok":
            c.check(SB + 22, y + 12)
        else:
            c.ring(SB + 27, y + 12, 5, PROGRESS, 1.6)
        c.text(SB + 44, y + 12, label, 13, TEXT if kind == "run" else TEXT2, anchor="lm", maxw=VW - 80)
        y += 26
    y += 6
    c.box(SB + 14, y, VW - 28, 66, white(.04), 10, outline=white(.10))
    c.text(SB + 30, y + 18, "c12  éclaircit le feuillage du vieux noyer", 13, TEXT, "Medium", anchor="lm")
    c.text(SB + 30, y + 44, "set  #noyer  feuillage", 12, TEXT2, mono=True, anchor="lm")
    px = SB + 210
    px += c.text(px, y + 44, "[0.16, 0.28, 0.12]", 12, REMOVED, mono=True, anchor="lm") + 10
    px += c.text(px, y + 44, "→", 12, TEXT3, mono=True, anchor="lm") + 10
    c.text(px, y + 44, "[0.22, 0.36, 0.16]", 12, ADDED, mono=True, anchor="lm")
    c.button(RP - 150, y + 20, "Diff", size=12)
    c.button(RP - 96, y + 20, "Revert", size=12)
    composer(c, SB + 14, STATUS - 56, VW - 28, placeholder="Reply to Main", mention=None)
    x0, pw = right_panel(c)
    y = outliner(c, x0, pw, TB, selected=("noyer",), open_groups=("Trees",))
    y = inspector_tabs(c, x0, y + 8, "Details")
    c.text(x0, y + 10, "Le vieux noyer", 15, TEXT, "SemiBold", anchor="lm")
    c.chip(x0 + pw - 120, y, "changing", PROGRESS, tint(PROGRESS, .18), 11.5, 20, dot_color=PROGRESS)
    y += 34
    c.text(x0, y + 12, "Foliage", 12, TEXT2, anchor="lm")
    c.box(x0 + 92, y, 24, 24, (41, 71, 31), 5)
    c.text(x0 + 124, y + 12, "→", 12, TEXT3, anchor="lm")
    c.box(x0 + 140, y, 24, 24, (56, 92, 41), 5)
    c.text(x0 + 174, y + 12, "0.22  0.36  0.16", 12, TEXT, mono=True, anchor="lm")
    y += 36
    c.para(x0, y, pw, "Following Main: the editor opens what the agent touches, as it happens. Any click of yours "
                      "stops following.", 12, TEXT3)
    return c


def view_review():
    c = Canvas()
    shell(c, "Review · blind pair 1 of 4", selected="V06 Moulin, pastorale")
    dock = 540
    vh = dock - TB
    c.box(VX, VY, VW, vh, GROUND)
    q = "Which reads better as a pastoral arrival?"
    c.text(VX + VW / 2, VY + 34, q, 17, TEXT, "SemiBold", anchor="mm")
    c.text(VX + VW / 2, VY + 58, "Same view, same light. The styles are hidden until you choose.", 12.5, TEXT3,
           anchor="mm")
    iw = (VW - 60) / 2
    ih = iw * 9 / 16
    iy = VY + 80
    for i, run in enumerate((RUN13, STYLE_JEU)):
        ix = VX + 20 + i * (iw + 20)
        c.paste(c.picture(run / "matin-de-brume__arrivee.png", iw, ih), ix, iy, 8)
        c.scrim(ix + 10, iy + 10, 34, 28)
        c.text(ix + 27, iy + 24, "AB"[i], 13, TEXT, "SemiBold", anchor="mm")
    by = iy + ih + 22
    labels = [("←  Left is better", "plate"), ("Can't tell", "plate"), ("Right is better  →", "plate")]
    total = sum(c.width(t, 13, "Medium") + 28 for t, _ in labels) + 24
    bx = VX + VW / 2 - total / 2
    for t, kind in labels:
        bx += c.button(bx, by, t, kind, size=13, pad=14, h=32) + 12
    c.text(VX + VW / 2, by + 52, "Keys: Left, Right, Down. Your answers calibrate the judge.", 12, TEXT3, anchor="mm")
    dock_tabs(c, dock, DOCK_TABS, "Verdicts")
    y = filters(c, SB + 12, dock + 44, [("Blind pairs", 4), ("Verdicts", 0)], 0)
    y = dock + 78
    c.hline(SB + 1, y, VW)
    y += 6
    pairs = [("Arrival", "Morning mist", "matin-de-brume__arrivee.png", "Judging now"),
             ("Arrival", "Late afternoon", "fin-d-apres-midi__arrivee.png", "Waiting"),
             ("Du moulin", "Morning mist", "matin-de-brume__du-moulin.png", "Waiting"),
             ("Du moulin", "Late afternoon", "fin-d-apres-midi__du-moulin.png", "Waiting")]
    for i, (view, light, img, state) in enumerate(pairs):
        if i == 0:
            c.box(SB + 6, y, VW - 12, 44, SELECTED, 7)
        c.text(SB + 18, y + 22, f"{i + 1}", 12, TEXT3, mono=True, anchor="lm")
        c.paste(c.picture(RUN13 / img, 56, 32), SB + 40, y + 6, 3)
        c.paste(c.picture(STYLE_JEU / img, 56, 32), SB + 100, y + 6, 3)
        c.text(SB + 172, y + 22, f"V06 · {view} · {light}", 13, TEXT, anchor="lm")
        c.text(SB + 470, y + 22, "doux vs jeu, sides drawn at random", 12, TEXT3, anchor="lm")
        c.dot(RP - 110, y + 22, 3.5, PROGRESS if i == 0 else WAITING)
        c.text(RP - 100, y + 22, state, 12, TEXT2, "Medium", anchor="lm")
        y += 48
    c.text(SB + 14, y + 18, "No verdicts yet. Verdicts you give will appear here, beside what they judged.", 12.5,
           TEXT3, anchor="lm")
    x0, pw = right_panel(c)
    y = TB + 14
    c.text(x0, y + 10, "Verdict on run 13", 15, TEXT, "SemiBold", anchor="lm")
    y += 32
    c.segmented(x0, y, ["Whole run", "This view and light"], 0)
    y += 42
    for i, (t, col) in enumerate((("Keep", SUCCESS), ("Rework", WAITING), ("Reject", DANGER))):
        bx = x0 + i * ((pw + 8) / 3)
        c.box(bx, y, (pw - 16) / 3, 34, tint(col, .16), 8, outline=tint(col, .5))
        c.text(bx + (pw - 16) / 6, y + 17, t, 13, TEXT, "Medium", anchor="mm")
    y += 48
    c.box(x0, y, pw, 96, white(.05), 8)
    c.text(x0 + 12, y + 14, "What should change, in your words", 12.5, TEXT3)
    y += 110
    c.button(x0, y, "Give verdict", "primary", size=12.5)
    y += 50
    c.hline(x0, y, pw)
    y += 14
    c.text(x0, y + 8, "Waiting for you", 11, TEXT3, "SemiBold", anchor="lm")
    y += 26
    for t, sub in (("Blind pairs", "4 on V06"), ("Run 13 of V06", "no verdict"), ("Moulin de la Basse-Vive",
                                                                                  "walk 20261217-retour, no verdict")):
        c.dot(x0 + 4, y + 12, 3.5, WAITING)
        c.text(x0 + 16, y + 12, t, 12.5, TEXT, anchor="lm")
        c.text(x0 + pw, y + 12, sub, 11.5, TEXT3, anchor="rm")
        y += 28
    return c


def view_home():
    c = Canvas()
    shell(c, "Project overview", selected="Project", style=None)
    x0, y = SB + 28, TB + 24
    c.text(x0, y + 14, "Advanced Roguelike Prototype", 22, TEXT, "SemiBold", anchor="lm")
    c.text(x0, y + 42, "5 zones · 10 places · 6 studies · Godot 4.8 · branch codex/aubepine-sandbox", 12.5, TEXT3,
           anchor="lm")
    y += 66
    x = filters(c, x0, y, [("All", 16), ("Open", 5), ("Semi-open", 7), ("Underground", 4), ("Waiting for you", 3)])
    c.select(RP - 28 - 170, y - 2, 170, "Recently changed", h=26)
    y += 40
    cards = [
        ("Moulin de la Basse-Vive", "Place · Semi-open", OUTPUT / "styles/rendu/moulin-de-la-basse-vive/20261217-065533/modulaires/arrivee.jpg",
         "Style doux_fleurs, dressed from V06", ("Render 3 changes behind", WAITING)),
        ("V06 Moulin, pastorale", "Study · 13 runs", RUN13 / "fin-d-apres-midi__du-moulin.png",
         "c11 le style « doux_fleurs », 07:01", ("Waiting for your verdict", WAITING)),
        ("Creux des Verriers", "Zone G · Underground",
         OUTPUT / "zones/g-creux-des-verriers/film-grande-salle-perte/image-1.png",
         "Main is walking the caves", ("Agent at work", PROGRESS)),
        ("Pas de l'Arche", "Zone F · Open", OUTPUT / "zones/f-pas-de-l-arche/verification-v12d/25-v4-ouest.jpg",
         "Checked at 25 stations, 17 Dec", ("Up to date", SUCCESS)),
        ("Moutier", "Zone D · Semi-open", OUTPUT / "styles/rendu/d-moutier/20261217-072518/relief/parvis.jpg",
         "Style relief tried on the parvis", ("Up to date", SUCCESS)),
        ("V04 Vires, vertige", "Study · 2 runs", None, "Latest run 16 Dec 21:31", ("Up to date", SUCCESS)),
    ]
    v04 = OUTPUT / "vignettes" / "v04_vires_vertige"
    runs = sorted([d for d in v04.glob("*") if d.is_dir()]) if v04.exists() else []
    if runs and (runs[-1] / "matin-d-altitude__vire.png").exists():
        cards[5] = cards[5][:2] + (runs[-1] / "matin-d-altitude__vire.png",) + cards[5][3:]
    hud = (.1, .12, .9, .84)  # game captures carry the HUD in their corners
    cw = (RP - SB - 56 - 2 * 16) / 3
    ih = cw * 9 / 16
    for i, (name, kind, img, line, (state, col)) in enumerate(cards):
        cx = x0 + (i % 3) * (cw + 16)
        cy = y + (i // 3) * (ih + 104)
        c.box(cx, cy, cw, ih + 88, RAISED_CARD, 10, outline=white(.06))
        if img and Path(img).exists():
            game_capture = "vignettes" not in str(img)
            c.paste(c.picture(img, cw, ih, box=hud if game_capture else None), cx, cy, 10)
            c.box(cx, cy + ih - 10, cw, 10, RAISED_CARD)
        else:
            c.box(cx, cy, cw, ih, white(.04), 10)
            c.text(cx + cw / 2, cy + ih / 2, "Not rendered yet", 12.5, TEXT3, anchor="mm")
        c.text(cx + 14, cy + ih + 18, name, 14, TEXT, "SemiBold", anchor="lm", maxw=cw - 28)
        c.text(cx + 14, cy + ih + 40, kind, 12, TEXT3, anchor="lm")
        c.text(cx + 14, cy + ih + 60, line, 12, TEXT2, anchor="lm", maxw=cw - 28)
        c.dot(cx + 18, cy + ih + 78, 3.5, col)
        c.text(cx + 28, cy + ih + 78, state, 11.5, TEXT2, "Medium", anchor="lm")
    # right panel: agents and what waits
    x0r, pw = right_panel(c)
    yy = TB + 14
    c.text(x0r, yy + 10, "Agents", 13, TEXT, "SemiBold", anchor="lm")
    yy += 30
    for name, what, col in (("Main · scenes", "walking Creux des Verriers", PROGRESS),
                            ("Main · tool", "designing this editor", PROGRESS), ("Critic", "idle", None)):
        c.dot(x0r + 5, yy + 12, 4, col or TEXT3)
        c.text(x0r + 18, yy + 12, name, 12.5, TEXT, "Medium", anchor="lm")
        c.text(x0r + pw, yy + 12, what, 12, TEXT3, anchor="rm")
        yy += 28
    yy += 10
    c.hline(x0r, yy, pw)
    yy += 14
    c.text(x0r, yy + 10, "Waiting for you", 13, TEXT, "SemiBold", anchor="lm")
    yy += 30
    for t, sub in (("4 blind pairs", "V06, doux vs jeu"), ("Verdict on run 13", "V06"),
                   ("Render behind", "Moulin de la Basse-Vive")):
        c.dot(x0r + 5, yy + 12, 3.5, WAITING)
        c.text(x0r + 18, yy + 12, t, 12.5, TEXT, anchor="lm")
        c.text(x0r + pw, yy + 12, sub, 12, TEXT3, anchor="rm")
        yy += 28
    yy += 10
    c.hline(x0r, yy, pw)
    yy += 14
    c.text(x0r, yy + 10, "Today", 13, TEXT, "SemiBold", anchor="lm")
    yy += 30
    for t, label in (("07:01", "V06: le style « doux_fleurs »"), ("06:38", "Moulin: style doux_pre written"),
                     ("05:26", "V06: le style « doux_pre »"), ("04:08", "V06: le style « doux_sols »"),
                     ("03:16", "V06 rendered, 8 images"), ("02:34", "V06: le style « doux »")):
        c.text(x0r, yy + 12, t, 12, TEXT3, mono=True, anchor="lm")
        c.text(x0r + 50, yy + 12, label, 12.5, TEXT2, anchor="lm", maxw=pw - 50)
        yy += 26
    return c


CREUX_PAIRS = OUTPUT / "zones/g-creux-des-verriers/avant-apres-salles-sombres.jpg"
CREUX_STATIONS = ["01-carrefour", "04-pied", "05-fond-du-puits", "10-reserve", "12-lac", "14-fraude"]


def creux_pair(k, side):
    """Crop station k's before (side 0) or after (side 1) out of the before-and-after board, without the HUD."""
    top, row = 24 / 2316, (2316 - 0) / 6 / 2316
    t = k * row + top
    l = side * .5
    return (l + .02, t + .05, l + .48, t + row - .045)


def view_deliverables():
    c = Canvas()
    shell(c, "Deliverables", selected="Deliverables", style=None)
    # list of deliverables, newest first
    lx, lw = SB + 1, 330
    c.box(lx, TB, lw, STATUS - TB, (21, 21, 24))
    c.vline(lx + lw, TB, STATUS - TB)
    c.text(lx + 16, TB + 24, "Deliverables", 15, TEXT, "SemiBold", anchor="lm")
    filters(c, lx + 14, TB + 44, [("Waiting", 3), ("Kept", 0), ("All", 4)], 0)
    y = TB + 80
    items = [
        ("20:53", "Pas de l'Arche", "Checked at 45 stations", "Main · scenes",
         OUTPUT / "zones/f-pas-de-l-arche/verification-v12d/25-v4-ouest.jpg", (.1, .12, .9, .84), "Waiting"),
        ("11:51", "Creux des Verriers", "Dark rooms lit, six stations before and after", "Main · scenes",
         CREUX_PAIRS, creux_pair(4, 1), "Waiting"),
        ("07:01", "Moulin de la Basse-Vive", "Modular flowers: style doux_fleurs", "Main",
         OUTPUT / "styles/rendu/moulin-de-la-basse-vive/20261217-065533/modulaires/arrivee.jpg", (.1, .12, .9, .84),
         "Waiting"),
        ("Yesterday", "V06 Moulin, pastorale", "Opened the view of the farm (c6)", "Main",
         AFTER_C6 / "fin-d-apres-midi__la-ferme.png", None, "No verdict"),
    ]
    for i, (t, place, what, who, img, box, state) in enumerate(items):
        sel = i == 1
        h = 84
        if sel:
            c.box(lx + 8, y, lw - 16, h, SELECTED, 8)
        c.paste(c.picture(img, 96, 54, box=box), lx + 16, y + 15, 5)
        c.text(lx + 124, y + 18, place, 13, TEXT, "SemiBold" if sel else "Medium", anchor="lm",
               maxw=lw - 150 - c.width(t, 11.5))
        c.text(lx + lw - 16, y + 18, t, 11.5, TEXT3, anchor="rm")
        c.text(lx + 124, y + 39, what, 12, TEXT2, anchor="lm", maxw=lw - 140)
        c.dot(lx + 128, y + 61, 3.2, WAITING if state == "Waiting" else TEXT3)
        c.text(lx + 138, y + 61, f"{state} · {who}", 11.5, TEXT3, anchor="lm")
        y += h + 6
    # the deliverable
    dx, dw = lx + lw + 24, RP - (lx + lw) - 48
    y = TB + 22
    c.text(dx, y + 10, "Creux des Verriers: dark rooms lit", 20, TEXT, "SemiBold", anchor="lm")
    y += 34
    x = dx
    for label, col in (("Zone G · Underground", None), ("Main · scenes", PROGRESS), ("17 Dec 11:51", None),
                       ("Waiting for your verdict", WAITING)):
        x += c.chip(x, y, label, TEXT2, white(.07), 11.5, 22, dot_color=col) + 6
    y += 36
    x = dx
    x += c.button(x, y, "Play in Live", "primary", icon="play", size=13, h=32, pad=14) + 8
    x += c.button(x, y, "Open the place", size=13, h=32, pad=14) + 8
    x += c.button(x, y, "Watch the walk", size=13, h=32, pad=14) + 8
    y += 48
    y = c.para(dx, y, dw, "Six stations of the caves read too dark to find the way. Lanterns and wall lamps now mark "
                          "the crossings, the foot of the well, the reserve, the lake and the fraud gallery.", 13.5,
               TEXT) + 10
    # before and after, the selected station large
    half = (dw - 12) / 2
    ih = half * 9 / 16
    for side, label in ((0, "Before"), (1, "After")):
        px = dx + side * (half + 12)
        c.paste(c.picture(CREUX_PAIRS, half, ih, box=creux_pair(4, side)), px, y, 8)
        c.scrim(px + 10, y + 10, c.width(label + "  12-lac", 12, "Medium") + 20, 26)
        c.text(px + 20, y + 23, label, 12, TEXT, "SemiBold", anchor="lm")
        c.text(px + 20 + c.width(label + "  ", 12, "SemiBold"), y + 23, "12-lac", 11.5, TEXT2, mono=True,
               anchor="lm")
    y += ih + 14
    tw = (dw - 5 * 8) / 6
    for k, name in enumerate(CREUX_STATIONS):
        px = dx + k * (tw + 8)
        c.paste(c.picture(CREUX_PAIRS, tw, tw * 9 / 16, box=creux_pair(k, 1)), px, y, 4)
        if name == "12-lac":
            c.box(px - 2, y - 2, tw + 4, tw * 9 / 16 + 4, None, 5, outline=TEXT, ow=1.5)
        c.text(px, y + tw * 9 / 16 + 14, name, 11.5, TEXT2 if name != "12-lac" else TEXT, mono=True, anchor="lm",
               maxw=tw - 4)
    y += tw * 9 / 16 + 36
    c.hline(dx, y, dw)
    y += 16
    c.text(dx, y + 10, "Your verdict", 13, TEXT, "SemiBold", anchor="lm")
    x = dx + 110
    for t, col in (("Keep", SUCCESS), ("Rework", WAITING), ("Reject", DANGER)):
        w = c.width(t, 13, "Medium") + 36
        c.box(x, y - 4, w, 30, tint(col, .16), 8, outline=tint(col, .5))
        c.text(x + w / 2, y + 11, t, 13, TEXT, "Medium", anchor="mm")
        x += w + 8
    c.box(x + 8, y - 4, dx + dw - x - 8, 30, white(.05), 8)
    c.text(x + 20, y + 11, "A note for Main, in your words", 12.5, TEXT3, anchor="lm")
    # dock: how Main got there, from the files of the zone (17 December)
    d0 = 720
    dock_tabs(c, d0, [("Trail", 12), ("Walks", 5), ("Log", None)], "Trail", x0=lx + lw)
    activity_rows(c, d0 + 46, x0=lx + lw, rows=[
        ("11:51", "ok", "Board before and after: six dark stations", "avant-apres-salles-sombres.jpg", False),
        ("11:51", "ok", "Stations and views captured again, pass 2", "planche-stations-passe2.jpg", False),
        ("11:46", "step", "Frame cadence measured, pass 2", "cadence-passe2.json", False),
        ("11:44", "step", "Barrier and sound checks", "barriere · ecoute", False),
        ("11:26", "run", "Five walks filmed", "film-carrefour-corniche …", False),
        ("10:28", "ok", "Stations, views and a zoom on the lanterns", "planche-stations.jpg", False),
        ("10:10", "step", "Holes check, final pass", "trous-final", False),
        ("08:49", "step", "Holes check, first pass", "trous-v1", False),
    ])
    # right panel: what the deliverable holds
    x0, pw = right_panel(c)
    y = TB + 14
    c.text(x0, y + 10, "In this deliverable", 13, TEXT, "SemiBold", anchor="lm")
    y += 34
    rows = [("Scene", "res://ateliers/dedale/g-creux-des-verriers/Visiter.tscn"),
            ("Captures", "6 stations, before and after"),
            ("Walks", "5 films, from film-carrefour-corniche to film-corniche-halte"),
            ("Board", "avant-apres-salles-sombres.jpg")]
    for label, val in rows:
        c.text(x0, y + 10, label, 12, TEXT3, "Medium", anchor="lm")
        y = c.para(x0, y + 22, pw, val, 12, TEXT, "Regular") + 8
    y += 4
    c.hline(x0, y, pw)
    y += 14
    c.text(x0, y + 10, "Checks run by Main", 13, TEXT, "SemiBold", anchor="lm")
    y += 32
    for label, ok in (("Walked before and after", True), ("Captured at every station", True),
                      ("Reception checklist", None)):
        if ok:
            c.check(x0 + 2, y + 10)
        else:
            c.ring(x0 + 7, y + 10, 5, WAITING, 1.4)
        c.text(x0 + 22, y + 10, label, 12.5, TEXT if ok else TEXT2, anchor="lm")
        if ok is None:
            c.text(x0 + pw, y + 10, "not linked yet", 11.5, TEXT3, anchor="rm")
        y += 26
    y += 10
    c.hline(x0, y, pw)
    y += 14
    c.text(x0, y + 10, "Earlier deliverables of this place", 13, TEXT, "SemiBold", anchor="lm")
    y += 30
    c.text(x0, y + 10, "None in Levelsmith yet", 12, TEXT3, anchor="lm")
    return c


RAISED_CARD = (27, 27, 30)

VIEWS = {
    "home": view_home,
    "deliverables": view_deliverables,  # format proposed; images, scenes and stations are real
    "board": view_board,
    "changes": view_changes,
    "map": view_map,
    "live": view_live,
    "style": view_style,
    "cost": view_cost,
    "agent": view_agent,  # SCENARIO: c12 and run 14 have not happened
    "review": view_review,
}

PUBLISHED = GAME / "design" / "levelsmith-editeur"  # the images of the owner's review document in Hideout

if __name__ == "__main__":
    publish = "--publish" in sys.argv
    names = [a for a in sys.argv[1:] if not a.startswith("--")] or list(VIEWS)
    for n in names:
        c = VIEWS[n]()
        c.save(OUT / f"{n}.png")
        print("wrote", OUT / f"{n}.png")
        if publish:
            PUBLISHED.mkdir(parents=True, exist_ok=True)
            c.save(PUBLISHED / f"{n}.png")
            print("published", PUBLISHED / f"{n}.png")
