// Generates the Umber UI mockup as a FigCraft script.
// Usage: node generate-ui.js > ui-script.json
//        figcraft-cli run ui-script.json --out Umber-UI.figcraft
//
// FigCraft gives new layers sequential ids starting at 2 in a fresh document,
// and every step here creates exactly one layer, so ids are predicted locally.

const T = {
  bg0: '#121316', // window / viewport surround
  bg1: '#1A1C20', // panels
  bg2: '#22252A', // inputs, headers
  bg3: '#2C3036', // hover, tracks
  bg4: '#363B43', // selected row
  border: '#2F333A',
  text: '#E6E8EB',
  dim: '#A0A6AE',
  muted: '#6C727B',
  accent: '#3B82F6', // brand blue (logo left face)
  accentDim: '#1D4ED8',
  sky: '#38BDF8', // accent / top texel
  cyan: '#06B6D4',
  indigo: '#818CF8',
  pink: '#F472B6', // highlighted texel
  warn: '#E8A33D',
  red: '#E5534B',
  green: '#4CC38A',
  blue: '#3B82F6',
};

// Logo cube faces (from brand/umber-logo.svg, cube-local coordinates).
const CUBE = [
  [[[44, 44], [44, 88], [6, 66], [6, 22]], { type: 'linearGradient', stops: ['#3B82F6', '#1D4ED8'] }],
  [[[44, 44], [82, 22], [82, 66], [44, 88]], { type: 'linearGradient', stops: ['#06B6D4', '#0E7490'] }],
  [[[44, 0], [63, 11], [44, 22], [25, 11]], '#38BDF8'],
  [[[25, 11], [44, 22], [25, 33], [6, 22]], '#818CF8'],
  [[[63, 11], [82, 22], [63, 33], [44, 22]], '#22D3EE'],
  [[[44, 22], [63, 33], [44, 44], [25, 33]], '#F472B6'],
];

let nextId = 2;
const steps = [];
function add(command, params) {
  // Gradients must be passed as `fills`; plain colours work with `fill`.
  const p = params.props;
  if (p && p.fill && typeof p.fill === 'object') { p.fills = [p.fill]; delete p.fill; }
  steps.push({ command, params: { ...params, select: false } });
  return nextId++;
}

const frame = (parent, x, y, w, h, name, props = {}) =>
  add('frame.create', { x, y, width: w, height: h, name, parent, props });
const rect = (parent, x, y, w, h, fill, extra = {}, name) =>
  add('node.create', { type: 'rectangle', x, y, width: w, height: h, parent, name, props: { fill, ...extra } });
const ellipse = (parent, x, y, w, h, fill, extra = {}, name) =>
  add('node.create', { type: 'ellipse', x, y, width: w, height: h, parent, name, props: { fill, ...extra } });
const line = (parent, x, y, w, color, rotation = 0, weight = 1) =>
  add('node.create', { type: 'line', x, y, width: w, parent, props: { stroke: color, strokeWeight: weight, rotation } });
function txt(parent, x, y, s, o = {}) {
  const props = {
    fontFamily: 'Inter',
    fontSize: o.size || 12,
    fill: o.color || T.text,
  };
  if (o.style) props.fontStyle = o.style;
  if (o.align) props.textAlign = o.align;
  if (o.spacing) props.letterSpacing = o.spacing;
  const p = { text: s, x, y, parent, props };
  if (o.width) { p.width = o.width; props.textAutoResize = 'height'; }
  return add('text.create', p);
}

// --- small widgets ---------------------------------------------------------
function button(parent, x, y, w, h, label, o = {}) {
  const id = frame(parent, x, y, w, h, o.name || `Button / ${label}`, {
    fill: o.fill || T.bg2,
    cornerRadius: o.radius ?? 4,
    ...(o.stroke ? { stroke: o.stroke, strokeWeight: 1, strokeAlign: 'inside' } : {}),
  });
  const size = o.size || 12;
  txt(id, 0, Math.round((h - size * 1.25) / 2), label, {
    width: w, align: 'center', size, color: o.color || T.text, style: o.style,
  });
  return id;
}

function slider(parent, x, y, w, value, name = 'Slider') {
  const id = frame(parent, x, y, w, 12, name, { fill: 'none' });
  rect(id, 0, 4, w, 4, T.bg3, { cornerRadius: 2 });
  rect(id, 0, 4, Math.max(2, Math.round(w * value)), 4, T.accent, { cornerRadius: 2 });
  ellipse(id, Math.round(w * value) - 6, 0, 12, 12, '#F2F4F7');
  return id;
}

function sectionHeader(parent, x, y, w, label) {
  txt(parent, x, y, label, { size: 11, color: T.dim, style: 'Bold', spacing: '6%' });
  rect(parent, x, y + 22, w, 1, T.border);
}

function eye(parent, x, y, on = true) {
  ellipse(parent, x, y + 2, 14, 9, 'none', { stroke: on ? T.dim : T.muted, strokeWeight: 1.25 });
  if (on) ellipse(parent, x + 4.5, y + 4, 5, 5, T.dim);
}

// --- main window ------------------------------------------------------------
const W = 1920, H = 1080;
const MENU_H = 32, TOOL_H = 44, STATUS_H = 26;
const LEFT_W = 300, RIGHT_W = 340;
const BODY_Y = MENU_H + TOOL_H;
const BODY_H = H - BODY_Y - STATUS_H;

const win = frame(undefined, 0, 0, W, H, 'Umber / Main Window', { fill: T.bg0 });

// Menu bar
const menu = frame(win, 0, 0, W, MENU_H, 'Menu Bar', { fill: T.bg1 });
rect(menu, 0, MENU_H - 1, W, 1, T.border);
const logo = frame(menu, 12, 6, 20, 20, 'Logo', { fill: 'none' });
const s = 20 / 88;
for (const [pts, fill] of CUBE) {
  add('node.create', {
    type: 'vector', closed: true, x: 0, y: 0, parent: logo,
    points: pts.map(([x, y]) => [+(x * s).toFixed(2), +(y * s).toFixed(2)]),
    props: { fill },
  });
}
txt(menu, 38, 8, 'Umber', { size: 13, style: 'Bold' });
let mx = 140;
for (const m of ['File', 'Edit', 'View', 'Layer', 'Material', 'Bake', 'Export', 'Help']) {
  txt(menu, mx, 9, m, { size: 12, color: T.dim });
  mx += m.length * 7 + 22;
}
txt(menu, 0, 9, 'robot_arm.umber  •  Texture Set: Body (2048²)', { width: W, align: 'center', size: 12, color: T.muted });
txt(menu, W - 120, 7, '—      ☐      ✕', { size: 13, color: T.dim });

// Toolbar
const tb = frame(win, 0, MENU_H, W, TOOL_H, 'Toolbar', { fill: T.bg1 });
rect(tb, 0, TOOL_H - 1, W, 1, T.border);
let tx = 12;
const tools = [['Select', 'V'], ['Paint', 'B'], ['Erase', 'E'], ['Fill', 'G'], ['Mask', 'M'], ['Clone', 'S'], ['Picker', 'I']];
for (const [name, key] of tools) {
  const active = name === 'Paint';
  button(tb, tx, 6, 32, 32, key, {
    name: `Tool / ${name}`, fill: active ? T.accentDim : T.bg2, color: active ? '#FFFFFF' : T.dim, style: 'Bold', size: 13,
  });
  tx += 36;
}
rect(tb, tx + 6, 10, 1, 24, T.border);
tx += 20;
const brushCtl = [['Size', 0.35, '48 px'], ['Strength', 0.8, '80%'], ['Hardness', 0.6, '60%'], ['Spacing', 0.15, '15%']];
for (const [label, v, val] of brushCtl) {
  txt(tb, tx, 15, label, { size: 12, color: T.dim });
  const lw = label.length * 7 + 10;
  slider(tb, tx + lw, 16, 110, v, `Brush ${label}`);
  txt(tb, tx + lw + 118, 15, val, { size: 12 });
  tx += lw + 118 + 54;
}
rect(tb, tx, 10, 1, 24, T.border);
button(tb, tx + 14, 8, 92, 28, 'Symmetry: X', { name: 'Toggle / Symmetry', size: 12, color: T.dim });
button(tb, tx + 114, 8, 96, 28, 'Brush: Round', { name: 'Dropdown / Brush', size: 12, color: T.dim });
// right side
button(tb, W - 332, 8, 30, 28, '↶', { name: 'Undo', color: T.dim, size: 14 });
button(tb, W - 298, 8, 30, 28, '↷', { name: 'Redo', color: T.dim, size: 14 });
button(tb, W - 256, 8, 110, 28, 'Bake Mesh Maps', { name: 'Button / Bake', size: 12 });
button(tb, W - 138, 8, 126, 28, 'Export Textures', { name: 'Button / Export', fill: T.accent, color: '#FFFFFF', style: 'Bold', size: 12 });

// Left panel: library
const lp = frame(win, 0, BODY_Y, LEFT_W, BODY_H, 'Panel / Library', { fill: T.bg1 });
rect(lp, LEFT_W - 1, 0, 1, BODY_H, T.border);
sectionHeader(lp, 12, 12, LEFT_W - 24, 'LIBRARY');
const tabs = ['Local', 'Poly Haven', 'ambientCG', 'Imported'];
const tabW = (LEFT_W - 24) / 4;
const tabBar = frame(lp, 12, 44, LEFT_W - 24, 28, 'Library Tabs', { fill: T.bg2, cornerRadius: 4 });
tabs.forEach((t, i) => {
  if (i === 1) rect(tabBar, i * tabW + 2, 2, tabW - 4, 24, T.bg4, { cornerRadius: 3 });
  txt(tabBar, i * tabW, 7, t, { width: tabW, align: 'center', size: 11, color: i === 1 ? T.text : T.dim, style: i === 1 ? 'Medium' : undefined });
});
const search = frame(lp, 12, 82, LEFT_W - 24, 30, 'Search', { fill: T.bg0, cornerRadius: 4, stroke: T.border, strokeWeight: 1, strokeAlign: 'inside' });
ellipse(search, 10, 9, 10, 10, 'none', { stroke: T.muted, strokeWeight: 1.5 });
txt(search, 28, 8, 'Search Poly Haven materials…', { size: 12, color: T.muted });
let cx = 12;
for (const [c, on] of [['All', true], ['Metal'], ['Wood'], ['Stone'], ['Fabric'], ['More ▾']]) {
  const w = c.length * 6 + 14;
  button(lp, cx, 122, w, 22, c, { name: `Chip / ${c}`, radius: 11, size: 11, fill: on ? T.accentDim : T.bg2, color: on ? '#FFFFFF' : T.dim });
  cx += w + 6;
}

const mats = [
  ['Brushed Steel', '#C9CDD2', '#5B6068'], ['Rusty Iron', '#B4643A', '#3B2015'], ['Oak Planks', '#B5834F', '#4A2E16'],
  ['Concrete', '#A9A7A2', '#55534F'], ['Red Brick', '#B45A44', '#4A1F17'], ['Leather', '#8A5A3C', '#2E1A10'],
  ['Denim', '#5679A8', '#1E2B44'], ['Gold', '#F5D27A', '#8A6418'], ['Moss', '#7FA34A', '#2A3A14'],
  ['Marble', '#F0EEEA', '#9C9A96'], ['Copper Patina', '#5FB3A0', '#7A4A2A'], ['Asphalt', '#55575B', '#1C1D1F'],
  ['Painted Metal', '#3F6FB5', '#18284A'], ['Tree Bark', '#7A5E45', '#2A1E14'], ['Carbon Fiber', '#4A4D52', '#111214'],
];
const cell = 84, gap = 10, gx = 12, gy = 156;
mats.forEach(([name, a, b], i) => {
  const col = i % 3, row = Math.floor(i / 3);
  const x = gx + col * (cell + gap), y = gy + row * (cell + 24);
  const card = frame(lp, x, y, cell, cell + 18, `Material / ${name}`, { fill: 'none' });
  rect(card, 0, 0, cell, cell, T.bg0, { cornerRadius: 6, ...(i === 1 ? { stroke: T.accent, strokeWeight: 2, strokeAlign: 'inside' } : {}) });
  ellipse(card, 10, 10, cell - 20, cell - 20, { type: 'radialGradient', stops: [a, b] });
  txt(card, 0, cell + 3, name, { width: cell, align: 'center', size: 10, color: i === 1 ? T.text : T.dim });
});

const smY = gy + 5 * (cell + 24) + 6;
sectionHeader(lp, 12, smY, LEFT_W - 24, 'SMART MASKS');
let sx = 12, sy = smY + 32;
for (const m of ['Edge Wear', 'Cavity Dirt', 'Dust', 'Rust Streaks', 'Ambient Occlusion', 'Scratches']) {
  const w = m.length * 6.5 + 18;
  if (sx + w > LEFT_W - 12) { sx = 12; sy += 28; }
  button(lp, sx, sy, w, 22, m, { name: `Smart Mask / ${m}`, radius: 4, size: 11, color: T.dim, stroke: T.border, fill: T.bg1 });
  sx += w + 6;
}
button(lp, 12, BODY_H - 44, LEFT_W - 24, 32, '+  Import Folder…', { name: 'Button / Import Folder', size: 12, color: T.dim, stroke: T.border });

// Viewport
const vpW = W - LEFT_W - RIGHT_W;
const vp = frame(win, LEFT_W, BODY_Y, vpW, BODY_H, 'Viewport', {
  fill: { type: 'radialGradient', stops: ['#2A2E35', '#101114'] },
});
ellipse(vp, vpW / 2 - 230, 760, 460, 70, '#00000066', {}, 'Contact Shadow');
// shader ball
const ballD = 480;
ellipse(vp, vpW / 2 - ballD / 2, BODY_H / 2 - ballD / 2 - 40, ballD, ballD,
  { type: 'radialGradient', stops: ['#E39A6A', '#9C5531', '#4A2414', '#1C0E08'] }, {}, 'Mesh Preview');
ellipse(vp, vpW / 2 - 140, BODY_H / 2 - 230, 120, 70, '#FFFFFF12', {}, 'Specular');
// brush cursor
ellipse(vp, vpW / 2 + 40, BODY_H / 2 - 20, 70, 70, 'none', { stroke: '#FFFFFFCC', strokeWeight: 1.5 }, 'Brush Cursor');
ellipse(vp, vpW / 2 + 73, BODY_H / 2 + 13, 4, 4, '#FFFFFF');

// viewport overlays
const chans = ['Lit', 'Albedo', 'Normal', 'Roughness', 'Metallic', 'Height', 'AO', 'Mask'];
const chBar = frame(vp, 12, 12, chans.length * 74 + 4, 28, 'Channel Switcher', { fill: '#1A1C20E6', cornerRadius: 5 });
chans.forEach((c, i) => {
  if (i === 0) rect(chBar, 2 + i * 74, 2, 72, 24, T.bg4, { cornerRadius: 4 });
  txt(chBar, 2 + i * 74, 7, c, { width: 72, align: 'center', size: 11, color: i === 0 ? T.text : T.dim });
});
button(vp, vpW - 212, 12, 160, 28, 'HDRI: Studio Soft  ▾', { name: 'Dropdown / Environment', fill: '#1A1C20E6', size: 11, color: T.dim });
button(vp, vpW - 44, 12, 32, 28, '⚙', { name: 'Viewport Settings', fill: '#1A1C20E6', size: 13, color: T.dim });
const camBar = frame(vp, vpW - 44, 48, 32, 96, 'Camera Tools', { fill: '#1A1C20E6', cornerRadius: 5 });
['⟲', '✥', '⌕'].forEach((g, i) => txt(camBar, 0, 7 + i * 30, g, { width: 32, align: 'center', size: 14, color: T.dim }));
// gizmo
const gz = frame(vp, 18, BODY_H - 100, 80, 80, 'Axis Gizmo', { fill: 'none' });
line(gz, 30, 50, 34, T.red, 20, 2); txt(gz, 64, 30, 'X', { size: 10, color: T.red, style: 'Bold' });
line(gz, 30, 50, 34, T.green, 90, 2); txt(gz, 26, 4, 'Y', { size: 10, color: T.green, style: 'Bold' });
line(gz, 30, 50, 26, T.blue, -150, 2); txt(gz, 2, 56, 'Z', { size: 10, color: T.blue, style: 'Bold' });
txt(vp, 0, BODY_H - 30, 'shader_ball.glb   •   24.6k tris   •   UV0   •   1 texture set', { width: vpW - 16, align: 'right', size: 11, color: T.muted });

// Right panel: layers + properties
const rp = frame(win, W - RIGHT_W, BODY_Y, RIGHT_W, BODY_H, 'Panel / Layers & Properties', { fill: T.bg1 });
rect(rp, 0, 0, 1, BODY_H, T.border);
sectionHeader(rp, 12, 12, RIGHT_W - 24, 'LAYERS');
let bx = RIGHT_W - 12;
for (const g of ['🗑', '▣', '◐', '+ Paint', '+ Fill'].map(String)) {
  const w = g.length > 2 ? 54 : 24;
  bx -= w;
  button(rp, bx, 8, w, 22, g, { name: `Layer Action / ${g}`, size: 11, color: T.dim });
  bx -= 4;
}
const layers = [
  { name: 'Edge Wear', kind: 'Paint', blend: 'Normal', op: '100%', thumb: '#D7DADF', mask: true },
  { name: 'Grime', kind: 'Fill', blend: 'Multiply', op: '65%', thumb: '#4A3A2A', mask: true },
  { name: 'Rust', kind: 'Fill', blend: 'Normal', op: '100%', thumb: '#A4562F', mask: true, selected: true },
  { name: 'Painted Metal', kind: 'Fill', blend: 'Normal', op: '100%', thumb: '#3F6FB5', mask: false, hidden: true },
  { name: 'Base · Brushed Steel', kind: 'Fill', blend: 'Normal', op: '100%', thumb: '#9AA0A8', mask: false },
];
const rowH = 50;
layers.forEach((l, i) => {
  const row = frame(rp, 8, 42 + i * (rowH + 2), RIGHT_W - 16, rowH, `Layer / ${l.name}`, {
    fill: l.selected ? T.bg4 : T.bg2, cornerRadius: 5,
    ...(l.selected ? { stroke: T.accent, strokeWeight: 1, strokeAlign: 'inside' } : {}),
  });
  eye(row, 10, 18, !l.hidden);
  rect(row, 34, 9, 32, 32, l.thumb, { cornerRadius: 3 });
  if (l.mask) rect(row, 70, 9, 32, 32, { type: 'linearGradient', stops: ['#FFFFFF', '#000000'] }, { cornerRadius: 3 });
  const nx = l.mask ? 112 : 76;
  txt(row, nx, 9, l.name, { size: 12, color: l.hidden ? T.muted : T.text, style: l.selected ? 'Medium' : undefined });
  txt(row, nx, 27, `${l.kind}  ·  ${l.blend}`, { size: 10, color: T.muted });
  txt(row, RIGHT_W - 16 - 52, 17, l.op, { width: 40, align: 'right', size: 11, color: T.dim });
});

const pY = 42 + layers.length * (rowH + 2) + 16;
rect(rp, 0, pY - 8, RIGHT_W, 1, T.border);
sectionHeader(rp, 12, pY + 4, RIGHT_W - 24, 'PROPERTIES  —  RUST');
const pTabs = frame(rp, 12, pY + 36, RIGHT_W - 24, 28, 'Property Tabs', { fill: T.bg2, cornerRadius: 4 });
const ptW = (RIGHT_W - 24) / 3;
['Material', 'Mask', 'Adjust'].forEach((t, i) => {
  if (i === 0) rect(pTabs, 2, 2, ptW - 4, 24, T.bg4, { cornerRadius: 3 });
  txt(pTabs, i * ptW, 7, t, { width: ptW, align: 'center', size: 11, color: i === 0 ? T.text : T.dim });
});

function checkbox(parent, x, y, on) {
  const c = frame(parent, x, y, 14, 14, 'Checkbox', { fill: on ? T.accent : T.bg0, cornerRadius: 3, ...(on ? {} : { stroke: T.border, strokeWeight: 1, strokeAlign: 'inside' }) });
  if (on) txt(c, 0, 0, '✓', { width: 14, align: 'center', size: 10, color: '#FFFFFF', style: 'Bold' });
}

let py = pY + 78;
const labelX = 34, ctlX = 120, ctlW = RIGHT_W - ctlX - 64;
function propRow(label, on, build) {
  checkbox(rp, 12, py + 1, on);
  txt(rp, labelX, py, label, { size: 12, color: on ? T.text : T.muted });
  build(py);
  py += 34;
}
propRow('Base Color', true, (y) => {
  rect(rp, ctlX, y - 3, 22, 22, '#8A4B2A', { cornerRadius: 3 });
  const f = frame(rp, ctlX + 28, y - 3, ctlW - 28, 22, 'Hex Field', { fill: T.bg0, cornerRadius: 3 });
  txt(f, 8, 4, '#8A4B2A', { size: 11, color: T.dim });
  button(rp, RIGHT_W - 54, y - 3, 42, 22, 'Map', { size: 10, color: T.dim });
});
for (const [label, v, on] of [['Roughness', 0.72, true], ['Metallic', 0.35, true], ['Height', 0.2, true], ['AO', 1.0, false]]) {
  propRow(label, on, (y) => {
    slider(rp, ctlX, y + 1, ctlW, v, `Slider / ${label}`);
    txt(rp, RIGHT_W - 54, y, v.toFixed(2), { width: 42, align: 'right', size: 11, color: T.dim });
  });
}
propRow('Normal', true, (y) => {
  const f = frame(rp, ctlX, y - 3, ctlW, 22, 'Texture Slot', { fill: T.bg0, cornerRadius: 3 });
  rect(f, 3, 3, 16, 16, '#8080FF', { cornerRadius: 2 });
  txt(f, 26, 4, 'rust_normal_2k.png', { size: 11, color: T.dim });
  txt(rp, RIGHT_W - 54, y, '1.00', { width: 42, align: 'right', size: 11, color: T.dim });
});

py += 10;
sectionHeader(rp, 12, py, RIGHT_W - 24, 'PROJECTION');
py += 34;
function plainRow(label, build) { txt(rp, 12, py, label, { size: 12, color: T.dim }); build(py); py += 34; }
plainRow('Mode', (y) => button(rp, ctlX, y - 4, ctlW + 42, 24, 'Triplanar                                   ▾', { size: 11, color: T.text, name: 'Dropdown / Projection' }));
for (const [label, v, val] of [['Scale', 0.4, '2.00'], ['Rotation', 0.0, '0°'], ['Blend', 0.5, '0.50']]) {
  plainRow(label, (y) => {
    slider(rp, ctlX, y + 1, ctlW, v, `Slider / ${label}`);
    txt(rp, RIGHT_W - 54, y, val, { width: 42, align: 'right', size: 11, color: T.dim });
  });
}
button(rp, 12, BODY_H - 44, RIGHT_W - 24, 32, 'Texture Set Settings…', { name: 'Button / Texture Set', size: 12, color: T.dim, stroke: T.border });

// Status bar
const sb = frame(win, 0, H - STATUS_H, W, STATUS_H, 'Status Bar', { fill: T.bg1 });
rect(sb, 0, 0, W, 1, T.border);
ellipse(sb, 12, 10, 7, 7, T.green);
txt(sb, 26, 6, 'wgpu · Vulkan     |     Texture Set 2048 × 2048 · 16-bit     |     VRAM 1.4 / 8.0 GB     |     Autosaved 2 min ago', { size: 11, color: T.muted });
txt(sb, 0, 6, 'Umber 0.1.0-dev', { width: W - 12, align: 'right', size: 11, color: T.muted });

// --- design tokens sheet ----------------------------------------------------
const tokRows = Math.ceil(Object.keys(T).length / 5);
const tok = frame(undefined, W + 200, 0, 900, 116 + tokRows * 104 + 150, 'Umber / Design Tokens', { fill: T.bg1, cornerRadius: 8 });
txt(tok, 40, 36, 'Design Tokens', { size: 24, style: 'Bold' });
txt(tok, 40, 72, 'Colours and type used in the mockup. Map these 1:1 to the egui theme (Visuals) in code.', { size: 13, color: T.dim });
const swatches = Object.entries(T);
swatches.forEach(([k, v], i) => {
  const col = i % 5, row = Math.floor(i / 5);
  const x = 40 + col * 166, y = 116 + row * 104;
  rect(tok, x, y, 150, 56, v, { cornerRadius: 6, stroke: T.border, strokeWeight: 1, strokeAlign: 'inside' });
  txt(tok, x, y + 62, k, { size: 12, style: 'Medium' });
  txt(tok, x, y + 78, v, { size: 11, color: T.muted });
});
const ty = 116 + tokRows * 104 + 10;
txt(tok, 40, ty, 'Type — Inter', { size: 11, color: T.dim, style: 'Bold', spacing: '6%' });
txt(tok, 40, ty + 26, 'Section header  11 / Bold / +6%', { size: 11, style: 'Bold', color: T.dim, spacing: '6%' });
txt(tok, 40, ty + 50, 'Body / controls  12 / Regular', { size: 12 });
txt(tok, 40, ty + 74, 'Secondary / captions  10–11 / Regular', { size: 11, color: T.muted });
txt(tok, 40, ty + 98, 'App title  13 / Bold', { size: 13, style: 'Bold' });

process.stdout.write(JSON.stringify(steps, null, 1));
