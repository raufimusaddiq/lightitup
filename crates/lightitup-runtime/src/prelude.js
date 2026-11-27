// LightItUp Native JSX/DOM Micro-Runtime (Tier 1 Default)
// Runs inside confined QuickJS-NG with zero ambient OS I/O.

globalThis.__lightitup_sources = globalThis.__lightitup_sources || {};
globalThis.__lightitup_theme = globalThis.__lightitup_theme || {};
globalThis.__lightitup_config = globalThis.__lightitup_config || {};
globalThis.__lightitup_logs = globalThis.__lightitup_logs || [];
globalThis.__lightitup_state_store = globalThis.__lightitup_state_store || {};
globalThis.__lightitup_persisted_store = globalThis.__lightitup_persisted_store || {};
globalThis.__lightitup_callbacks = {};
globalThis.__lightitup_action_queue = [];
globalThis.__lightitup_cb_seq = 0;
globalThis.__lightitup_hook_idx = 0;

function __pushLog(line) {
  const logs = globalThis.__lightitup_logs;
  if (logs.length >= 200) {
    logs.shift();
  }
  logs.push(line);
}

globalThis.console = {
  log: (...args) => __pushLog(args.map(__fmtLog).join(" ")),
  info: (...args) => __pushLog(args.map(__fmtLog).join(" ")),
  warn: (...args) => __pushLog("[warn] " + args.map(__fmtLog).join(" ")),
  error: (...args) => __pushLog("[error] " + args.map(__fmtLog).join(" ")),
};

function __fmtLog(v) {
  if (typeof v === "string") return v;
  try { return JSON.stringify(v); } catch (_) { return String(v); }
}

globalThis.useSource = function useSource(topic) {
  const map = globalThis.__lightitup_sources || {};
  return Object.prototype.hasOwnProperty.call(map, topic) ? map[topic] : null;
};

globalThis.useTheme = function useTheme() {
  return globalThis.__lightitup_theme || {};
};

globalThis.useConfig = function useConfig() {
  return globalThis.__lightitup_config || {};
};

globalThis.useState = function useState(initial) {
  const idx = globalThis.__lightitup_hook_idx++;
  if (!(idx in globalThis.__lightitup_state_store)) {
    globalThis.__lightitup_state_store[idx] = typeof initial === "function" ? initial() : initial;
  }
  const setter = (next) => {
    const prev = globalThis.__lightitup_state_store[idx];
    globalThis.__lightitup_state_store[idx] = typeof next === "function" ? next(prev) : next;
  };
  return [globalThis.__lightitup_state_store[idx], setter];
};

globalThis.usePersistedState = function usePersistedState(key, initial) {
  if (!(key in globalThis.__lightitup_persisted_store)) {
    globalThis.__lightitup_persisted_store[key] = typeof initial === "function" ? initial() : initial;
  }
  const setter = (next) => {
    const prev = globalThis.__lightitup_persisted_store[key];
    globalThis.__lightitup_persisted_store[key] = typeof next === "function" ? next(prev) : next;
  };
  return [globalThis.__lightitup_persisted_store[key], setter];
};

globalThis.useEffect = function useEffect(_fn, _deps) {
  // Lifecycle side effects are host-managed in live daemon sessions; no-op during pure headless pass.
};

globalThis.useAction = function useAction(id) {
  const trigger = function trigger(args) {
    globalThis.__lightitup_action_queue.push({ action: id, args: args || {} });
  };
  trigger.id = id;
  return trigger;
};

globalThis.__Frag = Symbol.for("lightitup.fragment");

function __createCanvasRecorder() {
  const ops = [];
  return {
    ops,
    ctx: {
      rect(x, y, w, h, opts = {}) {
        ops.push({ op: "rect", x, y, w, h, fill: opts.fill ?? null, stroke: opts.stroke ?? null, strokeWidth: opts.strokeWidth ?? null });
      },
      roundRect(x, y, w, h, radius, opts = {}) {
        ops.push({ op: "roundRect", x, y, w, h, radius, fill: opts.fill ?? null, stroke: opts.stroke ?? null, strokeWidth: opts.strokeWidth ?? null });
      },
      line(x1, y1, x2, y2, opts = {}) {
        ops.push({ op: "line", x1, y1, x2, y2, stroke: opts.stroke ?? "#ffffff", width: opts.width ?? 2 });
      },
      circle(cx, cy, r, opts = {}) {
        ops.push({ op: "circle", cx, cy, r, fill: opts.fill ?? null, stroke: opts.stroke ?? null, strokeWidth: opts.strokeWidth ?? null });
      },
      arc(cx, cy, r, startRad, endRad, opts = {}) {
        ops.push({ op: "arc", cx, cy, r, startRad, endRad, stroke: opts.stroke ?? "#ffffff", width: opts.width ?? 2, cap: opts.cap ?? null });
      },
      bars(x, y, w, h, values, opts = {}) {
        ops.push({
          op: "bars",
          x,
          y,
          w,
          h,
          values: Array.isArray(values) ? values.map((n) => Number(n) || 0) : [],
          gap: opts.gap ?? 2,
          radius: opts.radius ?? 0,
          fill: opts.fill ?? "#ffffff",
        });
      },
      text(x, y, text, opts = {}) {
        ops.push({ op: "text", x, y, text: String(text), color: opts.color ?? "#ffffff", size: opts.size ?? 12 });
      },
      sparkline(x, y, w, h, values, opts = {}) {
        ops.push({
          op: "sparkline",
          x,
          y,
          w,
          h,
          values: Array.isArray(values) ? values.map((n) => Number(n) || 0) : [],
          stroke: opts.stroke ?? "#38bdf8",
          fill: opts.fill ?? null,
          width: opts.width ?? 2,
          dot: opts.dot ?? null,
        });
      },
      radialGlow(cx, cy, rx, ry, opts = {}) {
        ops.push({
          op: "radialGlow",
          cx,
          cy,
          rx,
          ry,
          inner: opts.inner ?? "rgba(56,189,248,0.35)",
          outer: opts.outer ?? "rgba(56,189,248,0.0)",
        });
      },
    },
  };
}

// ---- canvas3d recorder: three.js-familiar names → declarative Scene3dSpec + agent diagnostics ----
const __DEG = 180 / Math.PI;
const __TRANSFORM_KEYS = ["position", "rotation", "rotationDeg", "scale"];
const __MATERIAL_KEYS = [
  "color", "emissive", "emissiveIntensity", "metalness", "metallic", "roughness", "opacity", "transparent",
  "side", "wireframe", "map", "normalMap", "roughnessMap", "metalnessMap", "emissiveMap", "aoMap",
  "normalScale", "wgsl", "uniforms",
];
const __MESH_KEYS = [
  "key", "primitive", ...__TRANSFORM_KEYS, ...__MATERIAL_KEYS, "material", "segments", "radius", "height",
  "width", "depth", "tube", "innerRadius", "castShadow", "receiveShadow",
];
const __LIGHT_KEYS = [
  "kind", "position", "target", "color", "intensity", "distance", "decay", "angle", "angleDeg", "penumbra",
  "groundColor", "castShadow", "shadowBias", "shadowNormalBias", "shadowRadius", "shadowMapSize",
];
const __CAMERA_KEYS = ["position", "target", "up", "fov", "fovDeg", "near", "far", "type", "orthoHeight", "fit"];
const __ENV_KEYS = ["map", "wgsl", "intensity", "background", "rotation", "rotationDeg"];
const __FOG_KEYS = ["color", "density", "near", "far"];
const __BLOOM_KEYS = ["threshold", "strength", "radius"];
const __INSTANCE_KEYS = [...__TRANSFORM_KEYS, "color"];
const __TONE_MAPPINGS = ["none", "neutral", "aces", "agx", "reinhard"];
const __SIDES = ["front", "back", "double"];
const __LIGHT_KINDS = ["directional", "point", "spot", "hemisphere", "ambient"];

function __lev(a, b) {
  const d = Array.from({ length: a.length + 1 }, (_, i) => [i]);
  for (let j = 1; j <= b.length; j++) d[0][j] = j;
  for (let i = 1; i <= a.length; i++) {
    for (let j = 1; j <= b.length; j++) {
      d[i][j] = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
    }
  }
  return d[a.length][b.length];
}

function __createCanvas3dRecorder(p) {
  const diagnostics = [];
  const warned = new Set();
  const diag = (code, message, hint, once) => {
    if (once) {
      if (warned.has(code)) return;
      warned.add(code);
    }
    diagnostics.push({ severity: "warning", code, message, hint: hint ?? null, source: null });
  };
  const checkKeys = (where, obj, allowed) => {
    if (!obj || typeof obj !== "object") return;
    for (const k of Object.keys(obj)) {
      if (allowed.includes(k)) continue;
      let best = null;
      let bestD = 3;
      for (const a of allowed) {
        const d = __lev(k.toLowerCase(), a.toLowerCase());
        if (d < bestD) {
          bestD = d;
          best = a;
        }
      }
      diag("unknown_prop", `${where}: unknown prop "${k}" (ignored)`,
        best ? `did you mean "${best}"?` : `valid props: ${allowed.join(", ")}`);
    }
  };
  const num = (where, v) => {
    if (v === undefined || v === null) return undefined;
    if (typeof v === "number" && Number.isFinite(v)) return v;
    diag("invalid_value", `${where} must be a finite number, got ${typeof v === "number" ? String(v) : JSON.stringify(v)}`, "value ignored");
    return undefined;
  };
  const vec3 = (where, v) => {
    if (v === undefined || v === null) return undefined;
    if (Array.isArray(v) && v.length === 3 && v.every((x) => typeof x === "number" && Number.isFinite(x))) return v.map(Number);
    diag("invalid_value", `${where} must be [x, y, z] finite numbers, got ${JSON.stringify(v)}`, "value ignored");
    return undefined;
  };
  const str = (where, v) => {
    if (v === undefined || v === null) return undefined;
    if (typeof v === "string") return v;
    diag("invalid_value", `${where} must be a string, got ${JSON.stringify(v)}`, "value ignored");
    return undefined;
  };
  const oneOf = (where, v, options) => {
    if (v === undefined || v === null) return undefined;
    const s = String(v).toLowerCase();
    if (options.includes(s)) return s;
    diag("invalid_value", `${where} must be one of ${options.join(", ")}, got ${JSON.stringify(v)}`, "value ignored");
    return undefined;
  };
  const set = (o, k, v) => {
    if (v !== undefined) o[k] = v;
  };
  const transform = (where, o, out) => {
    set(out, "position", vec3(`${where}.position`, o.position));
    const deg = vec3(`${where}.rotationDeg`, o.rotationDeg);
    const rad = vec3(`${where}.rotation`, o.rotation);
    set(out, "rotationDeg", deg ?? (rad ? rad.map((r) => r * __DEG) : undefined));
    if (typeof o.scale === "number") {
      const sc = num(`${where}.scale`, o.scale);
      if (sc !== undefined) out.scale = [sc, sc, sc];
    } else {
      set(out, "scale", vec3(`${where}.scale`, o.scale));
    }
    return out;
  };

  const base = (p && p.scene && typeof p.scene === "object") ? p.scene : {};
  const scene = {
    clearColor: p.clearColor ?? base.clearColor ?? null,
    ambientColor: p.ambientColor ?? base.ambientColor ?? null,
    ambientIntensity: Number(p.ambientIntensity ?? base.ambientIntensity ?? 0),
    camera: { position: [0, 0, 5], target: [0, 0, 0], up: [0, 1, 0], fovDeg: 50 },
    lights: [],
    meshes: [],
    shader: null,
    diagnostics,
  };
  set(scene, "width", typeof p.width === "number" ? p.width : undefined);
  set(scene, "height", typeof p.height === "number" ? p.height : undefined);
  let cameraSet = false;
  const parents = [];

  const ctx = {
    clear(color) { scene.clearColor = color == null ? null : String(color); },
    ambient(color, intensity) {
      if (color != null) scene.ambientColor = String(color);
      const i = num("ambient intensity", intensity);
      if (i !== undefined) scene.ambientIntensity = i;
    },
    camera(position, target, opts = {}) {
      checkKeys("camera", opts, __CAMERA_KEYS);
      const c = { ...scene.camera };
      set(c, "position", vec3("camera position", position) ?? vec3("camera.position", opts.position));
      set(c, "target", vec3("camera target", target) ?? vec3("camera.target", opts.target));
      set(c, "up", vec3("camera.up", opts.up));
      set(c, "fovDeg", num("camera.fov", opts.fov ?? opts.fovDeg));
      set(c, "near", num("camera.near", opts.near));
      set(c, "far", num("camera.far", opts.far));
      set(c, "type", oneOf("camera.type", opts.type, ["perspective", "orthographic"]));
      set(c, "orthoHeight", num("camera.orthoHeight", opts.orthoHeight));
      if (opts.fit) {
        const f = opts.fit === true ? {} : opts.fit;
        c.fit = { targets: Array.isArray(f.targets) ? f.targets.map(String) : [], padding: num("camera.fit.padding", f.padding) ?? 0.1 };
      }
      scene.camera = c;
      cameraSet = true;
    },
    light(kindOrPosition, opts = {}) {
      opts = opts || {};
      checkKeys("light", opts, __LIGHT_KEYS);
      const l = {};
      if (typeof kindOrPosition === "string") {
        set(l, "kind", oneOf("light kind", kindOrPosition, __LIGHT_KINDS));
        set(l, "position", vec3("light.position", opts.position));
      } else {
        set(l, "position", vec3("light position", kindOrPosition));
        set(l, "kind", oneOf("light.kind", opts.kind, __LIGHT_KINDS));
      }
      set(l, "target", vec3("light.target", opts.target));
      set(l, "color", str("light.color", opts.color));
      for (const k of ["intensity", "distance", "decay", "penumbra", "shadowBias", "shadowNormalBias", "shadowRadius", "shadowMapSize"]) {
        set(l, k, num(`light.${k}`, opts[k]));
      }
      const angleDeg = num("light.angleDeg", opts.angleDeg);
      const angle = num("light.angle", opts.angle);
      set(l, "angleDeg", angleDeg ?? (angle !== undefined ? angle * __DEG : undefined));
      set(l, "groundColor", str("light.groundColor", opts.groundColor));
      if (opts.castShadow !== undefined) l.castShadow = Boolean(opts.castShadow);
      scene.lights.push(l);
    },
    mesh(primitive, opts = {}) {
      opts = opts || {};
      checkKeys(`${primitive}`, opts, __MESH_KEYS);
      if (opts.material !== undefined) checkKeys(`${primitive}.material`, opts.material, __MATERIAL_KEYS);
      const o = { ...opts, ...(opts.material && typeof opts.material === "object" ? opts.material : {}) };
      const m = transform(String(primitive), o, { primitive: String(primitive || "box") });
      set(m, "key", o.key != null ? String(o.key) : undefined);
      for (const k of ["color", "emissive", "map", "normalMap", "roughnessMap", "metalnessMap", "emissiveMap", "aoMap", "wgsl"]) {
        set(m, k, str(`${primitive}.${k}`, o[k]));
      }
      for (const k of ["emissiveIntensity", "roughness", "opacity", "normalScale", "radius", "height", "width", "depth", "tube", "innerRadius"]) {
        set(m, k, num(`${primitive}.${k}`, o[k]));
      }
      set(m, "metalness", num(`${primitive}.metalness`, o.metalness ?? o.metallic));
      const segs = num(`${primitive}.segments`, o.segments);
      if (segs !== undefined) m.segments = Math.max(0, Math.round(segs));
      set(m, "side", oneOf(`${primitive}.side`, o.side, __SIDES));
      for (const k of ["transparent", "wireframe", "castShadow", "receiveShadow"]) {
        if (o[k] !== undefined) m[k] = Boolean(o[k]);
      }
      if (o.uniforms !== undefined) {
        const u = Array.isArray(o.uniforms) ? o.uniforms.map((v, i) => num(`${primitive}.uniforms[${i}]`, v) ?? 0) : [];
        if (u.length > 16) diag("too_many_uniforms", `${primitive}.uniforms has ${u.length} values; only 16 reach the shader`, "pack values into 16 floats");
        m.uniforms = u.slice(0, 16);
      }
      if (m.opacity !== undefined && m.opacity < 1) m.transparent = true;
      if (parents.length) m.parents = parents.map((t) => ({ ...t }));
      scene.meshes.push(m);
      return m;
    },
    geometry(geo, opts = {}) {
      const g = geo || {};
      const arr = (k) => (g[k] == null ? [] : Array.from(g[k], Number));
      const m = ctx.mesh("custom", opts);
      m.geometry = { positions: arr("positions"), normals: arr("normals"), uvs: arr("uvs"), indices: arr("indices") };
      return m;
    },
    model(uri, opts = {}) {
      const m = ctx.mesh("model", opts);
      m.model = String(uri);
      return m;
    },
    instances(what, transforms, opts = {}) {
      const m = (what && typeof what === "object") ? ctx.geometry(what, opts) : ctx.mesh(String(what), opts);
      m.instances = (Array.isArray(transforms) ? transforms : []).map((t, i) => {
        checkKeys(`instances[${i}]`, t, __INSTANCE_KEYS);
        const inst = transform(`instances[${i}]`, t || {}, {});
        set(inst, "color", str(`instances[${i}].color`, t && t.color));
        return inst;
      });
      return m;
    },
    group(t, fn) {
      checkKeys("group", t, __TRANSFORM_KEYS);
      parents.push(transform("group", t || {}, {}));
      try {
        if (typeof fn === "function") fn();
      } finally {
        parents.pop();
      }
    },
    environment(opts = {}) {
      checkKeys("environment", opts, __ENV_KEYS);
      const e = {};
      set(e, "map", str("environment.map", opts.map));
      set(e, "wgsl", str("environment.wgsl", opts.wgsl));
      set(e, "intensity", num("environment.intensity", opts.intensity));
      if (opts.background !== undefined) e.background = Boolean(opts.background);
      const rd = num("environment.rotationDeg", opts.rotationDeg);
      const r = num("environment.rotation", opts.rotation);
      set(e, "rotationDeg", rd ?? (r !== undefined ? r * __DEG : undefined));
      scene.environment = e;
    },
    fog(opts = {}) {
      checkKeys("fog", opts, __FOG_KEYS);
      const f = {};
      set(f, "color", str("fog.color", opts.color));
      for (const k of ["density", "near", "far"]) set(f, k, num(`fog.${k}`, opts[k]));
      scene.fog = f;
    },
    bloom(opts = {}) {
      checkKeys("bloom", opts, __BLOOM_KEYS);
      const b = {};
      for (const k of __BLOOM_KEYS) set(b, k, num(`bloom.${k}`, opts[k]));
      scene.bloom = b;
    },
    toneMapping(mode) { set(scene, "toneMapping", oneOf("toneMapping", mode, __TONE_MAPPINGS)); },
    exposure(v) { set(scene, "exposure", num("exposure", v)); },
    shader(wgsl, opts = {}) {
      scene.shader = {
        wgsl: String(wgsl || ""),
        time: Number((opts && opts.time) ?? 0),
        uniforms: Array.isArray(opts && opts.uniforms) ? opts.uniforms.map(Number) : [],
        audioBands: Array.isArray(opts && opts.audioBands) ? opts.audioBands.map(Number) : [],
      };
    },
    /** Widget pixel (x right, y down) → world point on the plane through camera.target, moved `depth` toward the camera. */
    pixelToWorld(x, y, depth = 0) {
      const v = view(depth);
      if (!v) return [0, 0, 0];
      const sx = ((Number(x) / v.W) * 2 - 1) * v.halfH * v.aspect;
      const sy = (1 - (Number(y) / v.H) * 2) * v.halfH;
      return [0, 1, 2].map((i) => v.center[i] + v.r[i] * sx + v.u[i] * sy);
    },
    /** World units covered by one widget pixel on that plane. */
    worldPerPixel(depth = 0) {
      const v = view(depth);
      return v ? (2 * v.halfH) / v.H : 0;
    },
  };
  ["box", "cube", "sphere", "icosphere", "torus", "cylinder", "cone", "octahedron", "plane", "ring"].forEach((prim) => {
    ctx[prim] = (opts) => ctx.mesh(prim, opts);
  });

  function view(depth) {
    if (!cameraSet) diag("camera_not_set", "pixelToWorld/worldPerPixel used before ctx.camera(...)", "call ctx.camera(position, target, { fov }) first; using the default camera", true);
    if (scene.camera.fit) diag("pixel_to_world_with_fit", "pixelToWorld/worldPerPixel can't know where camera.fit will move the camera", "use an explicit camera position, or skip fit", true);
    const W = scene.width;
    const H = scene.height;
    if (!(W > 0 && H > 0)) {
      diag("canvas_size_unknown", "pixelToWorld/worldPerPixel need numeric width and height props on <canvas3d>", "add width={...} height={...}", true);
      return null;
    }
    const c = scene.camera;
    const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    const len = (a) => Math.hypot(a[0], a[1], a[2]);
    const norm = (a) => { const l = len(a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };
    const d = Number(depth) || 0;
    const f = norm(sub(c.target, c.position));
    const r = norm(cross(f, c.up || [0, 1, 0]));
    const u = cross(r, f);
    const dist = len(sub(c.target, c.position)) - d;
    const halfH = c.type === "orthographic" ? (c.orthoHeight ?? 2) / 2 : dist * Math.tan(((c.fovDeg ?? 50) * Math.PI) / 360);
    const center = [c.target[0] - f[0] * d, c.target[1] - f[1] * d, c.target[2] - f[2] * d];
    return { W, H, aspect: W / H, halfH, r, u, center };
  }

  // Declarative props on <canvas3d>/<scene3d>.
  if (p.camera || base.camera) {
    const cam = p.camera || base.camera;
    ctx.camera(cam.position, cam.target, cam);
  }
  for (const l of (Array.isArray(p.lights) ? p.lights : Array.isArray(base.lights) ? base.lights : [])) {
    const { position, ...rest } = l || {};
    ctx.light(position || rest.kind || "directional", { ...rest, position });
  }
  for (const m of (Array.isArray(p.meshes) ? p.meshes : Array.isArray(base.meshes) ? base.meshes : [])) {
    const { primitive, ...rest } = m || {};
    ctx.mesh(primitive || "box", rest);
  }
  if (p.environment) ctx.environment(p.environment);
  if (p.fog) ctx.fog(p.fog);
  if (p.bloom) ctx.bloom(p.bloom);
  if (p.toneMapping !== undefined) ctx.toneMapping(p.toneMapping);
  if (p.exposure !== undefined) ctx.exposure(p.exposure);
  if (typeof p.wgsl === "string") {
    ctx.shader(p.wgsl, p);
  } else if (base.shader) {
    scene.shader = { ...base.shader };
  }
  return { scene, ctx };
}

function __flattenChildren(raw, out) {
  for (const item of raw) {
    if (item === null || item === undefined || item === false || item === true) continue;
    if (Array.isArray(item)) {
      __flattenChildren(item, out);
    } else if (typeof item === "string" || typeof item === "number") {
      out.push({ kind: "Text", text: String(item) });
    } else if (item && item.__frag) {
      __flattenChildren(item.children || [], out);
    } else if (typeof item === "object") {
      out.push(item);
    }
  }
}

globalThis.__h = function __h(type, props, ...rawChildren) {
  const p = props || {};
  const flat = [];
  __flattenChildren(rawChildren, flat);

  if (type === globalThis.__Frag) {
    return { __frag: true, children: flat };
  }

  if (typeof type === "function") {
    return type({ ...p, children: flat });
  }

  const tag = String(type).toLowerCase();
  if (tag === "mesh" || tag === "light" || tag === "camera") {
    return { __sceneItem: tag, props: p };
  }

  const kindMap = {
    div: "Box",
    box: "Box",
    section: "Box",
    header: "Box",
    footer: "Box",
    main: "Box",
    span: "Text",
    p: "Text",
    text: "Text",
    h1: "Text",
    h2: "Text",
    h3: "Text",
    label: "Text",
    svg: "Svg",
    img: "Image",
    image: "Image",
    canvas: "Canvas",
    canvas3d: "Canvas3d",
    scene3d: "Canvas3d",
    shader: "Canvas3d",
    slider: "Slider",
    input: "TextInput",
  };
  const kind = kindMap[tag] || "Box";

  const node = {
    key: p.key != null ? String(p.key) : null,
    kind,
    className: p.className ?? p.class ?? null,
    style: p.style ? { ...p.style } : {},
    handlers: {},
    children: [],
  };

  if (p.width != null) node.width = Number(p.width);
  if (p.height != null) node.height = Number(p.height);
  if (p.src != null && kind === "Image") node.image = String(p.src);
  if (p.path != null && kind === "Svg") node.svg = String(p.path);
  if (p.value != null) node.value = Number(p.value);
  if (p.min != null) node.min = Number(p.min);
  if (p.max != null) node.max = Number(p.max);
  if (p.placeholder != null) node.placeholder = String(p.placeholder);

  const bindHandler = (propName, handlerName) => {
    const val = p[propName];
    if (typeof val === "string") {
      node.handlers[handlerName] = val;
    } else if (typeof val === "function") {
      const seq = ++globalThis.__lightitup_cb_seq;
      if (!node.key) {
        node.key = "__node_" + seq;
      }
      const cbId = node.key + ":" + handlerName;
      globalThis.__lightitup_callbacks[cbId] = val;
      node.handlers[handlerName] = "cb:" + cbId;
    }
  };
  bindHandler("onClick", "onClick");
  bindHandler("onMiddleClick", "onMiddleClick");
  bindHandler("onDoubleClick", "onDoubleClick");
  bindHandler("onHover", "onHover");
  bindHandler("onWheel", "onWheel");
  bindHandler("onDrag", "onDrag");
  bindHandler("onChange", "onChange");

  if (kind === "Canvas" && typeof p.draw === "function") {
    const rec = __createCanvasRecorder();
    p.draw(rec.ctx);
    node.canvasOps = rec.ops;
  }

  if (kind === "Canvas3d") {
    const rec = __createCanvas3dRecorder(p);
    for (const child of flat) {
      if (!child || !child.__sceneItem) continue;
      const cp = child.props || {};
      if (child.__sceneItem === "camera") {
        rec.ctx.camera(cp.position, cp.target, cp);
      } else if (child.__sceneItem === "light") {
        rec.ctx.light(cp.position, cp);
      } else if (child.__sceneItem === "mesh") {
        rec.ctx.mesh(cp.primitive || "cube", cp);
      }
    }
    if (typeof p.draw === "function") {
      p.draw(rec.ctx);
    }
    node.scene3d = rec.scene;
    return node;
  }

  if (kind === "Text") {
    const pieces = [];
    for (const c of flat) {
      if (c && typeof c.text === "string") pieces.push(c.text);
    }
    node.text = p.text != null ? String(p.text) : pieces.join("");
  } else {
    node.children = flat;
  }

  return node;
};

function __runWidgetPass(sources, theme, config, state) {
  globalThis.__lightitup_sources = sources || {};
  globalThis.__lightitup_theme = theme || {};
  globalThis.__lightitup_config = config || {};
  if (state && typeof state === "object") {
    globalThis.__lightitup_state_store = state.ephemeral ? { ...state.ephemeral } : {};
    globalThis.__lightitup_persisted_store = state.persisted ? { ...state.persisted } : {};
  }
  globalThis.__lightitup_callbacks = {};
  globalThis.__lightitup_cb_seq = 0;
  globalThis.__lightitup_hook_idx = 0;

  const fn = globalThis.__widget_default;
  if (typeof fn !== "function") {
    throw new Error("Widget module must `export default function Widget() { ... }`");
  }
  return fn({});
}

globalThis.__lightitup_render_stateful = function __lightitup_render_stateful(sources, theme, config, state) {
  globalThis.__lightitup_action_queue = [];
  const tree = __runWidgetPass(sources, theme, config, state);
  return JSON.stringify({
    tree,
    state: {
      ephemeral: globalThis.__lightitup_state_store,
      persisted: globalThis.__lightitup_persisted_store,
    },
    actions: globalThis.__lightitup_action_queue,
    logs: globalThis.__lightitup_logs,
  });
};

globalThis.__lightitup_dispatch = function __lightitup_dispatch(sources, theme, config, state, cbId, payload) {
  globalThis.__lightitup_action_queue = [];
  __runWidgetPass(sources, theme, config, state);
  const cb = globalThis.__lightitup_callbacks[cbId];
  if (typeof cb === "function") {
    cb(payload || {});
  }
  const tree = __runWidgetPass(sources, theme, config, null);
  return JSON.stringify({
    tree,
    state: {
      ephemeral: globalThis.__lightitup_state_store,
      persisted: globalThis.__lightitup_persisted_store,
    },
    actions: globalThis.__lightitup_action_queue,
    logs: globalThis.__lightitup_logs,
  });
};

globalThis.__lightitup_render = function __lightitup_render(sources, theme, config) {
  globalThis.__lightitup_action_queue = [];
  const tree = __runWidgetPass(sources, theme, config, null);
  return JSON.stringify(tree);
};
