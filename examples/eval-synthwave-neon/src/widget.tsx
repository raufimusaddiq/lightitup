// Apollo '84 — Synthwave 80s Modified Ancient Greek Bust
// Cardless floating native wgpu 3D desktop sculpture with live OS telemetry & media controls.

const W = 360;
const H = 460;

type PaletteMode = {
  id: string;
  label: string;
  keyHex: string;
  rimHex: string;
  coreHex: string;
  accentHex: string;
  sunTop: [number, number, number];
  sunMid: [number, number, number];
  sunBot: [number, number, number];
  keyRgb: [number, number, number];
  rimRgb: [number, number, number];
};

const PALETTES: PaletteMode[] = [
  {
    id: "outrun",
    label: "OUTRUN // 84",
    keyHex: "#ff1e9c",
    rimHex: "#00f0ff",
    coreHex: "#ff14c8",
    accentHex: "#00f5ff",
    sunTop: [1.0, 0.9, 0.18],
    sunMid: [1.0, 0.3, 0.14],
    sunBot: [0.95, 0.04, 0.56],
    keyRgb: [1.0, 0.12, 0.62],
    rimRgb: [0.0, 0.94, 1.0],
  },
  {
    id: "miami",
    label: "MIAMI // VICE",
    keyHex: "#ff5e2b",
    rimHex: "#00ffd0",
    coreHex: "#ff2a92",
    accentHex: "#ff79c6",
    sunTop: [1.0, 0.94, 0.35],
    sunMid: [1.0, 0.42, 0.18],
    sunBot: [0.98, 0.1, 0.5],
    keyRgb: [1.0, 0.38, 0.18],
    rimRgb: [0.0, 1.0, 0.82],
  },
  {
    id: "hyper",
    label: "HYPER // ION",
    keyHex: "#a824ff",
    rimHex: "#00e5ff",
    coreHex: "#ff1f7a",
    accentHex: "#ff4fd8",
    sunTop: [1.0, 0.58, 0.92],
    sunMid: [0.82, 0.12, 0.96],
    sunBot: [0.22, 0.06, 0.95],
    keyRgb: [0.68, 0.14, 1.0],
    rimRgb: [0.0, 0.9, 1.0],
  },
];

// ---------------------------------------------------------------------------
// Math & Mesh Utilities
// ---------------------------------------------------------------------------
function clamp(x: number, lo: number, hi: number): number {
  return x < lo ? lo : x > hi ? hi : x;
}

function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

function smoothstep(e0: number, e1: number, x: number): number {
  const t = clamp((x - e0) / (e1 - e0), 0, 1);
  return t * t * (3 - 2 * t);
}

function gauss(x: number, mu: number, sigma: number): number {
  const d = (x - mu) / sigma;
  return Math.exp(-0.5 * d * d);
}

interface BuiltGeo {
  positions: number[];
  uvs: number[];
  indices: number[];
}

function mergeGeos(list: BuiltGeo[]): BuiltGeo {
  const positions: number[] = [];
  const uvs: number[] = [];
  const indices: number[] = [];
  let base = 0;
  for (let k = 0; k < list.length; k++) {
    const g = list[k];
    for (let i = 0; i < g.positions.length; i++) positions.push(g.positions[i]);
    for (let i = 0; i < g.uvs.length; i++) uvs.push(g.uvs[i]);
    for (let i = 0; i < g.indices.length; i++) indices.push(g.indices[i] + base);
    base += g.positions.length / 3;
  }
  return { positions, uvs, indices };
}

// ---------------------------------------------------------------------------
// Sculpted Classical Greek Bust Geometry (Continuous Jaw-to-Neck, Crisp Face)
// ---------------------------------------------------------------------------
function cutPlaneY(x: number, z: number): number {
  return 0.25 + 0.11 * x - 0.035 * z;
}

const _pt = [0, 0, 0];

// Continuous cylindrical-spherical classical Greek head + neck sculpture.
// phi in [-PI, PI] (0 = +Z front), s in [0, 1] (0 = lower neck base, 1 = top of crown).
function evalHeadPoint(phi: number, s: number): void {
  const sinP = Math.sin(phi);
  const cosP = Math.cos(phi);
  const ap = Math.abs(phi);

  // Smooth monotonic vertical coordinate from neck base (-0.76) to crown top (+0.58)
  const yMin = -0.76;
  const yMax = 0.58;
  // Extra vertical resolution across the face (y in [-0.42, +0.26])
  let y: number;
  if (s < 0.24) {
    y = lerp(yMin, -0.40, s / 0.24);
  } else if (s < 0.78) {
    y = lerp(-0.40, 0.28, (s - 0.24) / 0.54);
  } else {
    const tc = (s - 0.78) / 0.22;
    y = lerp(0.28, yMax, Math.sin(tc * Math.PI * 0.5));
  }

  // 1. Neck baseline profile (exists smoothly everywhere below jaw)
  const tNeck = clamp((y - yMin) / (-0.28 - yMin), 0, 1);
  const neckFlare = Math.pow(1 - tNeck, 2.2) * 0.11;
  let neckRx = 0.195 + neckFlare;
  let neckRz = 0.205 + neckFlare * 0.65;
  const neckZShift = -0.075 + tNeck * 0.015;

  // Sternocleidomastoid V-muscles & throat on neck
  const scmPhi = 0.48 + (1 - tNeck) * 0.42;
  const scm = 0.022 * gauss(ap, scmPhi, 0.24) * smoothstep(0.05, 0.45, tNeck) * smoothstep(1.0, 0.65, tNeck);
  const larynx = 0.014 * gauss(ap, 0, 0.22) * gauss(y, -0.52, 0.065);
  neckRx += scm;
  neckRz += scm * 0.5 + larynx;

  // 2. Cranium & Jaw ovoid profile (smoothly blended into neck — ZERO bobblehead pinch!)
  // Jaw underside curves upward toward the ears: lower at front chin (-0.39), higher at jaw corner (-0.26), back skull (-0.24)
  const jawBottomY = -0.395 + 0.135 * smoothstep(0.25, 1.35, ap) + 0.03 * smoothstep(1.5, Math.PI, ap);
  // Smooth blend weight: 0 = pure neck, 1 = full head
  const headBlend = smoothstep(jawBottomY - 0.065, jawBottomY + 0.055, y);

  // Normalized head vertical coordinate u in [0, 1] from chin (-0.40) to crown (+0.58)
  const uHead = clamp((y - (-0.42)) / (yMax - (-0.42)), 0, 1);
  // Crown dome closes smoothly ONLY at top (uHead -> 1); bottom stays full-width into jawline!
  const domeTop = Math.cos(Math.pow(clamp((uHead - 0.52) / 0.48, 0, 1), 1.45) * Math.PI * 0.5);
  const chinRound = Math.sqrt(clamp(1.0 - Math.pow(clamp((0.28 - uHead) / 0.34, 0, 1), 2.1), 0.16, 1.0));

  let headRx = 0.365 * domeTop * chinRound;
  let headRz = 0.425 * domeTop * chinRound;

  // Taper lower face into classic noble Hellenistic oval jaw
  const lowerFace = smoothstep(0.55, 0.08, uHead);
  headRx *= 1.0 - 0.24 * lowerFace * (0.35 + 0.65 * smoothstep(1.15, 0.0, ap));

  // Crisp classical jawline / gonion corner
  headRx += 0.038 * gauss(y, -0.23, 0.075) * gauss(ap, 1.12, 0.32);
  // Slightly recessed temples
  headRx -= 0.022 * gauss(y, 0.14, 0.10) * gauss(ap, 1.08, 0.25);
  // Fuller occiput (back of classical skull)
  headRz += 0.055 * smoothstep(1.3, 2.35, ap) * gauss(uHead, 0.60, 0.24);

  const headZShift = -0.02 + 0.045 * smoothstep(0.5, 0.05, uHead);

  // Blend neck and head cleanly
  let rx = lerp(neckRx, Math.max(neckRx * 0.96, headRx), headBlend);
  let rz = lerp(neckRz, Math.max(neckRz * 0.96, headRz), headBlend);
  const zShift = lerp(neckZShift, headZShift, headBlend);

  // 3. Bold, Crisp Classical Greek Facial Anatomy (on front hemisphere above jawBottomY)
  const frontMask = smoothstep(1.58, 0.85, ap) * smoothstep(jawBottomY - 0.02, jawBottomY + 0.06, y);
  if (frontMask > 0) {
    let dFwd = 0;
    let dRad = 0;

    // A. Noble Forehead & Straight Classical Brow Ridge (supraorbital arch)
    const browY = 0.155 - 0.018 * ap * ap;
    dFwd += 0.046 * gauss(y, browY, 0.036) * smoothstep(0.95, 0.12, ap);
    dFwd += 0.024 * gauss(y, 0.155, 0.042) * gauss(ap, 0, 0.16);

    // B. Deep Classical Orbital Eye Sockets + Carved Eyelids
    const eyeY = 0.074;
    const eyePhi = 0.34;
    dFwd += -0.064 * gauss(y, eyeY, 0.048) * gauss(ap, eyePhi, 0.21);
    dFwd += 0.028 * gauss(y, eyeY - 0.004, 0.024) * gauss(ap, eyePhi, 0.105);
    dFwd += 0.018 * gauss(y, eyeY + 0.024, 0.013) * gauss(ap, eyePhi, 0.135);
    dFwd += 0.012 * gauss(y, eyeY - 0.026, 0.014) * gauss(ap, eyePhi, 0.125);

    // C. Iconic Straight Classical Greek Nose (crisp straight dorsal ridge from brow to tip!)
    const noseSpan = smoothstep(0.195, 0.13, y) * smoothstep(-0.145, -0.09, y);
    const noseSlope = clamp((0.17 - y) / 0.27, 0, 1);
    const noseSigma = 0.062 + 0.026 * noseSlope;
    dFwd += (0.056 + 0.132 * noseSlope) * noseSpan * gauss(ap, 0, noseSigma);
    // Crisp nasal tip + sharp underside shadow (columella/septum)
    dFwd += 0.042 * gauss(y, -0.10, 0.022) * gauss(ap, 0, 0.076);
    dFwd += -0.048 * gauss(y, -0.142, 0.017) * gauss(ap, 0, 0.125);
    // Sculpted nostrils (alae) + crisp nostril recesses
    dFwd += 0.036 * gauss(y, -0.108, 0.021) * gauss(ap, 0.132, 0.045);
    dFwd += -0.022 * gauss(y, -0.128, 0.012) * gauss(ap, 0.098, 0.030);

    // D. High Classical Cheekbones (Zygoma) + Noble Hollows
    dRad += 0.046 * gauss(y, -0.022, 0.066) * gauss(ap, 0.65, 0.24);
    dRad += -0.026 * gauss(y, -0.175, 0.066) * gauss(ap, 0.74, 0.24);
    dFwd += 0.016 * gauss(y, -0.115, 0.052) * gauss(ap, 0.34, 0.15);

    // E. Philtrum, Serene Aristocratic Hellenistic Lips, Mentolabial Crease & Noble Greek Chin
    dFwd += -0.013 * gauss(y, -0.165, 0.022) * gauss(ap, 0, 0.038);
    const lipSpan = smoothstep(0.38, 0.09, ap);
    const cupidBow = -0.008 * gauss(ap, 0, 0.042) + 0.012 * gauss(ap, 0.085, 0.06);
    // Serene wide upper lip vermilion ridge
    dFwd += (0.034 + cupidBow) * gauss(y, -0.206, 0.016) * lipSpan;
    // Crisp calm horizontal lip parting line
    dFwd += -0.030 * gauss(y, -0.232, 0.0085) * smoothstep(0.35, 0.04, ap);
    // Balanced sculpted lower lip
    dFwd += 0.036 * gauss(y, -0.258, 0.019) * smoothstep(0.32, 0.06, ap);
    // Subtle recessed mouth corners
    dFwd += -0.018 * gauss(y, -0.232, 0.018) * gauss(ap, 0.31, 0.055);
    // Crisp mentolabial sulcus (shadow under lower lip)
    dFwd += -0.032 * gauss(y, -0.304, 0.021) * smoothstep(0.38, 0.05, ap);
    // Noble classical Greek chin
    dFwd += 0.068 * gauss(y, -0.360, 0.042) * smoothstep(0.42, 0.0, ap);

    rx += dRad * frontMask;
    rz += (dFwd + dRad * 0.55) * frontMask;
  }

  // 4. Sculpted Classical Hair Cap Mass (above hairline, thicker at sides/back)
  const hairLineY = 0.23 - 0.13 * smoothstep(0.48, 1.5, ap) - 0.28 * smoothstep(1.55, 2.5, ap);
  const hairMask = smoothstep(hairLineY - 0.05, hairLineY + 0.05, y) * smoothstep(yMax + 0.02, yMax - 0.04, y);
  if (hairMask > 0) {
    const wave = 0.018 * Math.sin(phi * 10.0 + y * 15.0) + 0.012 * Math.cos(phi * 6.0 - y * 16.0);
    const bulk = (0.046 + wave) * hairMask;
    rx += bulk;
    rz += bulk;
  }

  // 5. Classical Ears tucked beside temples
  rx += 0.032 * gauss(y, -0.035, 0.072) * gauss(ap, 1.52, 0.11) * headBlend;

  _pt[0] = rx * sinP;
  _pt[1] = y;
  _pt[2] = zShift + rz * cosP;
}

function buildSlicedGreekHead(): { lowerHead: BuiltGeo; lowerCap: BuiltGeo; upperCrown: BuiltGeo; upperCap: BuiltGeo } {
  const nLon = 60;
  const nLowerRows = 38;
  const nUpperRows = 14;

  const sCuts = new Array<number>(nLon + 1);
  for (let i = 0; i <= nLon; i++) {
    const phi = -Math.PI + (i / nLon) * Math.PI * 2;
    let lo = 0.35;
    let hi = 0.95;
    for (let it = 0; it < 9; it++) {
      const mid = 0.5 * (lo + hi);
      evalHeadPoint(phi, mid);
      if (_pt[1] < cutPlaneY(_pt[0], _pt[2])) lo = mid;
      else hi = mid;
    }
    sCuts[i] = 0.5 * (lo + hi);
  }

  function buildHalf(isUpper: boolean): { shell: BuiltGeo; cap: BuiltGeo } {
    const rows = isUpper ? nUpperRows : nLowerRows;
    const positions: number[] = [];
    const uvs: number[] = [];
    const indices: number[] = [];

    for (let j = 0; j <= rows; j++) {
      const v = j / rows;
      for (let i = 0; i <= nLon; i++) {
        const u = i / nLon;
        const phi = -Math.PI + u * Math.PI * 2;
        const sc = sCuts[i];
        const s = isUpper ? sc + v * (0.998 - sc) : v * sc;
        evalHeadPoint(phi, s);
        positions.push(_pt[0], _pt[1], _pt[2]);
        uvs.push(u, isUpper ? 0.5 + 0.5 * v : 0.5 * v);
      }
    }

    const stride = nLon + 1;
    for (let j = 0; j < rows; j++) {
      for (let i = 0; i < nLon; i++) {
        const p00 = j * stride + i;
        const p10 = p00 + 1;
        const p01 = p00 + stride;
        const p11 = p01 + 1;
        indices.push(p00, p10, p11, p00, p11, p01);
      }
    }

    // Separate flat marble cross-section cap (kept separate so native smooth normals stay razor-crisp on the cut!)
    const capPos: number[] = [];
    const capUv: number[] = [];
    const capIdx: number[] = [];
    let cx = 0, cy = 0, cz = 0;
    const rx = new Array<number>(nLon);
    const ry = new Array<number>(nLon);
    const rz = new Array<number>(nLon);
    for (let i = 0; i < nLon; i++) {
      const phi = -Math.PI + (i / nLon) * Math.PI * 2;
      evalHeadPoint(phi, sCuts[i]);
      rx[i] = _pt[0]; ry[i] = _pt[1]; rz[i] = _pt[2];
      cx += _pt[0]; cy += _pt[1]; cz += _pt[2];
    }
    cx /= nLon; cy /= nLon; cz /= nLon;

    capPos.push(cx, cy, cz);
    capUv.push(0.5, 0.5);
    for (let i = 0; i < nLon; i++) {
      capPos.push(rx[i], ry[i], rz[i]);
      capUv.push(0.5 + rx[i] * 1.1, 0.5 + rz[i] * 1.1);
    }
    for (let i = 0; i < nLon; i++) {
      const a = 1 + i;
      const b = 1 + ((i + 1) % nLon);
      if (!isUpper) capIdx.push(0, b, a);
      else capIdx.push(0, a, b);
    }

    return {
      shell: { positions, uvs, indices },
      cap: { positions: capPos, uvs: capUv, indices: capIdx },
    };
  }

  const lower = buildHalf(false);
  const upper = buildHalf(true);
  return {
    lowerHead: lower.shell,
    lowerCap: lower.cap,
    upperCrown: upper.shell,
    upperCap: upper.cap,
  };
}

function buildClassicalShoulders(): BuiltGeo {
  const nLon = 42;
  const nRows = 16;
  const positions: number[] = [];
  const uvs: number[] = [];
  const indices: number[] = [];

  for (let j = 0; j <= nRows; j++) {
    const v = j / nRows;
    for (let i = 0; i <= nLon; i++) {
      const u = i / nLon;
      const phi = -Math.PI + u * Math.PI * 2;
      const sinP = Math.sin(phi);
      const cosP = Math.cos(phi);
      const ap = Math.abs(phi);

      const chestDrop = 0.16 * smoothstep(1.45, 0.0, ap) + 0.06 * smoothstep(2.0, Math.PI, ap);
      const yBot = -1.04 - chestDrop;
      const y = lerp(yBot, -0.60, v);

      const arch = Math.sin(v * Math.PI * 0.85 + 0.18);
      const neckTuck = smoothstep(0.68, 1.0, v);
      const basePinch = smoothstep(0.30, 0.0, v);

      // Tucks seamlessly into the lower neck cylinder at v -> 1 with zero crease
      let rx = lerp(0.25 + 0.45 * arch * (1 - 0.46 * basePinch), 0.18, neckTuck);
      let rz = lerp(0.22 + 0.18 * arch * (1 - 0.38 * basePinch), 0.18, neckTuck);

      // Sculpted collarbones, sternum notch & bold classical chlamys/toga drapery ridges
      const clavicle = 0.026 * gauss(v, 0.64, 0.085) * gauss(ap, 0.72, 0.36);
      const notch = -0.028 * gauss(v, 0.68, 0.095) * gauss(ap, 0, 0.22);
      const sashMask = smoothstep(0.10, 0.44, v) * smoothstep(0.84, 0.54, v) * smoothstep(2.0, 0.1, ap);
      const diag = sinP * 0.9 - (v - 0.44) * 1.45;
      const sashRidge = 0.042 * gauss(diag, -0.12, 0.22) * sashMask;
      const sashFold2 = 0.028 * gauss(diag, 0.22, 0.16) * sashMask;
      const drapeFold = 0.018 * Math.sin(diag * 14.0) * sashMask;

      rx += clavicle + (sashRidge + sashFold2 + drapeFold) * 0.45;
      rz += clavicle * 0.5 + notch + sashRidge + sashFold2 + drapeFold;

      positions.push(rx * sinP, y, -0.065 + rz * cosP);
      uvs.push(u, v);
    }
  }

  const stride = nLon + 1;
  for (let j = 0; j < nRows; j++) {
    for (let i = 0; i < nLon; i++) {
      const p00 = j * stride + i;
      const p10 = p00 + 1;
      const p01 = p00 + stride;
      const p11 = p01 + 1;
      indices.push(p00, p10, p11, p00, p11, p01);
    }
  }
  return { positions, uvs, indices };
}

function buildHairCurl(
  pts: [number, number, number][],
  radii: number[],
  radialSegs = 7,
  flutePhase = 0
): BuiltGeo {
  const nSeg = pts.length;
  const positions: number[] = [];
  const uvs: number[] = [];
  const indices: number[] = [];

  for (let j = 0; j < nSeg; j++) {
    const p = pts[j];
    const pPrev = pts[j > 0 ? j - 1 : 0];
    const pNext = pts[j < nSeg - 1 ? j + 1 : nSeg - 1];
    let tx = pNext[0] - pPrev[0];
    let ty = pNext[1] - pPrev[1];
    let tz = pNext[2] - pPrev[2];
    const tLen = Math.hypot(tx, ty, tz) || 1;
    tx /= tLen; ty /= tLen; tz /= tLen;

    const refX = Math.abs(ty) > 0.9 ? 1 : 0;
    const refY = Math.abs(ty) > 0.9 ? 0 : 1;
    let nx = refY * tz;
    let ny = -refX * tz;
    let nz = refX * ty - refY * tx;
    const nLen = Math.hypot(nx, ny, nz) || 1;
    nx /= nLen; ny /= nLen; nz /= nLen;

    const bx = ty * nz - tz * ny;
    const by = tz * nx - tx * nz;
    const bz = tx * ny - ty * nx;

    const v = j / (nSeg - 1);
    const rBase = radii[j];

    for (let i = 0; i <= radialSegs; i++) {
      const u = i / radialSegs;
      const a = u * Math.PI * 2;
      const r = rBase * (1.0 + 0.14 * Math.cos(3.0 * a + v * 4.5 + flutePhase));
      const ca = Math.cos(a);
      const sa = Math.sin(a);
      positions.push(
        p[0] + r * (ca * nx + sa * bx),
        p[1] + r * (ca * ny + sa * by),
        p[2] + r * (ca * nz + sa * bz)
      );
      uvs.push(u, v);
    }
  }

  const stride = radialSegs + 1;
  for (let j = 0; j < nSeg - 1; j++) {
    for (let i = 0; i < radialSegs; i++) {
      const p00 = j * stride + i;
      const p10 = p00 + 1;
      const p01 = p00 + stride;
      const p11 = p01 + 1;
      // Outward-facing CCW winding: (dP/da) x (dP/dv) = (+b) x (+t) = +n (outward!)
      indices.push(p00, p10, p11, p00, p11, p01);
    }
  }
  return { positions, uvs, indices };
}

function buildHellenisticCurls(): { lowerCurls: BuiltGeo; upperCurls: BuiltGeo } {
  const upperList: BuiltGeo[] = [];
  const lowerList: BuiltGeo[] = [];

  // Tight, sculptural Hellenistic locks hugging the upper dome (Apollo Belvedere / David silhouette)
  const nCrown = 18;
  for (let k = 0; k < nCrown; k++) {
    const phi0 = -Math.PI + (k / nCrown) * Math.PI * 2 + 0.12;
    const isFront = Math.abs(phi0) < 1.25;
    const pts: [number, number, number][] = [];
    const rads: number[] = [];
    const steps = 7;
    const sweepDir = phi0 >= 0 ? 1 : -1;

    for (let s = 0; s < steps; s++) {
      const t = s / (steps - 1);
      const phi = phi0 + sweepDir * t * (isFront ? 0.32 : 0.22) + 0.08 * Math.sin(t * Math.PI * 2 + k);
      const lat = 1.28 - t * (isFront ? 0.56 : 0.72);
      const cLat = Math.cos(lat);
      const swell = 0.036 * Math.sin(t * Math.PI);
      const x = (0.375 * cLat + swell) * Math.sin(phi);
      const z = -0.02 + (0.42 * cLat + swell) * Math.cos(phi);
      const y = 0.11 + 0.47 * Math.sin(lat);
      pts.push([x, Math.max(y, cutPlaneY(x, z) + 0.02), z]);
      rads.push(0.068 * Math.sin(t * Math.PI * 0.85 + 0.18));
    }
    upperList.push(buildHairCurl(pts, rads, 7, k * 0.8));
  }

  // Sculpted classical swept central forelocks framing the crown
  for (const side of [-1, 1]) {
    const pts: [number, number, number][] = [];
    const rads: number[] = [];
    for (let s = 0; s < 7; s++) {
      const t = s / 6;
      const x = side * (0.035 + 0.21 * t + 0.03 * Math.sin(t * Math.PI));
      const y = 0.36 + 0.14 * Math.sin(t * Math.PI * 0.9) - 0.03 * t;
      const z = 0.36 - 0.11 * t + 0.03 * Math.sin(t * Math.PI);
      pts.push([x, Math.max(y, cutPlaneY(x, z) + 0.025), z]);
      rads.push(0.068 * Math.sin(t * Math.PI * 0.86 + 0.16));
    }
    upperList.push(buildHairCurl(pts, rads, 7, side * 1.2));
  }

  // Thick classical curls framing ears, temples, and nape — curving softly inward at the tips
  const sideAngles = [-1.26, -1.52, -1.82, -2.14, -2.48, -2.82, 1.26, 1.52, 1.82, 2.14, 2.48, 2.82];
  for (let idx = 0; idx < sideAngles.length; idx++) {
    const phi0 = sideAngles[idx];
    const pts: [number, number, number][] = [];
    const rads: number[] = [];
    const isSide = Math.abs(phi0) < 1.9;
    const yTop = cutPlaneY(0.35 * Math.sin(phi0), 0.38 * Math.cos(phi0)) - 0.02;
    const yBot = isSide ? -0.28 : -0.40;
    for (let s = 0; s < 7; s++) {
      const t = s / 6;
      const phi = phi0 + 0.10 * Math.sin(t * Math.PI * 1.5 + idx);
      const y = lerp(yTop, yBot, t);
      // Tuck tips gently inward toward the skull/nape so curls look carved in marble, never spiky
      const tuck = 0.045 * Math.sin(t * Math.PI) - 0.095 * t * t;
      pts.push([
        (0.365 + tuck) * Math.sin(phi),
        y,
        -0.035 + (0.395 + tuck) * Math.cos(phi),
      ]);
      rads.push(0.064 * Math.sin(t * Math.PI * 0.82 + 0.22));
    }
    lowerList.push(buildHairCurl(pts, rads, 7, idx * 1.0));
  }

  return {
    lowerCurls: mergeGeos(lowerList),
    upperCurls: mergeGeos(upperList),
  };
}

function buildCyberVisor(): { lens: BuiltGeo; frame: BuiltGeo } {
  const nU = 30;
  const nV = 6;
  const phiMax = 1.28;

  function visorPoint(u: number, v: number, rOff: number): [number, number, number] {
    const phi = -phiMax + u * 2 * phiMax;
    const ap = Math.abs(phi);
    // Sleek 80s wrap-around shield perched over eyes, cleanly revealing sculpted nose tip & lips
    const topY = 0.155 - 0.012 * Math.cos(phi * 2.2) - 0.016 * smoothstep(0.7, 1.28, ap);
    const noseNotch = 0.056 * gauss(ap, 0, 0.17);
    const botY = -0.012 + noseNotch + 0.042 * smoothstep(0.72, 1.28, ap);
    const y = lerp(botY, topY, v);
    const rx = 0.404 + rOff;
    const rz = 0.466 + rOff + 0.022 * gauss(ap, 0, 0.30);
    return [rx * Math.sin(phi), y, 0.02 + rz * Math.cos(phi)];
  }

  const lPos: number[] = [];
  const lUv: number[] = [];
  const lIdx: number[] = [];
  for (let j = 0; j <= nV; j++) {
    const v = j / nV;
    for (let i = 0; i <= nU; i++) {
      const u = i / nU;
      const p = visorPoint(u, v, 0);
      lPos.push(p[0], p[1], p[2]);
      lUv.push(u, v);
    }
  }
  const stride = nU + 1;
  for (let j = 0; j < nV; j++) {
    for (let i = 0; i < nU; i++) {
      const p00 = j * stride + i;
      const p10 = p00 + 1;
      const p01 = p00 + stride;
      const p11 = p01 + 1;
      lIdx.push(p00, p10, p11, p00, p11, p01);
    }
  }

  const topPts: [number, number, number][] = [];
  const botPts: [number, number, number][] = [];
  const rimR: number[] = [];
  for (let i = 0; i <= 22; i++) {
    const u = i / 22;
    topPts.push(visorPoint(u, 1.0, 0.008));
    botPts.push(visorPoint(u, 0.0, 0.008));
    rimR.push(0.011);
  }

  return {
    lens: { positions: lPos, uvs: lUv, indices: lIdx },
    frame: mergeGeos([buildHairCurl(topPts, rimR, 6, 0), buildHairCurl(botPts, rimR, 6, 1.5)]),
  };
}

function buildFlutedPedestal(): BuiltGeo {
  const nLon = 38;
  const nRows = 10;
  const positions: number[] = [];
  const uvs: number[] = [];
  const indices: number[] = [];

  for (let j = 0; j <= nRows; j++) {
    const v = j / nRows;
    const y = -1.36 + v * 0.34;
    let r = 0.255;
    if (v < 0.16) r = 0.34 - 0.04 * (v / 0.16);
    else if (v < 0.28) r = 0.285 - 0.03 * ((v - 0.16) / 0.12);
    else if (v > 0.82) r = 0.255 + 0.065 * ((v - 0.82) / 0.18);

    const fluteAmp = v > 0.24 && v < 0.82 ? 0.016 : 0.0;
    for (let i = 0; i <= nLon; i++) {
      const u = i / nLon;
      const phi = -Math.PI + u * Math.PI * 2;
      const rad = r - fluteAmp * Math.abs(Math.sin(phi * 8.0));
      positions.push(rad * Math.sin(phi), y, -0.065 + rad * Math.cos(phi));
      uvs.push(u, v);
    }
  }
  const stride = nLon + 1;
  for (let j = 0; j < nRows; j++) {
    for (let i = 0; i < nLon; i++) {
      const p00 = j * stride + i;
      const p10 = p00 + 1;
      const p01 = p00 + stride;
      const p11 = p01 + 1;
      indices.push(p00, p10, p11, p00, p11, p01);
    }
  }
  return { positions, uvs, indices };
}

function buildLaurelLeaf(): BuiltGeo {
  const positions = [
    0.0, 0.0, 0.0,
    -0.036, 0.048, 0.010,
    0.036, 0.048, 0.010,
    0.0, 0.058, 0.020,
    -0.024, 0.108, 0.006,
    0.024, 0.108, 0.006,
    0.0, 0.152, -0.005,
  ];
  const indices = [
    0, 2, 3,  0, 3, 1,
    1, 3, 4,  3, 2, 5,
    3, 5, 6,  3, 6, 4,
    0, 3, 2,  0, 1, 3,
    1, 4, 3,  3, 5, 2,
    3, 6, 5,  3, 4, 6,
  ];
  const uvs = [0.5, 0, 0, 0.35, 1, 0.35, 0.5, 0.4, 0.15, 0.75, 0.85, 0.75, 0.5, 1];
  return { positions, uvs, indices };
}

// Cache heavy procedural geometry once at module load
const BUST_CACHE = (() => {
  const { lowerHead, lowerCap, upperCrown, upperCap } = buildSlicedGreekHead();
  const { lowerCurls, upperCurls } = buildHellenisticCurls();
  const shoulders = buildClassicalShoulders();
  const pedestal = buildFlutedPedestal();
  const visor = buildCyberVisor();
  const laurelLeaf = buildLaurelLeaf();

  const lowerStatue = mergeGeos([lowerHead, lowerCurls, shoulders, pedestal]);
  const upperStatue = mergeGeos([upperCrown, upperCurls]);

  // Golden Olympic laurel leaves nestled tightly into the crown marble curls
  const laurelTransforms: Array<{ position: [number, number, number]; rotation: [number, number, number]; scale: number }> = [];
  for (const side of [-1, 1]) {
    for (let k = 0; k < 6; k++) {
      const t = k / 5;
      const phi = side * (0.26 + t * 1.34);
      const y = 0.34 + 0.075 * Math.sin(t * Math.PI) + 0.025 * side * (1 - t);
      const rx = 0.388;
      const rz = 0.422;
      laurelTransforms.push({
        position: [rx * Math.sin(phi), y, -0.02 + rz * Math.cos(phi)],
        rotation: [0.28 - 0.16 * t, phi + side * 0.24, -side * (0.56 - 0.15 * t)],
        scale: 0.98 - 0.15 * Math.abs(t - 0.45),
      });
    }
  }

  return { lowerStatue, lowerCap, upperStatue, upperCap, visor, laurelLeaf, laurelTransforms };
})();

// ---------------------------------------------------------------------------
// WGSL Shaders (Moody Synthwave IBL, Smooth Carrara Marble, Outrun Sun, Visor, Neon Grid)
// ---------------------------------------------------------------------------
const SKY_IBL_WGSL = `
fn sky(dir: vec3f) -> vec3f {
  let d = normalize(dir);
  let y = d.y;
  let deep = vec3f(0.018, 0.008, 0.06);
  let violet = vec3f(0.11, 0.025, 0.24);
  let magenta = vec3f(1.8, 0.08, 0.85);
  let cyan = vec3f(0.04, 1.55, 1.95);
  let gold = vec3f(1.8, 0.65, 0.14);

  let horizon = exp(-abs(y) * 5.8);
  let leftBand = smoothstep(-0.15, -0.88, d.x) * horizon;
  let rightBand = smoothstep(0.15, 0.88, d.x) * horizon;
  let sunGlow = pow(max(0.0, dot(d, normalize(vec3f(0.0, 0.18, -1.0)))), 10.0);
  let topSpec = pow(max(0.0, dot(d, normalize(vec3f(0.12, 0.62, 0.78)))), 18.0);

  var col = mix(deep, violet, smoothstep(-0.4, 0.35, y));
  col += magenta * leftBand * 0.85;
  col += cyan * rightBand * 0.85;
  col += gold * sunGlow * 1.25;
  col += vec3f(0.85, 0.65, 1.0) * topSpec * 1.4;
  return col;
}
`;

// Smooth Honed Classical Carrara Marble + Subtle Neon Cyber-Cut Glow & Holographic Circuit Trace
const MARBLE_CYBER_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let p = s.world_pos;
  let cpu = s.params[0].x;
  let beat = s.params[0].y;
  let keyCol = s.params[1].xyz;
  let rimCol = s.params[2].xyz;

  // Soft domain-warped Carrara marble veining (NO harsh screen-derivative normal artifacts!)
  let warp = fbm3(p * 2.2 + vec3f(1.1, 0.5, 1.9), 3);
  let wave = sin((p.x * 3.8 + p.y * 2.6 - p.z * 2.8) + warp * 3.4);
  let vein = pow(1.0 - abs(wave), 4.0);
  let softCloud = fbm3(p * 1.4, 2) * 0.5 + 0.5;

  // Slightly toned alabaster marble so dramatic magenta/cyan lighting carves rich shadows
  let marbleLight = srgb_to_linear(vec3f(0.80, 0.77, 0.86));
  let marbleVein = srgb_to_linear(vec3f(0.40, 0.35, 0.54));
  o.albedo = mix(marbleLight, marbleVein, clamp(vein * 0.34 + softCloud * 0.12, 0.0, 0.55));
  o.roughness = clamp(0.28 + vein * 0.14, 0.2, 0.48);
  o.metalness = 0.04;

  // Glowing cybernetic energy bleed right along the floating head-slice edge
  let cy = p.y - (0.29 + 0.11 * p.x - 0.035 * p.z);
  let cutGlow = exp(-abs(cy) * 26.0);

  // Subtle precision etched cyber-circuit glyph lines along right cheek/jaw & temple
  let gx = abs(fract(p.x * 8.5 + 0.18) - 0.5);
  let gy = abs(fract(p.y * 8.5 + 0.12) - 0.5);
  let trace = (1.0 - smoothstep(0.006, 0.018, min(gx, gy)))
    * smoothstep(0.18, 0.34, p.x)
    * smoothstep(-0.34, -0.06, p.y)
    * smoothstep(0.24, 0.02, p.y);
  let nodeDot = (1.0 - smoothstep(0.022, 0.048, length(vec2f(gx, gy))))
    * smoothstep(0.18, 0.34, p.x)
    * smoothstep(-0.34, -0.06, p.y)
    * smoothstep(0.24, 0.02, p.y);

  // Delicate travelling neon hologram scanline
  let scanPhase = fract(p.y * 0.45 - s.time * 0.2);
  let scanBand = exp(-abs(scanPhase - 0.5) * 48.0) * (0.18 + 0.35 * beat);

  // Crisp subtle Fresnel neon edge catch
  let ndv = clamp(dot(normalize(s.normal), normalize(s.view_dir)), 0.0, 1.0);
  let fres = pow(1.0 - ndv, 3.6);
  let neonMix = mix(keyCol, rimCol, smoothstep(-0.22, 0.22, p.x));

  var em = vec3f(0.0);
  em += mix(keyCol, rimCol, 0.45) * cutGlow * (0.65 + 0.55 * cpu + 0.35 * beat);
  em += rimCol * (trace * 0.85 + nodeDot * 1.45) * (0.75 + 0.45 * beat);
  em += neonMix * scanBand * 0.32;
  em += neonMix * fres * 0.11;
  o.emissive = em;
  return o;
}
`;

// 80s Outrun Sun Disc with Venetian-Blind Horizontal Scanline Slices + Deep Twilight Corona
const OUTRUN_SUN_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let uv = s.uv * 2.0 - vec2f(1.0, 1.0);
  let r = length(uv);
  if (r > 0.995) {
    o.alpha = 0.0;
    o.emissive = vec3f(0.0);
    return o;
  }

  let y = 1.0 - s.uv.y * 2.0;
  let t = clamp((y + 1.0) * 0.5, 0.0, 1.0);

  let cTop = s.params[0].xyz;
  let cMid = s.params[1].xyz;
  let cBot = s.params[2].xyz;
  let pulse = s.params[3].x;

  // Inner sun disc occupies r < 0.84; outer 0.84..0.995 is a moody dark-violet/magenta atmosphere aura
  let sunEdge = 1.0 - smoothstep(0.815, 0.845, r);
  let halo = exp(-max(0.0, r - 0.82) * 11.0) * (1.0 - smoothstep(0.92, 0.995, r));

  var grad = mix(cBot, cMid, smoothstep(0.08, 0.54, t));
  grad = mix(grad, cTop, smoothstep(0.50, 0.92, t));

  var sliceAlpha = 1.0;
  if (t < 0.52) {
    let bandPos = (0.52 - t) * 10.0;
    let fracBand = fract(bandPos - s.time * 0.07);
    let gapWidth = mix(0.10, 0.54, clamp((0.52 - t) / 0.52, 0.0, 1.0));
    sliceAlpha = smoothstep(gapWidth - 0.04, gapWidth + 0.04, fracBand);
  }

  let sunMask = sunEdge * sliceAlpha;
  let darkRim = halo * 0.52;
  o.albedo = srgb_to_linear(vec3f(0.08, 0.02, 0.16));
  o.roughness = 1.0;
  o.metalness = 0.0;
  o.alpha = clamp(sunMask + darkRim, 0.0, 0.98);
  o.emissive = srgb_to_linear(grad) * (1.45 + 0.3 * pulse) * sunMask
             + srgb_to_linear(cBot) * halo * 0.42;
  return o;
}
`;

// 80s Chrome Iridescent Cyber-Visor Shader
const VISOR_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let u = s.uv.x;
  let v = s.uv.y;
  let cpu = s.params[0].x;
  let peak = s.params[0].y;
  let keyCol = s.params[1].xyz;
  let rimCol = s.params[2].xyz;

  o.albedo = srgb_to_linear(vec3f(0.03, 0.02, 0.09));
  o.metalness = 0.96;
  o.roughness = 0.06;

  let horizon = exp(-abs(v - 0.46) * 20.0);
  let gridU = 1.0 - smoothstep(0.02, 0.08, abs(fract(u * 14.0 + s.time * 0.15) - 0.5));
  let gridV = 1.0 - smoothstep(0.02, 0.09, abs(fract(v * 5.0) - 0.5));
  let gridMask = max(gridU, gridV) * smoothstep(0.52, 0.08, v) * 0.65;

  let sweepPos = 0.5 + 0.42 * sin(s.time * 2.1);
  let sweep = exp(-abs(u - sweepPos) * 14.0) * exp(-abs(v - 0.50) * 22.0);

  let waveY = 0.5 + (0.14 + 0.18 * peak) * sin(u * 26.0 - s.time * 5.0) * sin(u * 3.14159);
  let eqTrace = exp(-abs(v - waveY) * 36.0) * (0.55 + 0.85 * peak + 0.3 * cpu);

  let topSpec = smoothstep(0.76, 0.96, v) * 0.38;

  var em = vec3f(0.0);
  em += mix(keyCol, rimCol, u) * horizon * 1.1;
  em += rimCol * gridMask * 0.6;
  em += keyCol * sweep * 2.2;
  em += rimCol * eqTrace * 1.65;
  em += vec3f(1.0, 0.72, 0.96) * topSpec * 0.45;
  o.emissive = em;
  return o;
}
`;

// Floating Circular Outrun Laser Grid Platform (Deep Midnight Base for Electric Neon Contrast)
const LASER_GRID_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let uv = s.uv * 2.0 - vec2f(1.0, 1.0);
  let r = length(uv);
  if (r > 0.99) {
    o.alpha = 0.0;
    o.emissive = vec3f(0.0);
    return o;
  }

  let keyCol = s.params[0].xyz;
  let rimCol = s.params[1].xyz;
  let speed = s.params[2].x;
  let beat = s.params[2].y;

  let gx = abs(fract(uv.x * 5.5 + 0.5) - 0.5);
  let gz = abs(fract(uv.y * 5.5 - s.time * speed) - 0.5);
  let lineX = 1.0 - smoothstep(0.015, 0.048, gx);
  let lineZ = 1.0 - smoothstep(0.015, 0.048, gz);
  let grid = max(lineX, lineZ);

  let outerRing = exp(-abs(r - 0.88) * 34.0);
  let innerRing = exp(-abs(r - 0.34) * 28.0);

  let radialFade = 1.0 - smoothstep(0.55, 0.98, r);
  let darkBase = (1.0 - smoothstep(0.72, 0.98, r)) * 0.82;

  let colMix = mix(keyCol, rimCol, smoothstep(-0.7, 0.7, uv.x));
  let glowStrength = grid * radialFade * 1.35 + outerRing * 1.85 + innerRing * (1.25 + 0.6 * beat);

  o.albedo = srgb_to_linear(vec3f(0.04, 0.015, 0.11));
  o.roughness = 0.22;
  o.metalness = 0.65;
  o.alpha = clamp(darkBase + glowStrength * 0.75, 0.0, 0.96);
  o.emissive = colMix * glowStrength * 1.35;
  return o;
}
`;

// ---------------------------------------------------------------------------
// Main Widget Component
// ---------------------------------------------------------------------------
export default function SynthwaveGreekWidget() {
  const time = useSource("system.time");
  const cpu = useSource("system.cpu");
  const mem = useSource("system.memory");
  const gpu = useSource("system.gpu");
  const vol = useSource("audio.volume");
  const fft = useSource("audio.fft");
  const media = useSource("media.now_playing");

  const playPause = useAction("play_pause");
  const nextTrack = useAction("next_track");
  const prevTrack = useAction("prev_track");
  const toggleMute = useAction("toggle_mute");
  const adjustVol = useAction("adjust_volume");

  const [paletteIdx, setPaletteIdx] = usePersistedState<number>("paletteIdx", 0);
  const [visorOn, setVisorOn] = usePersistedState<boolean>("visorOn", true);

  const pal = PALETTES[((paletteIdx % PALETTES.length) + PALETTES.length) % PALETTES.length];

  const nowMs = Number(time?.unixMs || Date.now());
  const tSec = (nowMs % 3600000) / 1000;

  const cpuPct = clamp(Number(cpu?.usage ?? 0), 0, 100);
  const memPct = clamp(Number(mem?.usagePercent ?? 0), 0, 100);
  const vramPct = clamp(Number(gpu?.vramPercent ?? 0), 0, 100);
  const volPct = clamp(Math.round(Number(vol?.volume ?? 0)), 0, 100);
  const isMuted = Boolean(vol?.muted);

  const rawBands = Array.isArray(fft?.bands) && fft.bands.length >= 12 ? fft.bands : [];
  const rawPeak = clamp(Number(fft?.peak ?? 0), 0, 1);
  const effectivePeak = rawPeak > 0.04 ? rawPeak : 0.25 + 0.16 * Math.sin(tSec * 2.4);

  const eqValues: number[] = [];
  for (let i = 0; i < 12; i++) {
    const live = Number(rawBands[i] ?? 0);
    const ambient = 0.22 + 0.24 * (0.5 + 0.5 * Math.sin(tSec * 2.6 + i * 0.65)) * (0.6 + 0.4 * (cpuPct / 100));
    eqValues.push(clamp(live > 0.04 ? live : ambient, 0.08, 1.0));
  }

  const timeHm = time?.timeHm || "20:84";
  const dateDisplay = time?.dateDisplay || "RETRO // 1984";
  const trackLabel =
    media?.active && media?.title
      ? `${media.title}${media.artist ? " — " + media.artist : ""}`
      : pal.label;
  const isPlaying = media?.active && media?.status === "playing";

  return (
    <div
      style={{
        width: W,
        height: H,
        display: "flex",
        flexDirection: "column",
        position: "relative",
        overflow: "hidden",
      }}
    >
      {/* Full-bleed Transparent Cardless Native 3D Sculpture */}
      <div
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          width: W,
          height: H,
          display: "flex",
        }}
        onClick={() => setPaletteIdx((p) => (p + 1) % PALETTES.length)}
        onWheel={(ev) => {
          const delta = Number(ev?.delta ?? 0);
          if (delta !== 0) adjustVol({ delta: delta > 0 ? 5 : -5 });
        }}
      >
        <canvas3d
          width={W}
          height={H}
          draw={(ctx) => {
            ctx.clear(null);
            ctx.camera([0.0, 0.04, 4.08], [0.0, -0.15, 0.0], { fov: 38 });
            ctx.toneMapping("aces");
            ctx.exposure(0.98);
            ctx.bloom({ threshold: 1.05, strength: 0.48, radius: 0.52 });
            ctx.environment({ wgsl: SKY_IBL_WGSL, intensity: 0.42, background: false });

            // Dramatic Chiaroscuro Synthwave Dual-Neon Studio Lighting Rig
            ctx.ambient("#1a0936", 0.16);
            ctx.light("directional", {
              position: [-3.4, 2.0, 2.1],
              target: [0, -0.1, 0],
              color: pal.keyHex,
              intensity: 2.15,
              castShadow: true,
              shadowRadius: 2.0,
            });
            ctx.light("directional", {
              position: [3.6, 1.4, 0.5],
              target: [0, -0.1, 0],
              color: pal.rimHex,
              intensity: 2.35,
              castShadow: true,
              shadowRadius: 2.0,
            });
            // Subtle warm sunset back-rim catching hair curls & shoulders
            ctx.light("point", {
              position: [0.0, 0.65, -1.85],
              color: "#ff8c24",
              intensity: 9.0,
              distance: 6.0,
            });
            // Glowing cybernetic core light inside the floating head-slice gap
            ctx.light("point", {
              position: [0.02, 0.36, 0.1],
              color: pal.coreHex,
              intensity: 2.8 + effectivePeak * 2.2,
              distance: 2.4,
            });
            // Cool violet bounce light from the neon grid below
            ctx.light("point", {
              position: [0.0, -1.25, 1.15],
              color: "#6b2eff",
              intensity: 3.2,
              distance: 4.0,
            });

            // 1. Outrun Retrowave Sliced Sun Disc Halo behind the Greek Head
            ctx.plane({
              key: "outrun_sun",
              position: [0.0, 0.24, -1.55],
              width: 2.75,
              height: 2.75,
              transparent: true,
              side: "double",
              wgsl: OUTRUN_SUN_WGSL,
              uniforms: [
                pal.sunTop[0], pal.sunTop[1], pal.sunTop[2], 0,
                pal.sunMid[0], pal.sunMid[1], pal.sunMid[2], 0,
                pal.sunBot[0], pal.sunBot[1], pal.sunBot[2], 0,
                effectivePeak, 0, 0, 0,
              ],
            });

            // 2. Twin Tilted Chrome-Neon Halo Rings cleanly framing the Sun & Bust behind the head
            const ringSway = Math.sin(tSec * 0.55) * 0.12;
            ctx.torus({
              key: "orbit_cyan",
              position: [0.0, 0.18, -0.92],
              rotation: [0.24 + ringSway * 0.4, 0.26 + ringSway, 0.22 + tSec * 0.14],
              radius: 1.24,
              tube: 0.013,
              segments: 96,
              color: "#c8f8ff",
              metalness: 0.94,
              roughness: 0.1,
              emissive: pal.rimHex,
              emissiveIntensity: 1.45 + effectivePeak * 0.45,
            });
            ctx.torus({
              key: "orbit_magenta",
              position: [0.0, 0.18, -1.04],
              rotation: [-0.26 - ringSway * 0.3, -0.22 - ringSway, -0.28 - tSec * 0.12],
              radius: 1.11,
              tube: 0.010,
              segments: 96,
              color: "#ffc8ec",
              metalness: 0.94,
              roughness: 0.12,
              emissive: pal.keyHex,
              emissiveIntensity: 1.35 + (cpuPct / 100) * 0.45,
            });

            // 3. Centerpiece Modified Ancient Greek Marble Bust (heroic 3/4 gaze!)
            const bustYaw = -0.26 + Math.sin(tSec * 0.45) * 0.09;
            const bustBob = Math.sin(tSec * 1.1) * 0.018;

            ctx.group({ position: [0.0, 0.02 + bustBob, 0.0], rotation: [0.03, bustYaw, 0.0] }, () => {
              const marbleUniforms = [
                cpuPct / 100, effectivePeak, 0, 0,
                pal.keyRgb[0], pal.keyRgb[1], pal.keyRgb[2], 0,
                pal.rimRgb[0], pal.rimRgb[1], pal.rimRgb[2], 0,
                0, 0, 0, 0,
              ];

              // Lower classical Greek face, curls, neck, draped shoulders & fluted Doric pedestal
              ctx.geometry(BUST_CACHE.lowerStatue, {
                key: "greek_bust_lower",
                color: "#d4cee2",
                roughness: 0.3,
                metalness: 0.04,
                castShadow: true,
                receiveShadow: true,
                wgsl: MARBLE_CYBER_WGSL,
                uniforms: marbleUniforms,
              });
              ctx.geometry(BUST_CACHE.lowerCap, {
                key: "greek_bust_lower_cap",
                color: "#2a164a",
                roughness: 0.25,
                metalness: 0.35,
                emissive: pal.coreHex,
                emissiveIntensity: 0.35,
                receiveShadow: true,
              });

              // Cybernetic Energy Core & Wireframe Holographic Lattice inside the Floating Head Slice!
              const coreLift = 0.055 + 0.018 * Math.sin(tSec * 1.8) + effectivePeak * 0.025;
              ctx.group({ position: [0.015, 0.305 + coreLift * 0.45, -0.01], rotation: [0.04, tSec * 0.9, -0.11] }, () => {
                ctx.octahedron({
                  key: "cyber_core",
                  radius: 0.115 + effectivePeak * 0.018,
                  color: "#ffffff",
                  metalness: 0.85,
                  roughness: 0.1,
                  emissive: pal.coreHex,
                  emissiveIntensity: 2.3 + effectivePeak * 0.9,
                });
                ctx.icosphere({
                  key: "cyber_core_wire",
                  radius: 0.175 + effectivePeak * 0.015,
                  segments: 1,
                  wireframe: true,
                  color: "#ffffff",
                  emissive: pal.rimHex,
                  emissiveIntensity: 1.9,
                });
                ctx.torus({
                  key: "core_ring_a",
                  rotation: [Math.PI / 2, 0, 0],
                  radius: 0.25,
                  tube: 0.010,
                  segments: 64,
                  color: "#ffffff",
                  emissive: pal.rimHex,
                  emissiveIntensity: 1.95,
                });
                ctx.torus({
                  key: "core_ring_b",
                  rotation: [Math.PI / 2 + 0.26, tSec * 0.7, 0.18],
                  radius: 0.31,
                  tube: 0.007,
                  segments: 64,
                  color: "#ffffff",
                  emissive: pal.keyHex,
                  emissiveIntensity: 1.75,
                });
              });

              // Tight, Dramatic Floating Sliced Curly Upper Crown + Golden-Chrome Laurel Wreath!
              ctx.group(
                {
                  position: [0.032, 0.105 + coreLift * 0.55, -0.015],
                  rotation: [0.025, 0.06 + Math.sin(tSec * 0.8) * 0.035, -0.055],
                },
                () => {
                  ctx.geometry(BUST_CACHE.upperStatue, {
                    key: "greek_bust_crown",
                    color: "#d4cee2",
                    roughness: 0.28,
                    metalness: 0.04,
                    castShadow: true,
                    receiveShadow: true,
                    wgsl: MARBLE_CYBER_WGSL,
                    uniforms: marbleUniforms,
                  });
                  ctx.geometry(BUST_CACHE.upperCap, {
                    key: "greek_bust_upper_cap",
                    color: "#2a164a",
                    roughness: 0.25,
                    metalness: 0.35,
                    emissive: pal.rimHex,
                    emissiveIntensity: 0.3,
                  });

                  // Golden-Chrome Olympic Laurel Wreath + Nestled Gold Diadem Band
                  ctx.torus({
                    key: "laurel_band",
                    position: [0, 0.37, -0.02],
                    rotation: [Math.PI / 2 + 0.07, 0, -0.05],
                    radius: 0.392,
                    tube: 0.0085,
                    segments: 64,
                    color: "#ffd65c",
                    metalness: 0.96,
                    roughness: 0.16,
                    emissive: "#ff9214",
                    emissiveIntensity: 0.35,
                  });
                  ctx.instances(BUST_CACHE.laurelLeaf, BUST_CACHE.laurelTransforms, {
                    key: "laurel_wreath",
                    color: "#ffd966",
                    metalness: 0.96,
                    roughness: 0.14,
                    emissive: "#ff9a1f",
                    emissiveIntensity: 0.42,
                    castShadow: true,
                  });
                }
              );

              // 80s Outrun Mirrored Chrome Cyber-Visor Shades (toggleable!)
              if (visorOn) {
                ctx.geometry(BUST_CACHE.visor.lens, {
                  key: "cyber_visor_lens",
                  color: "#0e0622",
                  metalness: 0.96,
                  roughness: 0.06,
                  side: "double",
                  wgsl: VISOR_WGSL,
                  uniforms: [
                    cpuPct / 100, effectivePeak, 0, 0,
                    pal.keyRgb[0], pal.keyRgb[1], pal.keyRgb[2], 0,
                    pal.rimRgb[0], pal.rimRgb[1], pal.rimRgb[2], 0,
                    0, 0, 0, 0,
                  ],
                });
                ctx.geometry(BUST_CACHE.visor.frame, {
                  key: "cyber_visor_frame",
                  color: "#e6fcff",
                  metalness: 0.95,
                  roughness: 0.1,
                  emissive: pal.rimHex,
                  emissiveIntensity: 1.5,
                });
              }

              // Glowing Neon Rim Collar around the Doric Pedestal Base
              ctx.torus({
                key: "pedestal_neon_ring",
                position: [0.0, -1.34, -0.065],
                rotation: [Math.PI / 2, 0, 0],
                radius: 0.36,
                tube: 0.012,
                segments: 64,
                color: "#ffffff",
                emissive: pal.rimHex,
                emissiveIntensity: 1.65,
              });
            });

            // 4. Floating Circular Outrun Neon Laser Grid Platform beneath the Bust
            ctx.plane({
              key: "laser_grid_platform",
              position: [0.0, -1.33, -0.06],
              rotation: [-Math.PI / 2, 0, 0],
              width: 2.58,
              height: 2.58,
              transparent: true,
              side: "double",
              receiveShadow: true,
              wgsl: LASER_GRID_WGSL,
              uniforms: [
                pal.keyRgb[0], pal.keyRgb[1], pal.keyRgb[2], 0,
                pal.rimRgb[0], pal.rimRgb[1], pal.rimRgb[2], 0,
                0.45, effectivePeak, 0, 0,
                0, 0, 0, 0,
              ],
            });

            // 5. 12-Band Arc of Floating Neon Audio/CPU Equalizer Prisms around Base
            const leftEq: Array<{ position: [number, number, number]; scale: [number, number, number]; rotation: [number, number, number] }> = [];
            const rightEq: Array<{ position: [number, number, number]; scale: [number, number, number]; rotation: [number, number, number] }> = [];
            for (let i = 0; i < 12; i++) {
              const frac = i / 11;
              const angle = -Math.PI * 0.72 + frac * Math.PI * 1.44;
              const rad = 0.85;
              const h = 0.07 + eqValues[i] * 0.34;
              const x = rad * Math.sin(angle);
              const z = -0.06 - rad * Math.cos(angle) * 0.75;
              const inst = {
                position: [x, -1.32 + h * 0.5, z] as [number, number, number],
                scale: [0.042, h, 0.042] as [number, number, number],
                rotation: [0, -angle, 0] as [number, number, number],
              };
              if (i < 6) leftEq.push(inst);
              else rightEq.push(inst);
            }
            ctx.instances("box", leftEq, {
              key: "eq_bars_left",
              color: "#ffd0f0",
              metalness: 0.6,
              roughness: 0.2,
              emissive: pal.keyHex,
              emissiveIntensity: 1.5,
            });
            ctx.instances("box", rightEq, {
              key: "eq_bars_right",
              color: "#d0fbff",
              metalness: 0.6,
              roughness: 0.2,
              emissive: pal.rimHex,
              emissiveIntensity: 1.5,
            });
          }}
        />
      </div>

      {/* Top Frameless Retro-Synthwave Header */}
      <div
        style={{
          position: "absolute",
          top: 10,
          left: 16,
          right: 16,
          display: "flex",
          flexDirection: "row",
          justifyContent: "space-between",
          alignItems: "flex-start",
        }}
      >
        <div style={{ display: "flex", flexDirection: "column", gap: 1 }}>
          <span
            style={{
              fontSize: 11,
              fontWeight: "bold",
              letterSpacing: 3.2,
              color: pal.accentHex,
              textShadow: "0 1px 6px rgba(0,0,0,0.95)",
            }}
          >
            APOLLO // 84
          </span>
          <span
            style={{
              fontSize: 9,
              fontWeight: "medium",
              letterSpacing: 1.6,
              color: "rgba(255, 224, 248, 0.92)",
              textShadow: "0 1px 5px rgba(0,0,0,0.95)",
            }}
          >
            {dateDisplay.toUpperCase()}
          </span>
        </div>

        <div style={{ display: "flex", flexDirection: "column", alignItems: "flex-end", gap: 3 }}>
          <span
            style={{
              fontSize: 20,
              fontWeight: "bold",
              fontVariant: "tabular-nums",
              letterSpacing: 1.5,
              color: "#ffe6f8",
              textShadow: "0 2px 6px rgba(14, 0, 28, 0.94)",
            }}
          >
            {timeHm}
          </span>
          <div
            onClick={() => setVisorOn((v) => !v)}
            style={{
              display: "flex",
              padding: [2, 7],
              borderRadius: 99,
              background: visorOn ? "rgba(10, 18, 42, 0.72)" : "rgba(38, 10, 34, 0.72)",
              borderWidth: 1,
              borderColor: visorOn ? "rgba(0, 240, 255, 0.78)" : "rgba(255, 46, 166, 0.78)",
            }}
          >
            <span
              style={{
                fontSize: 8,
                fontWeight: "bold",
                letterSpacing: 1.4,
                color: visorOn ? "#bffbff" : "#ffc2e6",
                textShadow: "0 1px 3px rgba(0,0,0,0.95)",
              }}
            >
              {visorOn ? "VISOR ON" : "VISOR OFF"}
            </span>
          </div>
        </div>
      </div>

      {/* Bottom Frameless Telemetry & Media Control Strip */}
      <div
        style={{
          position: "absolute",
          bottom: 10,
          left: 16,
          right: 16,
          display: "flex",
          flexDirection: "column",
          gap: 6,
        }}
      >
        <div
          style={{
            display: "flex",
            flexDirection: "row",
            justifyContent: "space-between",
            alignItems: "center",
            gap: 8,
          }}
        >
          <span
            style={{
              fontSize: 10,
              fontWeight: "semibold",
              letterSpacing: 1.2,
              color: "#ffe6f7",
              maxLines: 1,
              flexGrow: 1,
              flexShrink: 1,
              textShadow: "0 1px 6px rgba(0,0,0,0.98)",
            }}
          >
            {trackLabel.toUpperCase()}
          </span>

          <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 6 }}>
            <div
              onClick={() => prevTrack()}
              style={{
                display: "flex",
                padding: [2, 6],
                borderRadius: 6,
                background: "rgba(14, 5, 32, 0.72)",
                borderWidth: 1,
                borderColor: "rgba(0, 240, 255, 0.55)",
              }}
            >
              <span style={{ fontSize: 9, fontWeight: "bold", color: pal.accentHex }}>{"|<"}</span>
            </div>
            <div
              onClick={() => playPause()}
              style={{
                display: "flex",
                padding: [2, 8],
                borderRadius: 6,
                background: "rgba(255, 30, 156, 0.42)",
                borderWidth: 1,
                borderColor: "rgba(255, 70, 186, 0.85)",
              }}
            >
              <span style={{ fontSize: 9, fontWeight: "bold", color: "#fff2fb" }}>
                {isPlaying ? "II" : ">"}
              </span>
            </div>
            <div
              onClick={() => nextTrack()}
              style={{
                display: "flex",
                padding: [2, 6],
                borderRadius: 6,
                background: "rgba(14, 5, 32, 0.72)",
                borderWidth: 1,
                borderColor: "rgba(0, 240, 255, 0.55)",
              }}
            >
              <span style={{ fontSize: 9, fontWeight: "bold", color: pal.accentHex }}>{">|"}</span>
            </div>
            <div
              onClick={() => toggleMute()}
              style={{
                display: "flex",
                padding: [2, 6],
                borderRadius: 6,
                background: isMuted ? "rgba(255, 30, 156, 0.48)" : "rgba(14, 5, 32, 0.72)",
                borderWidth: 1,
                borderColor: isMuted ? "rgba(255, 64, 180, 0.85)" : "rgba(255, 255, 255, 0.3)",
              }}
            >
              <span style={{ fontSize: 9, fontWeight: "bold", color: isMuted ? "#ffb8e4" : "#d8faff" }}>
                {isMuted ? "MUTE" : `${volPct}%`}
              </span>
            </div>
          </div>
        </div>

        <div
          style={{
            display: "flex",
            flexDirection: "row",
            justifyContent: "space-between",
            gap: 10,
          }}
        >
          {[
            { label: "CPU", value: cpuPct, grad: `linear-gradient(90deg, ${pal.keyHex}, ${pal.accentHex})` },
            { label: "RAM", value: memPct, grad: `linear-gradient(90deg, #9b30ff, ${pal.accentHex})` },
            { label: "GPU", value: vramPct, grad: `linear-gradient(90deg, ${pal.keyHex}, #ffbe3b)` },
          ].map((m) => (
            <div key={m.label} style={{ display: "flex", flexDirection: "column", flexGrow: 1, gap: 3 }}>
              <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between" }}>
                <span
                  style={{
                    fontSize: 8,
                    fontWeight: "bold",
                    letterSpacing: 1.4,
                    color: "rgba(240, 232, 255, 0.92)",
                    textShadow: "0 1px 5px rgba(0,0,0,0.98)",
                  }}
                >
                  {m.label}
                </span>
                <span
                  style={{
                    fontSize: 9,
                    fontWeight: "bold",
                    fontVariant: "tabular-nums",
                    color: "#ffffff",
                    textShadow: "0 1px 5px rgba(0,0,0,0.98)",
                  }}
                >
                  {Math.round(m.value)}%
                </span>
              </div>
              <div
                style={{
                  width: 98,
                  height: 3,
                  borderRadius: 2,
                  background: "rgba(255, 255, 255, 0.22)",
                  display: "flex",
                  overflow: "hidden",
                }}
              >
                <div
                  style={{
                    width: Math.max(3, Math.round((clamp(m.value, 0, 100) / 100) * 98)),
                    height: 3,
                    borderRadius: 2,
                    background: m.grad,
                  }}
                />
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
