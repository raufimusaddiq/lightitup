import Base
import ./LAWS.bend as LAWS
import ./model.bend as model

# ===========================================================================
# Shared reasoning helpers
# ===========================================================================

law bool_and_left:
  for a: Bool
  for b: Bool
  for h: {Bool.and(a, b) == True{} : Bool}
  {a == True{} : Bool}

def bool_and_left(a, b, h):
  match a:
    case False{}:
      h
    case True{}:
      {==}

law bool_and_right:
  for a: Bool
  for b: Bool
  for h: {Bool.and(a, b) == True{} : Bool}
  {b == True{} : Bool}

def bool_and_right(a, b, h):
  match a:
    case False{}:
      match b:
        case False{}:
          h
        case True{}:
          {==}
    case True{}:
      h

law bool_both_true:
  for a: Bool
  for b: Bool
  for ha: {a == True{} : Bool}
  for hb: {b == True{} : Bool}
  {Bool.and(a, b) == True{} : Bool}

def bool_both_true(a, b, ha, hb):
  match a:
    case False{}:
      ha
    case True{}:
      match b:
        case False{}:
          hb
        case True{}:
          {==}

law nat_le_refl:
  for n: Nat
  {Nat.is_le(n, n) == True{} : Bool}

def nat_le_refl(n):
  match n:
    case 0n:
      {==}
    case 1n+np:
      nat_le_refl(np)

law nat_zero_le:
  for n: Nat
  {Nat.is_le(0n, n) == True{} : Bool}

def nat_zero_le(n):
  match n:
    case 0n:
      {==}
    case 1n+np:
      {==}

law nat_min_le_l:
  for +a: Nat
  for +b: Nat
  {Nat.is_le(Nat.min(a, b), a) == True{} : Bool}

def nat_min_le_l(a, b):
  match a b:
    case 0n 0n:
      {==}
    case 0n 1n+bp:
      {==}
    case 1n+ap 0n:
      {==}
    case 1n+ap 1n+bp:
      nat_min_le_l(ap, bp)

law nat_min_le_r:
  for +a: Nat
  for +b: Nat
  {Nat.is_le(Nat.min(a, b), b) == True{} : Bool}

def nat_min_le_r(a, b):
  match a b:
    case 0n 0n:
      {==}
    case 0n 1n+bp:
      {==}
    case 1n+ap 0n:
      {==}
    case 1n+ap 1n+bp:
      nat_min_le_r(ap, bp)

law nat_le_max_l:
  for +a: Nat
  for +b: Nat
  {Nat.is_le(a, Nat.max(a, b)) == True{} : Bool}

def nat_le_max_l(a, b):
  match a b:
    case 0n 0n:
      {==}
    case 0n 1n+bp:
      {==}
    case 1n+ap 0n:
      nat_le_refl(1n+ap)
    case 1n+ap 1n+bp:
      nat_le_max_l(ap, bp)

law nat_le_max_r:
  for +a: Nat
  for +b: Nat
  {Nat.is_le(b, Nat.max(a, b)) == True{} : Bool}

def nat_le_max_r(a, b):
  match a b:
    case 0n 0n:
      {==}
    case 0n 1n+bp:
      nat_le_refl(1n+bp)
    case 1n+ap 0n:
      {==}
    case 1n+ap 1n+bp:
      nat_le_max_r(ap, bp)

# ===========================================================================
# Proof-relevant Nat order used by the bounding-box laws
# ===========================================================================

def le_refl(n: Nat) -> model.le(n, n):
  match n:
    case 0n:
      Unit{}
    case 1n+np:
      le_refl(np)

def le_trans(a: Nat, b: Nat, c: Nat, h1: model.le(a, b), h2: model.le(b, c)) -> model.le(a, c):
  match a:
    case 0n:
      Unit{}
    case 1n+ap:
      match b:
        case 0n:
          match h1:
        case 1n+bp:
          match c:
            case 0n:
              match h2:
            case 1n+cp:
              le_trans(ap, bp, cp, h1, h2)

def le_min_l(a: Nat, b: Nat) -> model.le(Nat.min(a, b), a):
  match a b:
    case 0n 0n:
      Unit{}
    case 0n 1n+bp:
      Unit{}
    case 1n+ap 0n:
      Unit{}
    case 1n+ap 1n+bp:
      le_min_l(ap, bp)

def le_min_r(a: Nat, b: Nat) -> model.le(Nat.min(a, b), b):
  match a b:
    case 0n 0n:
      Unit{}
    case 0n 1n+bp:
      Unit{}
    case 1n+ap 0n:
      Unit{}
    case 1n+ap 1n+bp:
      le_min_r(ap, bp)

def le_max_l(a: Nat, b: Nat) -> model.le(a, Nat.max(a, b)):
  match a b:
    case 0n 0n:
      Unit{}
    case 0n 1n+bp:
      Unit{}
    case 1n+ap 0n:
      le_refl(1n+ap)
    case 1n+ap 1n+bp:
      le_max_l(ap, bp)

def le_max_r(a: Nat, b: Nat) -> model.le(b, Nat.max(a, b)):
  match a b:
    case 0n 0n:
      Unit{}
    case 0n 1n+bp:
      le_refl(1n+bp)
    case 1n+ap 0n:
      Unit{}
    case 1n+ap 1n+bp:
      le_max_r(ap, bp)

# ===========================================================================
# SVG bounding box
# ===========================================================================

def bbox_pt_sound(p: model.Pt) -> model.sound(model.bbox_pt(p)):
  match p:
    case model.Pt{x, y}:
      (le_refl(x), le_refl(y))

def inside_pt_self(p: model.Pt) -> model.inside(p, model.bbox_pt(p)):
  match p:
    case model.Pt{+x, +y}:
      (le_refl(x), (le_refl(x), (le_refl(y), le_refl(y))))

def join_preserves_left(
  +p: model.Pt,
  a: model.BBox,
  b: model.BBox,
  h: model.inside(p, a)
) -> model.inside(p, model.bbox_join(a, b)):
  match p:
    case model.Pt{+px, +py}:
      match a:
        case model.BBox{+ax0, +ay0, +ax1, +ay1}:
          match b:
            case model.BBox{+bx0, +by0, +bx1, +by1}:
              (hxlo, (hxhi, (hylo, hyhi))) = h
              (
                le_trans(Nat.min(ax0, bx0), ax0, px, le_min_l(ax0, bx0), hxlo),
                (
                  le_trans(px, ax1, Nat.max(ax1, bx1), hxhi, le_max_l(ax1, bx1)),
                  (
                    le_trans(Nat.min(ay0, by0), ay0, py, le_min_l(ay0, by0), hylo),
                    le_trans(py, ay1, Nat.max(ay1, by1), hyhi, le_max_l(ay1, by1))
                  )
                )
              )

def join_preserves_right(
  +p: model.Pt,
  a: model.BBox,
  b: model.BBox,
  h: model.inside(p, b)
) -> model.inside(p, model.bbox_join(a, b)):
  match p:
    case model.Pt{+px, +py}:
      match a:
        case model.BBox{+ax0, +ay0, +ax1, +ay1}:
          match b:
            case model.BBox{+bx0, +by0, +bx1, +by1}:
              (hxlo, (hxhi, (hylo, hyhi))) = h
              (
                le_trans(Nat.min(ax0, bx0), bx0, px, le_min_r(ax0, bx0), hxlo),
                (
                  le_trans(px, bx1, Nat.max(ax1, bx1), hxhi, le_max_r(ax1, bx1)),
                  (
                    le_trans(Nat.min(ay0, by0), by0, py, le_min_r(ay0, by0), hylo),
                    le_trans(py, by1, Nat.max(ay1, by1), hyhi, le_max_r(ay1, by1))
                  )
                )
              )

def join_sound(
  a: model.BBox,
  b: model.BBox,
  ha: model.sound(a),
  hb: model.sound(b)
) -> model.sound(model.bbox_join(a, b)):
  match a:
    case model.BBox{+ax0, +ay0, +ax1, +ay1}:
      match b:
        case model.BBox{+bx0, +by0, +bx1, +by1}:
          (hax, hay) = ha
          (hbx, hby) = hb
          (
            le_trans(
              Nat.min(ax0, bx0),
              ax0,
              Nat.max(ax1, bx1),
              le_min_l(ax0, bx0),
              le_trans(ax0, ax1, Nat.max(ax1, bx1), hax, le_max_l(ax1, bx1))
            ),
            le_trans(
              Nat.min(ay0, by0),
              ay0,
              Nat.max(ay1, by1),
              le_min_l(ay0, by0),
              le_trans(ay0, ay1, Nat.max(ay1, by1), hay, le_max_l(ay1, by1))
            )
          )

def all_inside_monotone_right(
  ps: model.PtList,
  +a: model.BBox,
  +b: model.BBox,
  h: model.all_inside(ps, b)
) -> model.all_inside(ps, model.bbox_join(a, b)):
  match ps:
    case model.PNil{}:
      Unit{}
    case model.POne{p}:
      join_preserves_right(p, a, b, h)
    case model.PCons{p, rest}:
      (h1, h2) = h
      (
        join_preserves_right(p, a, b, h1),
        all_inside_monotone_right(rest, a, b, h2)
      )

def sound_list(ps: model.PtList) -> model.sound(model.list_box(ps)):
  match ps:
    case model.PNil{}:
      (Unit{}, Unit{})
    case model.POne{p}:
      bbox_pt_sound(p)
    case model.PCons{+p, +rest}:
      join_sound(model.bbox_pt(p), model.list_box(rest), bbox_pt_sound(p), sound_list(rest))

def contains_list(ps: model.PtList) -> model.all_inside(ps, model.list_box(ps)):
  match ps:
    case model.PNil{}:
      Unit{}
    case model.POne{p}:
      inside_pt_self(p)
    case model.PCons{+p, +rest}:
      (
        join_preserves_left(p, model.bbox_pt(p), model.list_box(rest), inside_pt_self(p)),
        all_inside_monotone_right(rest, model.bbox_pt(p), model.list_box(rest), contains_list(rest))
      )

def LAWS.bbox_sound(ps):
  sound_list(ps)

def LAWS.bbox_contains_all_endpoints(ps):
  contains_list(ps)

def LAWS.bbox_empty_fallback(n):
  {==}

# ===========================================================================
# SVG command semantics
# ===========================================================================

def LAWS.relative_equals_absolute_line(x, y, dx, dy):
  {==}

def LAWS.move_implicit_line(s, x, y):
  match s:
    case model.PState{cx, cy, sx, sy, last, out}:
      {==}

def LAWS.close_resets_current(s):
  match s:
    case model.PState{cx, cy, sx, sy, last, out}:
      {==}

def LAWS.smooth_cubic_updates_current(s, x2, y2, x, y):
  match s:
    case model.PState{cx, cy, sx, sy, last, out}:
      {==}

def LAWS.smooth_cubic_emits(s, x2, y2, x, y):
  match s:
    case model.PState{cx, cy, sx, sy, last, out}:
      {==}

def LAWS.smooth_quad_updates_current(s, x, y):
  match s:
    case model.PState{cx, cy, sx, sy, last, out}:
      {==}

def LAWS.smooth_quad_emits(s, x, y):
  match s:
    case model.PState{cx, cy, sx, sy, last, out}:
      {==}

def LAWS.fit_x_stays_inside_dest(x, dst, scale):
  nat_min_le_r(Nat.mul(x, scale), dst)

def LAWS.fit_y_stays_inside_dest(y, dst, scale):
  nat_min_le_r(Nat.mul(y, scale), dst)

# ===========================================================================
# Spring integrator
# ===========================================================================

def LAWS.spring_fixed_point_preserved(t):
  {==}

def LAWS.spring_fixed_point_inactive(t):
  {==}

def LAWS.spring_translation_equivariant(t, d, u, c):
  {==}

def LAWS.recover_velocity_zero(v, t):
  match t:
    case model.NFin{m}:
      {==}
    case model.NNaN{}:
      {==}
    case model.NInf{}:
      {==}

def LAWS.recover_value_target_or_zero(v, t):
  match t:
    case model.NFin{m}:
      {==}
    case model.NNaN{}:
      {==}
    case model.NInf{}:
      {==}

def LAWS.recover_returns_inactive(v, t):
  match t:
    case model.NFin{m}:
      {==}
    case model.NNaN{}:
      {==}
    case model.NInf{}:
      {==}

def LAWS.step_agrees_with_channel_active(s):
  {==}

def LAWS.animator_active_agrees_with_step(a):
  match a:
    case model.Anim{o, s, w, h, g}:
      {==}

# ===========================================================================
# Step-and-apply clamping
# ===========================================================================

law nat_min_zero:
  for n: Nat
  {Nat.is_le(Nat.min(n, 0n), 0n) == True{} : Bool}

def nat_min_zero(n):
  match n:
    case 0n:
      {==}
    case 1n+np:
      {==}

law clamp01_le_one:
  for n: Nat
  {Nat.is_le(model.clamp01(n), 1n) == True{} : Bool}

def clamp01_le_one(n):
  match n:
    case 0n:
      {==}
    case 1n+np:
      nat_min_zero(np)

def LAWS.opacity_clamped(n):
  bool_both_true(
    Nat.is_le(0n, model.clamp01(n)),
    Nat.is_le(model.clamp01(n), 1n),
    nat_zero_le(model.clamp01(n)),
    clamp01_le_one(n)
  )

def LAWS.width_nonnegative(a):
  match a:
    case model.IZero{}:
      {==}
    case model.IPos{n}:
      {==}
    case model.INeg{n}:
      {==}

def LAWS.height_nonnegative(a):
  match a:
    case model.IZero{}:
      {==}
    case model.IPos{n}:
      {==}
    case model.INeg{n}:
      {==}

def LAWS.bg_rgba_clamped(c):
  match c:
    case model.Rgba{+r, +g, +b, +a}:
      bool_both_true(
        Nat.is_le(model.clamp01(r), 1n),
        Bool.and(
          Nat.is_le(model.clamp01(g), 1n),
          Bool.and(Nat.is_le(model.clamp01(b), 1n), Nat.is_le(model.clamp01(a), 1n))
        ),
        clamp01_le_one(r),
        bool_both_true(
          Nat.is_le(model.clamp01(g), 1n),
          Bool.and(Nat.is_le(model.clamp01(b), 1n), Nat.is_le(model.clamp01(a), 1n)),
          clamp01_le_one(g),
          bool_both_true(
            Nat.is_le(model.clamp01(b), 1n),
            Nat.is_le(model.clamp01(a), 1n),
            clamp01_le_one(b),
            clamp01_le_one(a)
          )
        )
      )
