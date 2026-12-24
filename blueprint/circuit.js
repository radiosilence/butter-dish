// The board's power side, small enough to run on a phone. Same circuit and values as the ngspice files in the repo.
const DT = 1e-7, PWM = 1 / 78125;
const lim = (x, a, b) => Math.max(a, Math.min(b, x));

/** Peltier drive. amps: what the program wants. gap: kelvin across the Peltier. fault: '', 'short', 'open', 'r9short', 'r9open'. */
export function drive({ amps = 1.2, gap = 0, volts = 9, cable = .2, fault = '' }) {
  const half = volts < 7.5 ? .5 : 1, want = amps * half, rs = .35, rl = .16, L = 47e-6, C = 44e-6 * .8, seeb = .051 * gap, rin = cable + .05 + .1 + .043;
  let R = 4.3, r9 = 2000, vm = volts, i = 0, vc = 0, vs = 0, off = 0, sleep = 0, ip = 0, duty = 0;
  const target = lim((want * (4.3 + rl + 2 * rs) + seeb) / (volts - .45 * want), 0, .95), CM = 106e-6, T0 = 9e-3;
  const T1 = T0 + 5e-4 + (volts < 7.5 ? 7e-3 : 0), view = [], t0v = T0 - 1e-4; let resets = 0, trips = 0, peak = 0, n = 0, sI = 0, sT = 0, sV = 0, sS = 0, sQ = 0, m = 0;
  const every = Math.max(1, Math.round((T1 - t0v) / DT / 1500)); let hi = -9, lo = 9, tHi = -9, tLo = 9;
  for (let t = 0; t < T1; t += DT) {
    if (t >= T0) { if (fault === 'short') R = .1; if (fault === 'open') R = 1e6; if (fault === 'r9short') r9 = .001; if (fault === 'r9open') r9 = 1e6; }
    duty = target * Math.min(1, t / 4e-3);
    if (sleep > 0) { sleep -= DT; } else if (vm < 4.35) { sleep = 1e-3; resets++; }
    const awake = sleep <= 0, on = awake && off <= 0 && (t / PWM) % 1 < duty; if (off > 0) off -= DT;
    const it = (vc - seeb) / R; let v1, v2;
    if (awake) { v1 = on ? vm - rs * i : -rs * i; v2 = rs * i; } else { v1 = i > 1e-3 ? -.7 : i < -1e-3 ? vm + .7 : vc / 2; v2 = i > 1e-3 ? vm + .7 : i < -1e-3 ? -.7 : -vc / 2; if (Math.abs(i) <= 1e-3) i = 0; }
    i += (v1 - v2 - rl * i - vc) / L * DT; vc += (i - it) / C * DT; if (R < 1) vc = lim(vc, -9, 9);
    // the chip mirrors a thousandth of the forward current in its low sides
    const sense = awake ? Math.max(i, 0) + (on ? 0 : Math.max(-i, 0)) : 0; ip += (sense * 1e-3 - ip) * DT / 3e-7;
    const vip = Math.min(5, (ip + vs / 1000) / (1 / r9 + 1 / 1000)); vs += (vip - vs) / 1000 / 1e-7 * DT;
    if (awake && off <= 0 && on && vip > 3.3) { off = 25e-6; trips += t >= T0 - 2e-3; }
    vm += ((volts - 1 / Math.max(vm, 3) * rin * 1 - vm) / rin - (on ? i : 0) - .003) / CM * DT;
    if (t >= t0v) {
      hi = Math.max(hi, i); lo = Math.min(lo, i); tHi = Math.max(tHi, it); tLo = Math.min(tLo, it); peak = Math.max(peak, i);
      if (++n % every === 0) { view.push([(t - T0) * 1e6, lo, hi, (tHi + tLo) / 2]); hi = -9; lo = 9; tHi = -9; tLo = 9; }
      if (t > T0 + (volts < 7.5 ? 0 : 2.5e-4)) { sI += i; sT += it; sV += vm; sS += vs; sQ += on ? i : 0; m++; }
    }
  }
  return { view, duty: target, want, coil: sI / m, peltier: sT / m, vm: sV / m, sense: sS / m, supply: sQ / m + 1 / volts, peak, trips, resets };
}

/** Switching on. th: how many volts the switch needs before it conducts. */
export function switchOn({ volts = 9, th = .9 }) {
  const dt = 2e-6, view = [], C24 = 22e-9, C25 = 470e-9, CM = 106e-6; let g = volts * .036, vm = 0, peak = 0, at = null; // g: gate below supply
  for (let t = -5e-3; t < 40e-3; t += dt) {
    const on = t >= 0, ig = (on ? (volts - g) / 1e5 : 0) - g / 1e5, ov = g - th, vds = volts - vm; let id = 0;
    if (ov > 0) { const k = 15; id = vds < ov ? k * (ov - vds / 2) * vds : k / 2 * ov * ov; id = Math.min(id, vds / .43); }
    const dvm = id / CM, dg = (ig - C24 * dvm) / (C25 + C24); vm = Math.min(volts, vm + dvm * dt); g += dg * dt; peak = Math.max(peak, id); if (at === null && vm > .9 * volts) at = t;
    if (Math.round((t + 5e-3) / dt) % 50 === 0) view.push([t * 1e3, vm, g, id]);
  }
  return { view, peak, ms: at === null ? null : at * 1e3, gate: g };
}

/** The dial. f: 0 to 1 round its track. */
export function dial(f) {
  const a = 1 / (1e4 * (1 - f) + 1), b = 1 / (1e4 * f + 1), w = 3.3 * a / (a + b + 1 / 133e3), pin = w * 100 / 133;
  return { wiper: w, pin, set: 15 + 6 * lim((pin / (330 / 133) - .03) / .94, 0, 1) };
}
