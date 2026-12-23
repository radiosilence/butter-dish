// The parts of the page that don't need 3D: the chart of the day and the reel of drawings.
import { DAY } from './data.js';
const $ = s => document.querySelector(s), NS = 'http://www.w3.org/2000/svg';
const clock = h => { const t = Math.round(h * 60) % 1440, m = t % 60, x = Math.floor(t / 60); return `${x % 12 || 12}${m ? '.' + String(m).padStart(2, '0') : ''} ${x < 12 ? 'am' : 'pm'}`; };
{
  const svg = $('#chart'), tip = $('#tip'), box = svg.parentNode;
  let W = 0, H = 0, X, Y;
  const el = (n, a, t) => { const e = document.createElementNS(NS, n); for (const k in a) e.setAttribute(k, a[k]); if (t) e.textContent = t; svg.append(e); return e; };
  const draw = () => {
    W = svg.clientWidth; H = svg.clientHeight; if (!W) return;
    svg.replaceChildren(); svg.setAttribute('viewBox', `0 0 ${W} ${H}`);
    const l = 40, r = 8, t = 26, b = 30, h0 = DAY[0][0], h1 = DAY.at(-1)[0];
    X = h => l + (h - h0) / (h1 - h0) * (W - l - r); Y = c => H - b - c / 40 * (H - t - b);
    el('rect', { x: l, y: Y(21), width: W - l - r, height: Y(15) - Y(21), fill: '#ffd95f', opacity: .22 });
    for (const c of [0, 10, 20, 30, 40]) { el('path', { d: `M${l} ${Y(c)}H${W - r}`, stroke: '#ffffff', 'stroke-opacity': c ? .18 : .5 }); el('text', { x: l - 8, y: Y(c) + 5, 'text-anchor': 'end', class: 'ax' }, c + '°'); }
    for (const h of W < 460 ? [6, 12, 18, 24, 30] : [6, 9, 12, 15, 18, 21, 24, 27, 30]) el('text', { x: X(h), y: H - 8, 'text-anchor': h === 6 ? 'start' : 'middle', class: 'ax' }, h === 24 ? 'midnight' : h === 12 ? 'noon' : clock(h));
    const path = k => DAY.filter(d => d[k] !== null).map((d, i) => `${i ? 'L' : 'M'}${X(d[0]).toFixed(1)} ${Y(d[k]).toFixed(1)}`).join('');
    el('path', { d: path(1), fill: 'none', stroke: '#ff8a5c', 'stroke-width': 3, 'stroke-linejoin': 'round' });
    el('path', { d: path(2), fill: 'none', stroke: '#ffd95f', 'stroke-width': 4, 'stroke-linejoin': 'round' });
    el('text', { x: X(15.6), y: Y(36) - 10, 'text-anchor': 'middle' }, 'The room');
    el('text', { x: X(15.6), y: Y(17.6) + 26, 'text-anchor': 'middle' }, 'The butter');
    el('text', { x: X(7) + 12, y: Y(5) + 12 }, 'Block goes in'); el('circle', { cx: X(7), cy: Y(5), r: 5, fill: '#ffd95f' });
    const g = el('g', { opacity: 0, id: 'cross' }); g.innerHTML = '<path stroke="#fff" stroke-opacity=".6"/><circle r="6" fill="#ff8a5c" stroke="#1b47b4" stroke-width="2"/><circle r="6" fill="#ffd95f" stroke="#1b47b4" stroke-width="2"/>';
  };
  const show = e => {
    const x = e.clientX - svg.getBoundingClientRect().left, h = DAY[0][0] + (x - 40) / (W - 48) * (DAY.at(-1)[0] - DAY[0][0]);
    const d = DAY.reduce((a, c) => Math.abs(c[0] - h) < Math.abs(a[0] - h) ? c : a), g = $('#cross'); if (!g) return;
    const [p, a, b] = g.children; g.setAttribute('opacity', 1); p.setAttribute('d', `M${X(d[0])} 26V${H - 30}`); a.setAttribute('cx', X(d[0])); a.setAttribute('cy', Y(d[1])); b.setAttribute('cx', X(d[0])); b.setAttribute('cy', d[2] === null ? -99 : Y(d[2]));
    tip.hidden = false; tip.textContent = `${clock(d[0])}: room ${d[1]} °C${d[2] === null ? '' : `, butter ${d[2]} °C`}, ${d[3].toFixed(1)} W`;
    const w = tip.offsetWidth; tip.style.transform = `translate(${Math.max(0, Math.min(box.clientWidth - w, X(d[0]) - w / 2))}px,-14px)`;
  };
  const hide = () => { tip.hidden = true; $('#cross')?.setAttribute('opacity', 0); };
  svg.addEventListener('pointermove', show); svg.addEventListener('pointerdown', show); svg.addEventListener('pointerleave', hide);
  const seen = new ResizeObserver(draw); seen.observe(svg);
}
{
  const S = [
    ['front', 'The front, with sizes in millimetres', 889],
    ['side', 'The left side, with the air vents', 868],
    ['section', 'Sliced side to side, layer by layer', 748],
    ['section-side', 'Sliced front to back', 721],
    ['cut', 'The cutaway', 1259],
    ['lid', 'The lid taken apart', 1191],
    ['base', 'The base taken apart', 1684],
    ['heat', 'Why the lid has a pan in it, in a 40 °C room', 1544],
    ['plugs', 'What plugs in where', 1253],
    ['circuit', 'How the circuit works', 1383]];
  const reel = $('#reel');
  reel.innerHTML = S.map(([f, t, h]) => `<figure><img src="img/sheet-${f}.webp" alt="${t}" width="1040" height="${h}" loading="lazy" decoding="async"><figcaption>${t}</figcaption></figure>`).join('');
  const go = d => { const f = [...reel.children], x = reel.scrollLeft, w = f[1].offsetLeft - f[0].offsetLeft; reel.scrollTo({ left: (Math.round(x / w) + d) * w, behavior: matchMedia('(prefers-reduced-motion:reduce)').matches ? 'auto' : 'smooth' }); };
  $('#prev').onclick = () => go(-1); $('#next').onclick = () => go(1);
  reel.addEventListener('keydown', e => { if (e.key === 'ArrowRight') { go(1); e.preventDefault(); } if (e.key === 'ArrowLeft') { go(-1); e.preventDefault(); } });
}
