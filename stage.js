// The dish in 3D. One stage stays put while the words scroll past, and each block of words has a pose.
import * as T from 'three';
import { ROOMS, HOLD } from './data.js';
const $ = s => document.querySelector(s), { PI, min, max, sin, cos, exp, abs, hypot } = Math;
const clamp = (x, a = 0, b = 1) => min(b, max(a, x)), mix = (a, b, t) => a + (b - a) * t;
const ease = (a, b, x) => { x = clamp((x - a) / (b - a)); return x * x * (3 - 2 * x); };
const calm = matchMedia('(prefers-reduced-motion:reduce)'), dark = matchMedia('(prefers-color-scheme:dark)');
const stage = $('#stage'), canvas = $('#view'), steps = [...document.querySelectorAll('.step')];

/* ---------- the kitchen: sliders and what the simulator says ---------- */
const kitchen = { room: 32, set: 18, lid: 0, lidTo: 0, watts: 1.9, fan: 55, changed: -99, from: 18 };
const say = () => {
  const { room, set } = kitchen, i = clamp(ROOMS.findIndex(r => r >= room), 1, ROOMS.length - 1), f = (room - ROOMS[i - 1]) / (ROOMS[i] - ROOMS[i - 1]);
  const s0 = Math.floor(set), at = s => HOLD[s][i - 1].map((a, k) => mix(a, HOLD[s][i][k], f)), a = at(s0), b = at(min(21, s0 + 1));
  const [lo, hi, fan, w] = a.map((x, k) => mix(x, b[k], set - s0)); Object.assign(kitchen, { lo, hi, fan, watts: w });
  $('#roomOut').textContent = `${room} °C`; $('#dialOut').textContent = `${set} °C`;
  const feel = [[9, 'Rock hard'], [15, 'Hard'], [17, 'Firm'], [21, 'Spreadable'], [25, 'Soft'], [28, 'Greasy'], [31, 'Slumping'], [35, 'Melting'], [99, 'A puddle']].find(x => room <= x[0])[1];
  $('#plain').textContent = `${feel}, ${room} °C`; $('#inDish').textContent = `${lo.toFixed(1)} to ${hi.toFixed(1)} °C`; $('#watts').textContent = `${w < 1 ? w.toFixed(2) : w.toFixed(1)} W`;
  const h = 65 / w; $('#hours').textContent = h > 72 ? `About ${Math.round(h / 24)} days, if it stays awake` : `About ${h < 10 ? h.toFixed(1) : Math.round(h)} hours`;
  $('#room').setAttribute('aria-valuetext', `${room} degrees, ${feel}`); $('#dial').setAttribute('aria-valuetext', `${set} degrees`);
  kitchen.feel = feel;
};
$('#room').oninput = e => { kitchen.room = +e.target.value; say(); wake(); };
$('#dial').oninput = e => { if (clock - kitchen.changed > 4) kitchen.from = kitchen.set; kitchen.set = +e.target.value; kitchen.changed = clock; say(); wake(); };
$('#peek').onclick = e => { const on = kitchen.lidTo = 1 - kitchen.lidTo; e.target.setAttribute('aria-pressed', !!on); e.target.textContent = on ? 'Put the lid back' : 'Lift the lid'; wake(); };
let clock = 0, wake = () => {};
say();

/* ---------- poses ---------- */
// where each group goes when the dish is taken apart, in cm: x right, y up, z towards you
const APART = {
  sink: [0, 8.8, 0], fans: [-3.4, 8.8, 0], blades0: [-3.4, 8.8, 0], blades1: [-3.4, 8.8, 0], board: [0, 9.2, -6], peltier: [0, 10.9, 0], block: [0, 12.9, 0], floor: [0, 15.8, 0], foam: [0, 18, 0],
  pan: [0, 21.6, 0], ring: [0, 24.2, 0], tray: [0, 28.6, 0], butter: [0, 32.4, 0], light: [0, 0, 3.6], pot: [0, 0, 4.4], dial: [0, 0, 8.6],
  rim: [0, 36.8, 0], pan2: [0, 39.8, 0], lidfoam: [0, 42.6, 0], slab: [0, 45.2, 0], lid: [0, 49.4, 0], knob: [0, 53.6, 0] };
const LID = ['rim', 'pan2', 'lidfoam', 'slab', 'lid', 'knob'];
const base = { yaw: -.46, pitch: .34, w: 23, h: 20.5, tx: 0, ty: 6.5, tz: 0, lid: 0, tray: 0, apart: 0, cut: 0, flow: 0, kit: 0, brain: 0 };
const POSE = [
  base,
  { ...base, yaw: -.52, pitch: .52, w: 26, h: 29.5, tx: 1.2, ty: 10.6, lid: 1, tray: 1 },
  { ...base, yaw: -.5, pitch: .22, w: 26, h: 35, ty: 52.5, apart: 1 },
  { ...base, yaw: -.62, pitch: .3, w: 29, h: 39, ty: 15.2, apart: 1 },
  { ...base, yaw: -.12, pitch: .13, w: 25.5, h: 20.5, ty: 7.2, cut: 1, flow: 1 },
  { ...base, yaw: -.3, pitch: .4, w: 35, h: 25, tx: -8.4, ty: 5.2, tz: 3.4, kit: 1 },
  { ...base, yaw: -.42, pitch: .92, w: 10.9, h: 8, ty: 4.9, tz: -4.9, brain: 1 }];
// some moves wait for others: [from, to] as a share of the way between two poses
const WHEN = [{}, { lid: [0, .55], tray: [0, .5], apart: [.15, 1] }, {}, { apart: [0, .62], cut: [.64, 1], flow: [.86, 1], cam: [.1, .85] }, { flow: [0, .15], cut: [.05, .5], kit: [.4, 1] }, { kit: [0, .4], brain: [.1, .85], cam: [.12, 1] }];
const CAM = ['yaw', 'pitch', 'w', 'h', 'tx', 'ty', 'tz'];
const pose = t => {
  const i = clamp(Math.floor(t), 0, POSE.length - 2), f = clamp(t - i), a = POSE[i], b = POSE[i + 1], o = {};
  for (const k in a) { const [p, q] = WHEN[i][k] ?? (CAM.includes(k) ? WHEN[i].cam : null) ?? [0, 1]; o[k] = a[k] === b[k] ? a[k] : mix(a[k], b[k], ease(p, q, f)); }
  return o;
};
// ground colours, by day and by night
const DAY = ['#ffd95f', '#ffd95f', '#a9d4c4', '#a9d4c4', '#173f9d', null, '#ffd95f'], NIGHT = ['#0e1a47', '#0e1a47', '#123a3f', '#123a3f', '#0a1640', null, '#0e1a47'];
const HEAT = [[10, '#9fd0ee'], [18, '#c4e4da'], [25, '#ffdf7d'], [33, '#ffb04f'], [42, '#f9743a'], [50, '#e2432a']], CHILL = [[10, '#12335f'], [18, '#123a42'], [25, '#38331d'], [33, '#5a3312'], [42, '#6d2412'], [50, '#771715']];
const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16)), blend = (a, b, t) => a.map((x, i) => mix(x, b[i], t));
const night = () => { const d = document.documentElement.dataset.theme; return d ? d === 'dark' : dark.matches; };
const weather = () => { const L = night() ? CHILL : HEAT, r = kitchen.room, i = clamp(L.findIndex(h => h[0] >= r), 1, L.length - 1), [a, b] = [L[i - 1], L[i]]; return blend(rgb(a[1]), rgb(b[1]), (r - a[0]) / (b[0] - a[0])); };
const ground = t => { const L = night() ? NIGHT : DAY, i = clamp(Math.floor(t), 0, L.length - 2), g = k => L[k] ? rgb(L[k]) : weather(); return blend(g(i), g(i + 1), ease(.2, .8, t - i)); };

/* ---------- labels: words, the group they point at, the spot in cm, and where the words go on the stage ---------- */
const TAGS = [
  [],
  [['Steel tray', 'tray', [5.7, 8.6, 1], .97, .52, 'r'], ['Light bar', 'light', [-1.6, 6.6, 6.6], .03, .86, 'l'], ['Dial', 'dial', [1.6, 3.7, 7.9], .97, .93, 'r']],
  [['Knob', 'knob', [1.5, 14.6, 0], .97, .06, 'r'], ['Lid', 'lid', [-8.5, 10.5, 1], .03, .22, 'l'], ['Foam', 'slab', [8, 11.7, 0], .97, .4, 'r'], ['Second pan', 'pan2', [-6.8, 9.2, 2], .03, .62, 'l'], ['Rim and seal', 'rim', [8.6, 8.2, 0], .97, .72, 'r'], ['Butter', 'butter', [-4.8, 8, 2], .03, .9, 'l']],
  [['Aluminium pan', 'pan', [6.8, 7, 0], .97, .12, 'r'], ['Foam', 'foam', [-8, 6.6, 0], .03, .22, 'l'], ['Cold block', 'block', [3, 4.6, 1], .97, .34, 'r'], ['Peltier', 'peltier', [-2, 3.5, 1.5], .03, .42, 'l'], ['Heatsink', 'sink', [5.6, 2, 2], .97, .55, 'r'], ['Two fans', 'fans', [-7.6, 2.4, 3], .03, .6, 'l'], ['Dial', 'dial', [1.7, 3.7, 7.6], .97, .9, 'r']],
  [['Foam', 'slab', [-5, 11.7, 0], .03, .1, 'l'], ['Butter', 'butter', [2.6, 8.6, 0], .97, .1, 'r'], ['Pans', 'pan', [6, 6.6, 0], .97, .34, 'r'], ['Fan', 'fans', [-6.8, 3.4, .5], .03, .36, 'l'], ['Heatsink', 'sink', [-3, 1.6, 0], .2, .94, 'c'], ['Peltier', 'peltier', [1.6, 3.55, 0], .62, .94, 'c']],
  [['On a plate\n00 °C', 'plate', [0, 5.4, 0], .22, .2, 'c'], ['In the dish\n00 °C', 'dish', [0, 15.6, 0], .72, .07, 'c']],
  [['Brain', 'board', [2.13, 1.66, -4.7], .97, .2, 'r'], ['USB-C', 'board', [0, 1.66, -5.9], .5, .08, 'c'], ['Fan plugs', 'board', [-3.74, 2, -4.6], .03, .3, 'l'], ['Heat pump driver', 'board', [-1.85, 1.5, -4.64], .03, .88, 'l'], ['Dial, lights, sensors', 'board', [4.1, 1.9, -4.4], .97, .86, 'r']]];

/* ---------- 3D ---------- */
const start = async () => {
  const R = new T.WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: 'high-performance' });
  R.toneMapping = T.NeutralToneMapping; R.shadowMap.enabled = true; R.shadowMap.type = T.PCFSoftShadowMap; R.localClippingEnabled = true;
  const scene = new T.Scene(), cam = new T.PerspectiveCamera(24, 1, 1, 400), G = {}, dish = new T.Group(), rig = new T.Group(), rigIn = new T.Group();
  scene.add(dish); dish.add(rig); rig.add(rigIn); const PIV = new T.Vector3(0, 10, 0); rigIn.position.copy(PIV).negate();
  const slice = new T.Plane(new T.Vector3(0, 0, -1), 99), slice2 = new T.Plane(new T.Vector3(0, 0, -1), 99), wipe = new T.Plane(new T.Vector3(0, -1, 0), 99);

  // finishes
  const M = {
    shell: { color: '#efe5d0', roughness: .46, clearcoat: .6, clearcoatRoughness: .13 }, blue: { color: '#1742b0', roughness: .32, clearcoat: .7, clearcoatRoughness: .2 }, brass: { color: '#e6b866', roughness: .25, metalness: 1 },
    steel: { color: '#d3d6d9', roughness: .3, metalness: 1 }, tray: { color: '#dde0e2', roughness: .2, metalness: 1 }, alu: { color: '#ccd0d5', roughness: .4, metalness: 1 }, foam: { color: '#f3a5b2', roughness: .95 }, rubber: { color: '#30333a', roughness: .8 },
    butter: { color: '#f8d25c', roughness: .42, clearcoat: .25, clearcoatRoughness: .5, emissive: '#e8a820', emissiveIntensity: .1 }, ceramic: { color: '#f3f2ee', roughness: .4 }, nylon: { color: '#f0eee6', roughness: .5 }, black: { color: '#1b1c20', roughness: .5 }, fan: { color: '#d5dae1', roughness: .5 }, blade: { color: '#3a4453', roughness: .4 },
    diffuser: { color: '#fff4dc', roughness: .35 }, pcbw: { color: '#e9ebee', roughness: .5 }, pcb: { color: '#123f96', roughness: .38, clearcoat: .5 }, chip: { color: '#1b1c21', roughness: .45 }, ferrite: { color: '#44474d', roughness: .6 }, ceracap: { color: '#bf9a6c', roughness: .5 }, white: { color: '#f3f0e6', roughness: .5 }, fanplug: { color: '#202328', roughness: .5 }, gold: { color: '#dcb04e', roughness: .3, metalness: 1 }, fuse: { color: '#2f9c5c', roughness: .4 } };
  const made = {}, finish = (k, way) => made[k + way] ??= Object.assign(M[k].clearcoat ? new T.MeshPhysicalMaterial({ ...M[k], vertexColors: true }) : new T.MeshStandardMaterial({ ...M[k], vertexColors: true }),
    way === 'board' ? {} : { clippingPlanes: way === 'front' ? [slice, wipe] : way === 'near' ? [slice2, wipe] : [wipe], clipShadows: true, side: way === 'front' ? T.DoubleSide : T.FrontSide });

  // the parts, packed by tools/export_model.py
  const bar = $('#load'); bar.hidden = false; bar.textContent = 'Loading the 3D model';
  const res = await fetch('model/dish.json'), bits = []; if (!res.ok) throw Error('model ' + res.status); let got = 0;
  for (const rd = res.body.getReader(); ;) { const { done, value } = await rd.read(); if (done) break; bits.push(value); got += value.length; bar.textContent = `Loading the 3D model, ${(got / 1e6).toFixed(1)} of 3.7 MB`; }
  const { pieces: man, data } = JSON.parse(await new Blob(bits).text()), raw = atob(data), buf = new ArrayBuffer(raw.length), bytes = new Uint8Array(buf); for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
  const pivots = { dial: [0, 3.7, 0], blades0: [0, 2.55, 2.5], blades1: [0, 2.55, -1.5], board: [0, 1.33, -4.93] };
  for (const e of man) {
    const g = G[e.g] ??= new T.Group(), v = new T.BufferGeometry(); let o = e.at;
    if (!g.parent) { (LID.includes(e.g) ? rigIn : dish).add(g); g.userData.home = new T.Vector3(...pivots[e.g] ?? [0, 0, 0]); }
    v.setAttribute('position', new T.BufferAttribute(new Int16Array(buf, o, e.n * 4), 4)); o += e.n * 8;
    v.setAttribute('normal', new T.BufferAttribute(new Int8Array(buf, o, e.n * 4), 4, true)); o += e.n * 4;
    v.setAttribute('color', new T.BufferAttribute(new Uint8Array(buf, o, e.n * 4), 4, true)); o += e.n * 4;
    v.setIndex(new T.BufferAttribute(new Uint16Array(buf, o, e.i), 1));
    const way = e.g === 'board' ? 'board' : e.h === 'f' ? 'front' : e.h === 'w' && /fans|blades|dial|pot|light/.test(e.g) ? 'near' : 'back';
    const m = new T.Mesh(v, finish(e.m, way)); m.scale.setScalar(1 / 1280); m.position.copy(g.userData.home).negate(); m.castShadow = m.receiveShadow = true; if (e.h === 'f') m.userData.front = 1; g.add(m);
  }
  const tex = (u, srgb) => new Promise((y, n) => new T.TextureLoader().load(u, t => { if (srgb) t.colorSpace = T.SRGBColorSpace; t.anisotropy = 8; y(t); }, 0, n));
  const [boardTop, contact] = await Promise.all([tex('model/board.webp', 1), tex('model/contact.png')]);
  const top = new T.Mesh(new T.PlaneGeometry(9.98, 2.23), new T.MeshPhysicalMaterial({ map: boardTop, roughness: .36, clearcoat: .55, clearcoatRoughness: .25 })); top.rotation.x = -PI / 2; top.position.set(0, 1.331, -4.935).sub(G.board.userData.home); top.receiveShadow = true; G.board.add(top);

  // worktop: a caught shadow, and the soft dark patch under the dish
  const floor = new T.Mesh(new T.PlaneGeometry(400, 400), new T.ShadowMaterial({ opacity: .3 })); floor.rotation.x = -PI / 2; floor.receiveShadow = true; scene.add(floor);
  contact.flipY = false; contact.needsUpdate = true;
  const under = new T.Mesh(new T.PlaneGeometry(44, 44), new T.MeshBasicMaterial({ map: contact, transparent: true, depthWrite: false, toneMapped: false })); under.rotation.x = -PI / 2; under.position.y = .01; scene.add(under);

  // light: a window on the left, a fill on the right, and a small bright room for the metal to reflect
  const key = new T.DirectionalLight('#fff3df', 2.6); key.castShadow = true; key.shadow.mapSize.set(2048, 2048); key.shadow.bias = -.0004; key.shadow.normalBias = .03; key.shadow.radius = 5; scene.add(key, key.target);
  const lightRoom = () => {
    const n = night(), s = new T.Scene(), add = (c, k, w, h, x, y, z) => { const m = new T.Mesh(new T.PlaneGeometry(w, h), new T.MeshBasicMaterial({ color: new T.Color(c).multiplyScalar(k), side: T.DoubleSide })); m.position.set(x, y, z); m.lookAt(0, 0, 0); s.add(m); };
    s.background = new T.Color(n ? '#1a2550' : '#c9c8c6').multiplyScalar(n ? .5 : 1);
    for (const [i, j] of [[0, 0], [1, 0], [0, 1], [1, 1]]) add('#fffaf0', n ? 7 : 13, 3.2, 3.8, -7 + i * 1.6, 3.2 + j * 4.3, 6 + i * 3.1);
    add('#dfeaff', n ? 2.2 : 3.2, 5, 9, 10, 4, 3); add('#ffffff', n ? 1.2 : 3, 12, 12, 0, 12, -2); add(n ? '#24357f' : '#f3e2b4', n ? .7 : .8, 40, 40, 0, -9, 0); add('#fff8ea', n ? .7 : 1.6, 11, 13, 5, -1.5, 13);
    const p = new T.PMREMGenerator(R); scene.environment?.dispose(); scene.environment = p.fromScene(s, .035).texture; p.dispose();
    scene.environmentIntensity = n ? .75 : .78; key.intensity = n ? 1.5 : 2.1; key.color.set(n ? '#ffe2b8' : '#fff8ec');
  };

  // the light bar: eight LEDs behind a frosted lens
  const lens = document.createElement('canvas'); lens.width = 256; lens.height = 46; const lc = lens.getContext('2d'), lensTex = new T.CanvasTexture(lens); lensTex.colorSpace = T.SRGBColorSpace;
  const near = m => Object.assign(m, { clippingPlanes: [slice2, wipe] });
  const glass = new T.Mesh(new T.PlaneGeometry(5, .9), near(new T.MeshBasicMaterial({ map: lensTex, transparent: true, toneMapped: false }))); glass.position.set(0, 6.6, 6.62); G.light.add(glass);
  const hc = document.createElement('canvas'); hc.width = hc.height = 128; { const c = hc.getContext('2d'), g = c.createRadialGradient(64, 64, 4, 64, 64, 64); g.addColorStop(0, '#fff'); g.addColorStop(.35, '#ffffff66'); g.addColorStop(1, '#fff0'); c.fillStyle = g; c.fillRect(0, 0, 128, 128); }
  const halo = new T.Mesh(new T.PlaneGeometry(12, 7), near(new T.MeshBasicMaterial({ map: new T.CanvasTexture(hc), transparent: true, depthWrite: false, toneMapped: false }))); halo.position.set(0, 6.6, 6.605); halo.renderOrder = 1; glass.renderOrder = 2; G.light.add(halo);
  const LED = { blue: [58, 132, 255], orange: [255, 122, 26], yellow: [255, 176, 24], white: [255, 244, 224] };
  const lights = (c, lit, level) => {
    lc.clearRect(0, 0, 256, 46); lc.fillStyle = '#fff6e2'; lc.beginPath(); lc.roundRect(1, 1, 254, 44, 22); lc.fill(); lc.save(); lc.clip();
    for (let i = 0; i < 8; i++) { const a = clamp(lit - i) * level, x = 16 + i * 32, g = lc.createRadialGradient(x, 23, 2, x, 23, 34); if (a < .02) continue; g.addColorStop(0, `rgba(${c},${a})`); g.addColorStop(.6, `rgba(${c},${a * .75})`); g.addColorStop(1, `rgba(${c},0)`); lc.fillStyle = g; lc.fillRect(0, 0, 256, 46); }
    lc.restore(); lensTex.needsUpdate = true; halo.material.color.setRGB(...c.map(x => (x / 255) ** 2.2)); halo.material.opacity = level * min(1, lit / 6) * (night() ? .75 : .42);
  };

  // a plate, and an ordinary pat of butter that has to take the weather as it comes
  const plate = G.plate = new T.Group(); plate.userData.home = new T.Vector3(); plate.position.set(-16.6, 0, 9.4); scene.add(plate);
  const china = new T.MeshPhysicalMaterial({ color: '#fbfaf6', roughness: .25, clearcoat: 1, clearcoatRoughness: .08, side: T.DoubleSide }), dishy = new T.Mesh(new T.LatheGeometry([[0, .3], [6.6, .3], [7.6, .42], [9.4, 1.05], [10, 1.32], [10.1, 1.38], [9.9, 1.4], [9.2, 1.16], [7.5, .62], [6.4, .5], [0, .5]].map(p => new T.Vector2(...p)), 96), china);
  dishy.castShadow = dishy.receiveShadow = true; plate.add(dishy); const hoop = new T.Mesh(new T.TorusGeometry(9.75, .075, 8, 96), new T.MeshStandardMaterial({ color: '#1742b0', roughness: .3 })); hoop.rotation.x = PI / 2; hoop.position.y = 1.4; plate.add(hoop);
  const lump = (U, V, mat) => {
    const g = new T.BufferGeometry(), p = new Float32Array((U + 1) * (V + 1) * 3), ix = []; g.setAttribute('position', new T.BufferAttribute(p, 3));
    for (let u = 0; u < U; u++) for (let v = 0; v < V; v++) { const a = u * (V + 1) + v, b = a + V + 1; ix.push(a, a + 1, b, a + 1, b + 1, b); } g.setIndex(ix);
    const m = new T.Mesh(g, mat); m.castShadow = m.receiveShadow = true; m.position.y = .5; plate.add(m); const pw = (x, e) => Math.sign(x) * abs(x) ** e;
    m.shape = (a, b, h, round, plan, wob) => { let k = 0; for (let u = 0; u <= U; u++) { const q = (u / U) ** .8 * PI / 2, r = sin(q) ** round, y = cos(q) ** round; for (let v = 0; v <= V; v++) { const t = v / V * 2 * PI, w = 1 + wob * (.10 * sin(3 * t + 1) + .07 * sin(5 * t + 4) + .04 * sin(8 * t)); p[k++] = a * r * pw(cos(t), plan) * w; p[k++] = h * y; p[k++] = b * r * pw(sin(t), plan) * w; } }
      g.attributes.position.needsUpdate = true; g.computeVertexNormals(); const n = g.attributes.normal; for (let u = 0; u <= U; u++) { const s = u * (V + 1), e = s + V, x = n.getX(s) + n.getX(e), y = n.getY(s) + n.getY(e), z = n.getZ(s) + n.getZ(e), l = hypot(x, y, z) || 1; n.setXYZ(s, x / l, y / l, z / l); n.setXYZ(e, x / l, y / l, z / l); } g.computeBoundingSphere(); }; return m; };
  const pat = lump(28, 88, new T.MeshPhysicalMaterial({ ...M.butter })), pool = lump(14, 88, new T.MeshPhysicalMaterial({ color: '#f2b01e', roughness: .04, clearcoat: 1, transparent: true, opacity: .84 })); let melted = -1;
  const melt = m => { if (abs(m - melted) < .002) return; melted = m; const s = ease(0, .42, m), d = ease(.36, 1, m); pat.shape(mix(mix(4.8, 5.7, s), 3, d), mix(mix(3.3, 4.3, s), 2.2, d), mix(mix(4.6, 2.9, s), .2, d), mix(.13, .62, m ** .6), mix(.14, .8, m), s); pat.material.roughness = mix(.44, .12, s); pat.material.color.set('#f8d25c').lerp(new T.Color('#f3b92c'), s * .7); pat.visible = m < .995; pool.visible = m > .1; const r = mix(4, 7.7, ease(.1, 1, m)); pool.shape(r, r * .9, .26, .7, .95, 1); };

  // heat and air, as moving beads
  const P = (n, r) => { const m = new T.InstancedMesh(new T.SphereGeometry(r, 12, 8), new T.MeshBasicMaterial({ toneMapped: false, transparent: true }), n); m.instanceMatrix.setUsage(T.DynamicDrawUsage); m.frustumCulled = false; scene.add(m); return m; };
  const WAY = [
    [[-12.5, 9.2], [-8.3, 8.8], [-6.3, 8.4], [-6, 6.6], [-5.4, 5.45], [-2.4, 5.4], [-1.2, 4.6], [-1, 3.5], [-1.4, 2.7], [.4, 1.9], [5, 1.8], [9, 1.9], [14, 2.6]],
    [[12.5, 9.6], [8.3, 9.2], [6.3, 8.6], [6, 6.6], [5.4, 5.45], [2.4, 5.4], [1.3, 4.6], [1, 3.5], [1.8, 2.8], [3, 2.2], [6, 2.2], [9, 2.4], [14, 3.4]],
    [[-1.5, 17], [-2.4, 12.6], [-3.4, 10.7], [-5.8, 10.4], [-6.1, 8], [-5.8, 5.6], [-2, 5.4], [-.4, 4.6], [-.3, 3.5], [.6, 2.6], [2.6, 1.3], [6, 1.2], [9, 1.2], [14, 1.6]],
    [[3, 17], [3.4, 12.6], [4, 10.7], [5.9, 10.4], [6.1, 8], [5.7, 5.6], [2, 5.4], [.4, 4.6], [.4, 3.5], [2.2, 2.7], [4, 2.7], [6, 2.8], [9, 3], [14, 4.4]]].map(p => new T.CatmullRomCurve3(p.map(([x, y]) => new T.Vector3(x, y, .28)), false, 'centripetal').getSpacedPoints(160));
  const warm = P(132, .22), air = P(84, .12), seed = i => { const x = sin(i * 127.1 + 3) * 43758.5453; return x - Math.floor(x); }, D = new T.Object3D(), C = new T.Color(), cold = new T.Color('#bfe9ff'), mild = new T.Color('#ffc18c');
  const flow = (k, t) => {
    warm.visible = air.visible = k > .01; if (k < .01) return;
    for (let i = 0; i < warm.count; i++) { const w = WAY[i % 4]; let s = (seed(i) + t * .052) % 1; s = s < .3 ? s * .55 : .165 + (s - .3) / .7 * .835; const q = w[min(160, Math.floor(s * 160))], end = min(ease(0, .05, s), 1 - ease(.93, 1, s)); D.position.set(q.x + (seed(i + 9) - .5) * .5, q.y + (seed(i + 5) - .5) * .36, .3 + seed(i + 2) * .5); D.rotation.z = 0; D.scale.setScalar(max(1e-4, end * k * mix(.6, 1.15, seed(i + 7)))); D.updateMatrix(); warm.setMatrixAt(i, D.matrix); warm.setColorAt(i, C.set('#ff8b3d').lerp(new T.Color('#ff4a21'), ease(.3, .6, s))); }
    for (let i = 0; i < air.count; i++) { const s = (seed(i + 50) + t * (.34 + .1 * seed(i))) % 1, x = mix(-15, 15.5, s), y0 = .9 + 2.3 * seed(i + 31), out = ease(8, 15, x) - ease(-8, -15, x); D.position.set(x, y0 + abs(out) * (seed(i + 3) - .35) * 2.2, .35 + seed(i + 8) * .9); D.scale.set(4.6 * k * min(ease(0, .1, s), 1 - ease(.88, 1, s)) + 1e-4, .55 * k + 1e-4, .55 * k + 1e-4); D.updateMatrix(); air.setMatrixAt(i, D.matrix); air.setColorAt(i, C.copy(cold).lerp(mild, ease(-4, 6, x))); }
    warm.instanceMatrix.needsUpdate = air.instanceMatrix.needsUpdate = warm.instanceColor.needsUpdate = air.instanceColor.needsUpdate = true;
  };

  // labels
  const box = $('#tags'), wires = $('#lines'), marks = TAGS.map((L, n) => L.map(([t, g, p, u, v, al]) => { const s = document.createElement('span'), w = document.createElementNS(wires.namespaceURI, 'path'), c = document.createElementNS(wires.namespaceURI, 'circle'); s.textContent = t; s.style.textAlign = { l: 'left', r: 'right', c: 'center' }[al]; c.setAttribute('r', 3.5); box.append(s); wires.append(w, c); return { s, w, c, g, p: new T.Vector3(...p), u, v, al, n }; })).flat(), V = new T.Vector3();
  const [plain, kept] = marks.filter(m => m.n === 5); G.dish = dish; dish.userData.home = new T.Vector3();

  // size
  let W = 1, H = 1, q = 1, slow = 0, dirty = true;
  const fit = () => { W = stage.clientWidth; H = stage.clientHeight; R.setPixelRatio(min(devicePixelRatio || 1, 2) * q); R.setSize(W, H, false); cam.aspect = W / H; wires.setAttribute('viewBox', `0 0 ${W} ${H}`); for (const m of marks) { m.lw = m.s.offsetWidth; m.lh = m.s.offsetHeight; } dirty = true; };
  const seen = new ResizeObserver(fit); seen.observe(stage);

  // turning it by hand
  let turn = 0, spin = 0, held = null, hop = 0, hopv = 0;
  stage.addEventListener('pointerdown', e => { held = { x: e.clientX, y: e.clientY, x0: e.clientX, moved: false }; });
  addEventListener('pointermove', e => { if (!held) return; const d = e.clientX - held.x; if (abs(e.clientX - held.x0) > 6) held.moved = true; if (held.moved) { turn += d * -.009; spin = d * -.009; } held.x = e.clientX; wake(); });
  addEventListener('pointerup', () => { if (held && !held.moved) hopv = 26; held = null; wake(); }); addEventListener('pointercancel', () => { held = null; });

  // how far through the story the page is
  let spans = [];
  const measure = () => { const y = scrollY, small = innerWidth <= 820, line = small ? (stage.clientHeight + innerHeight) / 2 : innerHeight / 2; spans = steps.map(s => { const b = s.getBoundingClientRect(), pad = min(60, b.height * .2); return [b.top + y - line + pad, b.bottom + y - line - pad]; }); };
  const story = () => { const y = scrollY; for (let i = 0; i < spans.length; i++) { if (y < spans[i][0]) return i ? i - 1 + clamp((y - spans[i - 1][1]) / (spans[i][0] - spans[i - 1][1])) : 0; if (y <= spans[i][1]) return i; } return spans.length - 1; };
  const again = new ResizeObserver(measure); again.observe(document.body); measure();

  let shown = story(), room = kitchen.room, dialA = 0, puff = 0;
  const frame = (t, dt) => {
    const s = pose(t), idle = calm.matches ? 0 : 1, kit = s.kit;
    // the hand on the lid
    hopv += (-hop * 190 - hopv * 11) * dt; hop = max(0, hop + hopv * dt); if (hop <= 0 && hopv < 0) hopv *= -.35; if (abs(hopv) < .3 && hop < .02) hop = hopv = 0;
    kitchen.lid = mix(kitchen.lidTo, kitchen.lid, exp(-dt * 7)); room = mix(kitchen.room, room, exp(-dt * 5)); if (!held) { turn += spin; spin *= exp(-dt * 5); if (abs(t - Math.round(t)) > .08) turn = mix(0, turn, exp(-dt * 5)); }
    for (const k in APART) { const g = G[k], a = APART[k], d = clamp((a[1] / 54) * .42), e = LID.includes(k) ? ease(0, .72, s.apart) : ease(d * .5, .5 + d, s.apart); g.position.copy(g.userData.home); g.position.x += a[0] * e; g.position.y += a[1] * e; g.position.z += a[2] * e; }
    const up = s.lid, kl = kitchen.lid * kit; rig.position.set(PIV.x + 3.2 * up, PIV.y + 8.6 * up + 6.4 * kl + hop * (1 - s.apart) * (1 - s.cut), PIV.z - 4.6 * up); rig.rotation.set(-.32 * up, .12 * up, -.3 * up - .1 * kl);
    G.tray.position.y += 1.7 * s.tray; G.butter.position.y += 1.7 * s.tray;
    slice.constant = s.cut < .001 ? 99 : mix(7.6, .001, s.cut); slice2.constant = s.cut < .001 ? 99 : mix(9.6, .52, s.cut); for (const g in G) if (g !== 'plate' && g !== 'dish') for (const m of G[g].children) if (m.userData.front) m.visible = s.cut < .999;
    wipe.constant = s.brain < .001 ? 99 : mix(18, -.6, s.brain); under.material.opacity = (1 - ease(.5, .95, s.brain)) * (night() ? .75 : .5); G.board.position.y += 3.4 * s.brain; G.board.rotation.set(.06 * s.brain * sin(clock * .7) * idle, 0, 0);
    plate.visible = kit > .01; plate.position.y = mix(-3, 0, ease(0, .5, kit)); plate.scale.setScalar(max(.001, .92 * ease(0, .9, kit))); melt(ease(26.5, 37, room)); plain.s.textContent = `On a plate\n${kitchen.room} °C`; kept.s.textContent = `In the dish\n${Math.round((kitchen.lo + kitchen.hi) / 2)} °C`;
    // dial, fans, lights
    const since = clock - kitchen.changed, want = kit > .5 ? (kitchen.set - 18) / 6 * 4.4 : 0; dialA = mix(want, dialA, exp(-dt * 9)); G.dial.rotation.z = -dialA;
    const blow = s.flow > .5 ? 1 : kit > .5 ? kitchen.fan / 100 : s.apart > .5 ? .25 : 0; puff = mix(blow, puff, exp(-dt * 2)); for (const b of ['blades0', 'blades1']) G[b].rotation.x += puff * 26 * dt * idle;
    if (s.cut > .3) lights(LED.blue, 8, .9); else if (kit > .5 && since < 1.4) lights(LED.yellow, 1 + (kitchen.set - 15) / 6 * 7, 1); else if (kit > .5 && since < 5 && kitchen.set !== kitchen.from) lights(kitchen.set < kitchen.from ? LED.blue : LED.orange, 1 + (since - 1.4) * 2.2, 1); else lights(LED.yellow, 8, t < .5 ? .62 + .3 * sin(clock * 1.6) * idle : .7);
    flow(s.flow, idle ? clock : 7);
    // camera
    const yaw = s.yaw + turn + (t < 6 && s.cut < .5 ? .13 : .05) * sin(clock * .42) * idle, tan = Math.tan(cam.fov * PI / 360), dist = max(s.h / 2 / tan, s.w / 2 / (tan * cam.aspect)) + 6;
    V.set(s.tx, s.ty, s.tz); cam.position.set(V.x + sin(yaw) * cos(s.pitch) * dist, V.y + sin(s.pitch) * dist, V.z + cos(yaw) * cos(s.pitch) * dist); cam.lookAt(V); cam.updateProjectionMatrix(); cam.updateMatrixWorld();
    key.target.position.copy(V); key.position.set(V.x - 34, V.y + 46, V.z + 30); const e = max(s.w, s.h) * .82, sc = key.shadow.camera; sc.left = sc.bottom = -e; sc.right = sc.top = e; sc.near = 5; sc.far = 130; sc.updateProjectionMatrix();
    // ground
    const c = ground(t).map(Math.round), lum = (c[0] * .3 + c[1] * .59 + c[2] * .11) / 255; stage.style.backgroundColor = `rgb(${c})`; stage.style.setProperty('--tag', lum > .5 ? '#13265f' : '#fff4d6'); floor.material.color.setRGB(...c.map(x => (x / 255) ** 2.2 * .12)); under.material.color.setRGB(...c.map(x => x / 255 * .22)); floor.material.opacity = (lum > .5 ? .34 : .5) * (1 - ease(.4, .9, s.brain));
    // labels
    for (const m of marks) {
      const o = 1 - ease(.04, .2, abs(t - m.n)); m.s.style.opacity = m.w.style.opacity = m.c.style.opacity = o; if (o < .01) { m.s.style.visibility = 'hidden'; continue; } m.s.style.visibility = 'visible';
      const g = G[m.g]; g.updateWorldMatrix(true, false); V.copy(m.p).sub(g.userData.home).applyMatrix4(g.matrixWorld).project(cam); const ax = (V.x + 1) / 2 * W, ay = (1 - V.y) / 2 * H;
      const x = clamp(m.u * W - (m.al === 'r' ? m.lw : m.al === 'c' ? m.lw / 2 : 0), 10, W - m.lw - 10), y = clamp(m.v * H - m.lh / 2, 6, H - m.lh - 6); m.s.style.transform = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px)`;
      const bx = m.al === 'l' ? x + m.lw + 6 : m.al === 'r' ? x - 6 : clamp(ax, x + 6, x + m.lw - 6), by = m.al === 'c' ? (ay > y + m.lh ? y + m.lh + 4 : y - 4) : y + m.lh / 2; m.w.setAttribute('d', `M${bx.toFixed(1)} ${by.toFixed(1)}L${ax.toFixed(1)} ${ay.toFixed(1)}`); m.c.setAttribute('cx', ax.toFixed(1)); m.c.setAttribute('cy', ay.toFixed(1));
    }
    R.render(scene, cam);
  };

  lightRoom(); dark.addEventListener('change', () => { lightRoom(); wake(); }); new MutationObserver(() => { lightRoom(); wake(); }).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  fit(); melt(0); R.compile(scene, cam); frame(shown, 0); bar.hidden = true; stage.classList.add('on');

  // draw only while the stage is on screen
  let on = true, last = 0, id = 0;
  const loop = now => {
    id = 0; const dt = min(.05, (now - last) / 1000 || .016); last = now; clock += dt;
    const to = story(); shown = calm.matches ? Math.round(to) : abs(to - shown) < .0005 ? to : mix(to, shown, exp(-dt * 7)); frame(shown, dt);
    if (dt > .028) { if (++slow > 40 && q > .55) { q *= .8; slow = 0; fit(); } } else slow = max(0, slow - .5);
    if (on && !document.hidden && !(calm.matches && !held && abs(kitchen.lid - kitchen.lidTo) < .002 && abs(room - kitchen.room) < .02 && clock - kitchen.changed > 6)) next();
  };
  const next = () => { id ||= requestAnimationFrame(loop); }; wake = () => { if (on) next(); };
  new IntersectionObserver(e => { on = e.at(-1).isIntersecting; if (on) { last = performance.now(); next(); } }).observe(stage);
  addEventListener('visibilitychange', () => { last = performance.now(); wake(); }); addEventListener('scroll', () => wake(), { passive: true }); addEventListener('resize', () => { measure(); wake(); });
  stage.pose = (t, at = 0) => { on = false; if (id) cancelAnimationFrame(id); clock = at; for (let i = 0; i < 40; i++) { kitchen.lid = kitchen.lidTo; room = kitchen.room; } frame(t, .0001); return R.info.render; };
  next();
};
start().catch(e => { console.warn('No 3D here, so the picture stays:', e); $('#load').hidden = true; });
