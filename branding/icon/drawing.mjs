// The hand-drawn language of Calque's icon, after the Drawn expression of Kevin's icon collection (Hideout's icon):
// each shape is a wobbly fill set a little off its outline, and the outline is drawn in separate strokes that overshoot
// the corners. Everything is deterministic: a seed gives the same hand every time.

const n = v => Number(v.toFixed(2));

export function rng(seed) {
  let s = seed >>> 0;
  return () => { s = (Math.imul(1664525, s) + 1013904223) >>> 0; return s / 4294967296; };
}

// Points along a rounded rectangle centred on (cx, cy), turned by rot degrees, clockwise from the top-left corner's end.
function roundedRect(cx, cy, w, h, r, rot, per = 10) {
  const pts = [];
  const hw = w / 2, hh = h / 2;
  const corners = [[hw - r, -hh + r, -90], [hw - r, hh - r, 0], [-hw + r, hh - r, 90], [-hw + r, -hh + r, 180]];
  for (let c = 0; c < 4; c++) {
    const [x, y, a0] = corners[c];
    for (let i = 0; i <= per; i++) {
      const a = (a0 + 90 * i / per) * Math.PI / 180;
      pts.push({ x: x + r * Math.cos(a), y: y + r * Math.sin(a), corner: c, side: false });
    }
    // straight side to the next corner
    const [nx, ny, na] = corners[(c + 1) % 4];
    const ea = (a0 + 90) * Math.PI / 180, sa = na * Math.PI / 180;
    const ex = x + r * Math.cos(ea), ey = y + r * Math.sin(ea), sx = nx + r * Math.cos(sa), sy = ny + r * Math.sin(sa);
    for (let i = 1; i < per; i++) pts.push({ x: ex + (sx - ex) * i / per, y: ey + (sy - ey) * i / per, corner: c, side: true });
  }
  const t = rot * Math.PI / 180, cs = Math.cos(t), sn = Math.sin(t);
  return pts.map(p => ({ ...p, x: cx + p.x * cs - p.y * sn, y: cy + p.x * sn + p.y * cs }));
}

// Low-frequency wobble: each point pushed along the normal by a smooth periodic noise.
function wobble(pts, amp, random, closed = true) {
  const k = [1, 2, 3].map(f => ({ f, ph: random() * Math.PI * 2, a: amp / f }));
  const N = pts.length;
  return pts.map((p, i) => {
    const prev = pts[(i - 1 + N) % N], next = pts[(i + 1) % N];
    let tx = next.x - prev.x, ty = next.y - prev.y; const l = Math.hypot(tx, ty) || 1; tx /= l; ty /= l;
    const u = i / N * Math.PI * 2;
    const d = k.reduce((s, q) => s + q.a * Math.sin(q.f * u * 2 + q.ph), 0) + (random() - 0.5) * amp * 0.35;
    return { ...p, x: p.x + ty * d, y: p.y - tx * d };
  });
}

// Catmull-Rom through points as cubic Béziers.
function spline(pts, closed) {
  const N = pts.length, P = i => closed ? pts[(i + N) % N] : pts[Math.max(0, Math.min(N - 1, i))];
  let d = `M${n(pts[0].x)} ${n(pts[0].y)}`;
  const last = closed ? N : N - 1;
  for (let i = 0; i < last; i++) {
    const p0 = P(i - 1), p1 = P(i), p2 = P(i + 1), p3 = P(i + 2);
    const c1 = { x: p1.x + (p2.x - p0.x) / 6, y: p1.y + (p2.y - p0.y) / 6 };
    const c2 = { x: p2.x - (p3.x - p1.x) / 6, y: p2.y - (p3.y - p1.y) / 6 };
    d += ` C${n(c1.x)} ${n(c1.y)} ${n(c2.x)} ${n(c2.y)} ${n(p2.x)} ${n(p2.y)}`;
  }
  return closed ? d + 'Z' : d;
}

// A sheet: its wobbly fill, offset, and its outline drawn in separate strokes: four sides that overshoot the corners
// like a quick ruled sketch, and four corner arcs set down a little apart.
export function sheet({ cx, cy, w, h, r = 6, rot = 0, fill, line, opacity = 1, width = 1.1, seed = 1, offset = [-1.4, -1.1], fillAmp = 1.1, lineAmp = 0.25, over = [0.6, 2.2], slip = 0.7, bow = 0.5 }) {
  const random = rng(seed);
  const base = roundedRect(cx, cy, w, h, r, rot, 8);
  const f = wobble(base.map(p => ({ ...p, x: p.x + offset[0], y: p.y + offset[1] })), fillAmp, random);
  let out = `<path d="${spline(f, true)}" fill="${fill}"${opacity < 1 ? ` fill-opacity="${opacity}"` : ''}/>`;
  if (!line) return out;
  const t = rot * Math.PI / 180, cs = Math.cos(t), sn = Math.sin(t);
  const at = (x, y) => ({ x: cx + x * cs - y * sn, y: cy + x * sn + y * cs });
  const hw = w / 2, hh = h / 2;
  const sides = [[[-hw + r, -hh], [hw - r, -hh]], [[hw, -hh + r], [hw, hh - r]], [[hw - r, hh], [-hw + r, hh]], [[-hw, hh - r], [-hw, -hh + r]]];
  let d = '';
  for (const [[ax, ay], [bx, by]] of sides) {
    const len = Math.hypot(bx - ax, by - ay), ux = (bx - ax) / len, uy = (by - ay) / len;
    const e0 = over[0] + random() * (over[1] - over[0]), e1 = over[0] + random() * (over[1] - over[0]);
    const sx = (random() - .5) * slip, sy = (random() - .5) * slip, b = (random() - .5) * 2 * bow;
    const pts = [0, .5, 1].map(k => {
      const along = -e0 + k * (len + e0 + e1);
      const bulge = k === .5 ? b : (random() - .5) * lineAmp;
      return at(ax + ux * along - uy * bulge + sx, ay + uy * along + ux * bulge + sy);
    });
    d += ' ' + spline(pts, false);
  }
  const corners = [[hw - r, -hh + r, -90], [hw - r, hh - r, 0], [-hw + r, hh - r, 90], [-hw + r, -hh + r, 180]];
  for (const [x, y, a0] of corners) {
    const sx = (random() - .5) * slip * 1.6, sy = (random() - .5) * slip * 1.6;
    const pts = [0.08, 0.5, 0.92].map(k => { const a = (a0 + 90 * k) * Math.PI / 180; return at(x + r * Math.cos(a) + sx, y + r * Math.sin(a) + sy); });
    d += ' ' + spline(pts, false);
  }
  out += `<path d="${d.trim()}" fill="none" stroke="${line}" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round"/>`;
  return out;
}

// A free hand line through points.
export function line(points, { stroke, width = 1.1, seed = 3, amp = 0.3 } = {}) {
  const random = rng(seed);
  return `<path d="${spline(points.map(([x, y]) => ({ x: x + (random() - .5) * amp, y: y + (random() - .5) * amp })), false)}" fill="none" stroke="${stroke}" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round"/>`;
}

// The whole icon: a rounded tile (transparent corners) carrying the drawing, on a 100-unit grid rendered at 1024 px.
export function icon({ title, desc, note, tile, body }) {
  return `<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 100 100">\n<!-- ${note} -->\n<title>${title}</title><desc>${desc}</desc>\n` +
    `<rect x="5" y="5" width="90" height="90" rx="20" fill="${tile}"/>\n${body}\n</svg>\n`;
}

