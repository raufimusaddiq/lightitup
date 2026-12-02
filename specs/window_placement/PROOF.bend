import Base
import ./LAWS.bend as Laws
import ./model.bend as model

# ===========================================================================
# Reusable numeric / boolean helpers (plain defs returning propositions).
# ===========================================================================

def le_zero(b: Nat) -> {Nat.is_le(0n, b) == True{} : Bool}:
  match b:
    case 0n:
      {==}
    case 1n+p:
      {==}

def min_zero(+a: Nat) -> {Nat.min(a, 0n) == 0n : Nat}:
  match a:
    case 0n:
      {==}
    case 1n+p:
      {==}

def add_zero(+a: Nat) -> {Nat.add(a, 0n) == a : Nat}:
  match a:
    case 0n:
      {==}
    case 1n+p:
      Equal.cong(Nat, Nat, x => (1n + x : Nat), Nat.add(p, 0n), p, add_zero(p))

def sub_self(+a: Nat) -> {Nat.sub(a, a) == 0n : Nat}:
  match a:
    case 0n:
      {==}
    case 1n+p:
      sub_self(p)

def sub_add_self(+a: Nat, +b: Nat) -> {Nat.sub(Nat.add(a, b), a) == b : Nat}:
  match a:
    case 0n:
      match b:
        case 0n:
          {==}
        case 1n+bp:
          {==}
    case 1n+ap:
      sub_add_self(ap, b)

def min_min_right(+a: Nat, +b: Nat) -> {Nat.min(Nat.min(a, b), b) == Nat.min(a, b) : Nat}:
  match a b:
    case 0n _:
      {==}
    case 1n+ap 0n:
      {==}
    case 1n+ap 1n+bp:
      Equal.cong(
        Nat, Nat,
        x => (1n + x : Nat),
        Nat.min(Nat.min(ap, bp), bp),
        Nat.min(ap, bp),
        min_min_right(ap, bp))

def min_le_right(+a: Nat, +b: Nat) -> {Nat.is_le(Nat.min(a, b), b) == True{} : Bool}:
  match a b:
    case 0n _:
      le_zero(b)
    case 1n+ap 0n:
      {==}
    case 1n+ap 1n+bp:
      min_le_right(ap, bp)

def add_le_mono_left(
  a: Nat,
  b: Nat,
  +c: Nat,
  h: {Nat.is_le(a, b) == True{} : Bool},
) -> {Nat.is_le(Nat.add(c, a), Nat.add(c, b)) == True{} : Bool}:
  match c:
    case 0n:
      h
    case 1n+cp:
      add_le_mono_left(a, b, cp, h)

def le_add_self(+a: Nat, k: Nat) -> {Nat.is_le(a, Nat.add(a, k)) == True{} : Bool}:
  match a:
    case 0n:
      le_zero(k)
    case 1n+ap:
      le_add_self(ap, k)

def BDisc(b: Bool) -> Type:
  match b:
    case True{}:
      Empty
    case False{}:
      Unit

def absurd_false_true(h: {False{} == True{} : Bool}) -> Empty:
  %h : {BDisc(_) : Type}
  Unit{}

def sub_lt(
  a: Nat,
  b: Nat,
  h: {Nat.is_lt(a, b) == True{} : Bool},
) -> {Nat.sub(a, b) == 0n : Nat}:
  match a b:
    case 0n _:
      {==}
    case 1n+ap 0n:
      Empty.absurd(
        {Nat.sub((1n + ap : Nat), 0n) == 0n : Nat},
        absurd_false_true(h))
    case 1n+ap 1n+bp:
      sub_lt(ap, bp, h)

def lt_zero(n: Nat) -> {Nat.is_lt(n, 0n) == False{} : Bool}:
  match n:
    case 0n:
      {==}
    case 1n+p:
      {==}

def dist_self(+v: Nat) -> {model.dist(v, v) == 0n : Nat}:
  %Equal.sym(Nat, Nat.sub(v, v), 0n, sub_self(v)) : {Nat.add(_, Nat.sub(v, v)) == 0n : Nat}
  %Equal.sym(Nat, Nat.sub(v, v), 0n, sub_self(v)) : {Nat.add(0n, _) == 0n : Nat}
  {==}

def eq_refl(-A: Type, a: A) -> {a == a : A}:
  {==}

def within_self(+c: Nat, +t: Nat) -> {model.within(c, c, t) == True{} : Bool}:
  Equal.trans(
    Bool,
    model.within(c, c, t),
    Nat.is_le(0n, t),
    True{},
    Equal.cong(Nat, Bool, x => Nat.is_le(x, t), model.dist(c, c), 0n, dist_self(c)),
    le_zero(t))

def place_idempotent(
  +v: Nat,
  +lo: Nat,
  +s: Nat,
) -> {model.place_axis(model.place_axis(v, lo, s), lo, s) == model.place_axis(v, lo, s) : Nat}:
  +m = Nat.min(Nat.sub(v, lo), s)
  e_sub = Equal.cong(
    Nat, Nat,
    x => Nat.add(lo, Nat.min(x, s)),
    Nat.sub(Nat.add(lo, m), lo),
    m,
    sub_add_self(lo, m))
  e_min = Equal.cong(
    Nat, Nat,
    x => Nat.add(lo, x),
    Nat.min(m, s),
    m,
    min_min_right(Nat.sub(v, lo), s))
  Equal.trans(
    Nat,
    Nat.add(lo, Nat.min(Nat.sub(Nat.add(lo, m), lo), s)),
    Nat.add(lo, Nat.min(m, s)),
    Nat.add(lo, m),
    e_sub,
    e_min)

def nat_is_eq_refl(+a: Nat) -> {Nat.is_eq(a, a) == True{} : Bool}:
  match a:
    case 0n:
      {==}
    case 1n+p:
      nat_is_eq_refl(p)

def nat_is_eq_of_eq(
  +a: Nat,
  +b: Nat,
  e: {a == b : Nat},
) -> {Nat.is_eq(a, b) == True{} : Bool}:
  Equal.trans(
    Bool,
    Nat.is_eq(a, b),
    Nat.is_eq(b, b),
    True{},
    Equal.cong(Nat, Bool, x => Nat.is_eq(x, b), a, b, e),
    nat_is_eq_refl(b))

def and2_true(
  +a: Bool,
  +b: Bool,
  ha: {a == True{} : Bool},
  hb: {b == True{} : Bool},
) -> {Bool.and(a, b) == True{} : Bool}:
  match a:
    case False{}:
      ha
    case True{}:
      match b:
        case False{}:
          hb
        case True{}:
          {==}

def and4_true(
  +a: Bool,
  +b: Bool,
  +c: Bool,
  +d: Bool,
  ha: {a == True{} : Bool},
  hb: {b == True{} : Bool},
  hc: {c == True{} : Bool},
  hd: {d == True{} : Bool},
) -> {Bool.and(a, Bool.and(b, Bool.and(c, d))) == True{} : Bool}:
  inner = and2_true(c, d, hc, hd)
  mid = and2_true(b, Bool.and(c, d), hb, inner)
  and2_true(a, Bool.and(b, Bool.and(c, d)), ha, mid)

# ===========================================================================
# 1. clamp_to_rect
# ===========================================================================

def Laws.clamp_idempotent(v, lo, s):
  place_idempotent(v, lo, s)
def Laws.clamp_preserves_width(r, b):
  match r:
    case model.Rect{+rx, +ry, +rw, +rh}:
      match b:
        case model.Rect{+bx, +by, +bw, +bh}:
          {==}

def Laws.clamp_preserves_height(r, b):
  match r:
    case model.Rect{+rx, +ry, +rw, +rh}:
      match b:
        case model.Rect{+bx, +by, +bw, +bh}:
          {==}

def Laws.clamp_contained_left(r, b, h):
  match r:
    case model.Rect{+rx, +ry, +rw, +rh}:
      match b:
        case model.Rect{+bx, +by, +bw, +bh}:
          le_add_self(bx, Nat.min(Nat.sub(rx, bx), Nat.sub(bw, rw)))

def Laws.clamp_contained_right(r, b, h):
  match r:
    case model.Rect{+rx, +ry, +rw, +rh}:
      match b:
        case model.Rect{+bx, +by, +bw, +bh}:
          add_le_mono_left(
            Nat.min(Nat.sub(rx, bx), Nat.sub(bw, rw)), Nat.sub(bw, rw), bx,
            min_le_right(Nat.sub(rx, bx), Nat.sub(bw, rw)))

def Laws.clamp_contained_top(r, b, h):
  match r:
    case model.Rect{+rx, +ry, +rw, +rh}:
      match b:
        case model.Rect{+bx, +by, +bw, +bh}:
          le_add_self(by, Nat.min(Nat.sub(ry, by), Nat.sub(bh, rh)))

def Laws.clamp_contained_bottom(r, b, h):
  match r:
    case model.Rect{+rx, +ry, +rw, +rh}:
      match b:
        case model.Rect{+bx, +by, +bw, +bh}:
          add_le_mono_left(
            Nat.min(Nat.sub(ry, by), Nat.sub(bh, rh)), Nat.sub(bh, rh), by,
            min_le_right(Nat.sub(ry, by), Nat.sub(bh, rh)))
def Laws.clamp_oversized_x(r, b, h):
  match r:
    case model.Rect{+rx, +ry, +rw, +rh}:
      match b:
        case model.Rect{+bx, +by, +bw, +bh}:
          +sw = Nat.sub(bw, rw)
          e1 = Equal.cong(
            Nat, Nat,
            x => Nat.add(bx, Nat.min(Nat.sub(rx, bx), x)),
            sw, 0n,
            sub_lt(bw, rw, h))
          e2 = Equal.cong(
            Nat, Nat,
            x => Nat.add(bx, x),
            Nat.min(Nat.sub(rx, bx), 0n), 0n,
            min_zero(Nat.sub(rx, bx)))
          Equal.trans(
            Nat,
            Nat.add(bx, Nat.min(Nat.sub(rx, bx), sw)),
            Nat.add(bx, Nat.min(Nat.sub(rx, bx), 0n)),
            bx,
            e1,
            Equal.trans(
              Nat,
              Nat.add(bx, Nat.min(Nat.sub(rx, bx), 0n)),
              Nat.add(bx, 0n),
              bx,
              e2, add_zero(bx)))

def Laws.clamp_oversized_y(r, b, h):
  match r:
    case model.Rect{+rx, +ry, +rw, +rh}:
      match b:
        case model.Rect{+bx, +by, +bw, +bh}:
          +sh = Nat.sub(bh, rh)
          e1 = Equal.cong(
            Nat, Nat,
            x => Nat.add(by, Nat.min(Nat.sub(ry, by), x)),
            sh, 0n,
            sub_lt(bh, rh, h))
          e2 = Equal.cong(
            Nat, Nat,
            x => Nat.add(by, x),
            Nat.min(Nat.sub(ry, by), 0n), 0n,
            min_zero(Nat.sub(ry, by)))
          Equal.trans(
            Nat,
            Nat.add(by, Nat.min(Nat.sub(ry, by), sh)),
            Nat.add(by, Nat.min(Nat.sub(ry, by), 0n)),
            by,
            e1,
            Equal.trans(
              Nat,
              Nat.add(by, Nat.min(Nat.sub(ry, by), 0n)),
              Nat.add(by, 0n),
              by,
              e2, add_zero(by)))

# ===========================================================================
# 2. resolve_widget_rect
# ===========================================================================

def Laws.resolve_positive_width(cfg, w, h, l):
  match cfg:
    case model.WinCfg{+t, +a}:
      match w:
        case 0n:
          {==}
        case 1n+p:
          match p:
            case 0n:
              {==}
            case 1n+pp:
              {==}

def Laws.resolve_positive_height(cfg, w, h, l):
  match cfg:
    case model.WinCfg{+t, +a}:
      match h:
        case 0n:
          {==}
        case 1n+p:
          match p:
            case 0n:
              {==}
            case 1n+pp:
              {==}

# ===========================================================================
# 3. select_monitor / is_target_monitor_connected
# ===========================================================================

def Laws.select_totality(m, rest, t):
  match t:
    case model.TIndex{n}:
      {==}
    case model.TName{name}:
      {==}
    case model.TPrimary{}:
      {==}

def Laws.select_nil(t):
  match t:
    case model.TIndex{n}:
      {==}
    case model.TName{name}:
      {==}
    case model.TPrimary{}:
      {==}

def Laws.select_primary_target(m, rest):
  {==}

def Laws.select_exact_index0(m, rest):
  {==}

def Laws.select_exact_name(m, rest):
  match m:
    case model.Mon{+id, +p, +wk}:
      match id:
        case model.MA{}:
          {==}
        case model.MB{}:
          {==}
        case model.MC{}:
          {==}

def Laws.connected_agrees_with_exact_name(name, l):
  match l:
    case model.MNil{}:
      {==}
    case model.MCons{+m, +rest}:
      {==}

def Laws.connected_nil(t):
  match t:
    case model.TIndex{n}:
      {==}
    case model.TName{name}:
      {==}
    case model.TPrimary{}:
      {==}

def Laws.connected_index_bound(n, l):
  match l:
    case model.MNil{}:
      %lt_zero(n) : {_ == Nat.is_lt(n, 0n) : Bool}
      {==}
    case model.MCons{+m, +rest}:
      {==}

def Laws.connected_primary_alive(m, rest):
  {==}

def Laws.connected_absent_name(name, l, h):
  match l:
    case model.MNil{}:
      {==}
    case model.MCons{+m, +rest}:
      h

# ===========================================================================
# 4. snap_rect_to_edges
# ===========================================================================

def snap_take_true(+v: Nat, +c: Nat, +t: Nat) -> {model.snap_bool(v, c, t, True{}) == c : Nat}:
  {==}

def snap_take_false(+v: Nat, +c: Nat, +t: Nat) -> {model.snap_bool(v, c, t, False{}) == v : Nat}:
  {==}

def snap_bool_bound(
  +v: Nat,
  +c: Nat,
  +t: Nat,
  take: Bool,
  h: {model.within(v, c, t) == take : Bool},
) -> {Nat.is_le(model.dist(model.snap_bool(v, c, t, take), v), t) == True{} : Bool}:
  match take:
    case True{}:
      h
    case False{}:
      Equal.trans(
        Bool,
        Nat.is_le(model.dist(v, v), t),
        Nat.is_le(0n, t),
        True{},
        Equal.cong(Nat, Bool, x => Nat.is_le(x, t), model.dist(v, v), 0n, dist_self(v)),
        le_zero(t))

def snap_bool_idem(
  +v: Nat,
  +c: Nat,
  +t: Nat,
  take: Bool,
  h: {model.within(v, c, t) == take : Bool},
) -> {model.snap_bool(model.snap_bool(v, c, t, take), c, t, model.within(model.snap_bool(v, c, t, take), c, t)) == model.snap_bool(v, c, t, take) : Nat}:
  match take:
    case True{}:
      Equal.cong(
        Bool, Nat,
        b => model.snap_bool(c, c, t, b),
        model.within(c, c, t),
        True{},
        within_self(c, t))
    case False{}:
      Equal.cong(
        Bool, Nat,
        b => model.snap_bool(v, c, t, b),
        model.within(v, c, t),
        False{},
        h)

def Laws.snap_preserves_width(r, wa, t):
  match r:
    case model.Rect{+x, +y, +w, +h}:
      {==}

def Laws.snap_preserves_height(r, wa, t):
  match r:
    case model.Rect{+x, +y, +w, +h}:
      {==}

def Laws.snap_displacement(v, c, t, take, h):
  match take:
    case True{}:
      h
    case False{}:
      Equal.trans(
        Bool,
        Nat.is_le(model.dist(v, v), t),
        Nat.is_le(0n, t),
        True{},
        Equal.cong(Nat, Bool, x => Nat.is_le(x, t), model.dist(v, v), 0n, dist_self(v)),
        le_zero(t))

def Laws.snap_idempotent(v, c, t, take, h):
  match take:
    case True{}:
      Equal.cong(
        Bool, Nat,
        b => model.snap_bool(c, c, t, b),
        model.within(c, c, t),
        True{},
        within_self(c, t))
    case False{}:
      Equal.cong(
        Bool, Nat,
        b => model.snap_bool(v, c, t, b),
        model.within(v, c, t),
        False{},
        h)

# ===========================================================================
# 5. Hotkey chords
# ===========================================================================

def Laws.hotkey_modifier_commutes(s, a, b):
  match s:
    case model.Mods{+sa, +sc, +ss, +sw}:
      match a b:
        case model.MAlt{} model.MAlt{}:
          {==}
        case model.MAlt{} model.MCtrl{}:
          {==}
        case model.MAlt{} model.MShift{}:
          {==}
        case model.MAlt{} model.MWin{}:
          {==}
        case model.MCtrl{} model.MAlt{}:
          {==}
        case model.MCtrl{} model.MCtrl{}:
          {==}
        case model.MCtrl{} model.MShift{}:
          {==}
        case model.MCtrl{} model.MWin{}:
          {==}
        case model.MShift{} model.MAlt{}:
          {==}
        case model.MShift{} model.MCtrl{}:
          {==}
        case model.MShift{} model.MShift{}:
          {==}
        case model.MShift{} model.MWin{}:
          {==}
        case model.MWin{} model.MAlt{}:
          {==}
        case model.MWin{} model.MCtrl{}:
          {==}
        case model.MWin{} model.MShift{}:
          {==}
        case model.MWin{} model.MWin{}:
          {==}

def Laws.hotkey_modifier_idempotent(s, a):
  match s:
    case model.Mods{+sa, +sc, +ss, +sw}:
      match a:
        case model.MAlt{}:
          {==}
        case model.MCtrl{}:
          {==}
        case model.MShift{}:
          {==}
        case model.MWin{}:
          {==}

def Laws.hotkey_norepeat_always_set(n, s):
  {==}

def Laws.hotkey_key_count_governs_acceptance(n, s):
  {==}

def Laws.hotkey_rejects_zero_keys(s):
  {==}

def Laws.hotkey_rejects_two_or_more_keys(k, s):
  match k:
    case 0n:
      {==}
    case 1n+p:
      {==}

