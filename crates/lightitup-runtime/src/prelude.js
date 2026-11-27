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
