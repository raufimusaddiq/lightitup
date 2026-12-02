import Base
import ./LAWS.bend as LAWS
import ./model.bend as model

# ===========================================================================
# Shared arithmetic reasoning helpers
# ===========================================================================

# ----- Nat order -----------------------------------------------------------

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

# If a <= b and a <= c then a <= min(b, c).
def le_min_intro(a: Nat, b: Nat, c: Nat, hb: model.le(a, b), hc: model.le(a, c)) -> model.le(a, Nat.min(b, c)):
  match a:
    case 0n:
      Unit{}
    case 1n+ap:
      match b:
        case 0n:
          match hb:
        case 1n+bp:
          match c:
            case 0n:
              match hc:
            case 1n+cp:
              le_min_intro(ap, bp, cp, hb, hc)

# ----- Nat min / max algebra ----------------------------------------------

def nat_min_comm(a: Nat, b: Nat) -> {Nat.min(a, b) == Nat.min(b, a) : Nat}:
  match a b:
    case 0n 0n:
      {==}
    case 0n 1n+bp:
      {==}
    case 1n+ap 0n:
      {==}
    case 1n+ap 1n+bp:
      %nat_min_comm(ap, bp) : {1n+Nat.min(ap, bp) == 1n+_ : Nat}
      {==}

def nat_min_assoc(a: Nat, b: Nat, c: Nat) -> {Nat.min(Nat.min(a, b), c) == Nat.min(a, Nat.min(b, c)) : Nat}:
  match a b c:
    case 0n _ _:
      {==}
    case 1n+ap 0n _:
      {==}
    case 1n+ap 1n+bp 0n:
      {==}
    case 1n+ap 1n+bp 1n+cp:
      %nat_min_assoc(ap, bp, cp) : {1n+Nat.min(Nat.min(ap, bp), cp) == 1n+_ : Nat}
      {==}

def nat_min_idem(a: Nat) -> {Nat.min(a, a) == a : Nat}:
  match a:
    case 0n:
      {==}
    case 1n+ap:
      %nat_min_idem(ap) : {1n+Nat.min(ap, ap) == 1n+_ : Nat}
      {==}

def nat_max_comm(a: Nat, b: Nat) -> {Nat.max(a, b) == Nat.max(b, a) : Nat}:
  match a b:
    case 0n 0n:
      {==}
    case 0n 1n+bp:
      {==}
    case 1n+ap 0n:
      {==}
    case 1n+ap 1n+bp:
      %nat_max_comm(ap, bp) : {1n+Nat.max(ap, bp) == 1n+_ : Nat}
      {==}

def nat_max_assoc(a: Nat, b: Nat, c: Nat) -> {Nat.max(Nat.max(a, b), c) == Nat.max(a, Nat.max(b, c)) : Nat}:
  match a b c:
    case 0n 0n _:
      {==}
    case 0n 1n+bp 0n:
      {==}
    case 0n 1n+bp 1n+cp:
      {==}
    case 1n+ap 0n 0n:
      {==}
    case 1n+ap 0n 1n+cp:
      {==}
    case 1n+ap 1n+bp 0n:
      {==}
    case 1n+ap 1n+bp 1n+cp:
      %nat_max_assoc(ap, bp, cp) : {1n+Nat.max(Nat.max(ap, bp), cp) == 1n+_ : Nat}
      {==}

def nat_max_idem(a: Nat) -> {Nat.max(a, a) == a : Nat}:
  match a:
    case 0n:
      {==}
    case 1n+ap:
      %nat_max_idem(ap) : {1n+Nat.max(ap, ap) == 1n+_ : Nat}
      {==}

# ----- Nat add / mul base lemmas ------------------------------------------

law nat_add_zero:
  for +a: Nat
  {Nat.add(a, 0n) == a : Nat}

def nat_add_zero(a):
  match a:
    case 0n:
      {==}
    case 1n+np:
      %nat_add_zero(np) : {1n+Nat.add(np, 0n) == 1n+_ : Nat}
      {==}

def nat_add_add_zero(a: Nat) -> {Nat.add(Nat.add(a, 0n), 0n) == a : Nat}:
  match a:
    case 0n:
      {==}
    case 1n+np:
      %nat_add_add_zero(np) : {1n+Nat.add(Nat.add(np, 0n), 0n) == 1n+_ : Nat}
      {==}

def nat_mul_one(a: Nat) -> {Nat.mul(a, 1n) == a : Nat}:
  match a:
    case 0n:
      {==}
    case 1n+np:
      %nat_mul_one(np) : {Nat.add(1n, Nat.mul(np, 1n)) == Nat.add(1n, _) : Nat}
      {==}

def nat_mul_zero(a: Nat) -> {Nat.mul(a, 0n) == 0n : Nat}:
  match a:
    case 0n:
      {==}
    case 1n+np:
      nat_mul_zero(np)

def eq_sym_nat(+a: Nat, +b: Nat, e: {a == b : Nat}) -> {b == a : Nat}:
  %e : {_ == a : Nat}
  {==}

def mul_one_zero_add(+a: Nat, +b: Nat) -> {Nat.add(Nat.mul(a, 1n), Nat.mul(b, 0n)) == a : Nat}:
  %eq_sym_nat(Nat.mul(a, 1n), a, nat_mul_one(a)) : {Nat.add(_, Nat.mul(b, 0n)) == a : Nat}
  %eq_sym_nat(Nat.mul(b, 0n), 0n, nat_mul_zero(b)) : {Nat.add(a, _) == a : Nat}
  nat_add_zero(a)

def zero_one_add(+a: Nat, +b: Nat) -> {Nat.add(Nat.mul(a, 0n), Nat.mul(b, 1n)) == b : Nat}:
  %eq_sym_nat(Nat.mul(a, 0n), 0n, nat_mul_zero(a)) : {Nat.add(_, Nat.mul(b, 1n)) == b : Nat}
  %eq_sym_nat(Nat.mul(b, 1n), b, nat_mul_one(b)) : {_ == b : Nat}
  {==}

# ===========================================================================
# AABB join-semilattice
# ===========================================================================

def LAWS.aabb_union_commutative(a, b):
  match a:
    case model.Box{ax0, ay0, az0, ax1, ay1, az1}:
      match b:
        case model.Box{bx0, by0, bz0, bx1, by1, bz1}:
          (
            nat_min_comm(ax0, bx0),
            (
              nat_min_comm(ay0, by0),
              (
                nat_min_comm(az0, bz0),
                (
                  nat_max_comm(ax1, bx1),
                  (nat_max_comm(ay1, by1), nat_max_comm(az1, bz1))
                )
              )
            )
          )

def LAWS.aabb_union_associative(a, b, c):
  match a:
    case model.Box{ax0, ay0, az0, ax1, ay1, az1}:
      match b:
        case model.Box{bx0, by0, bz0, bx1, by1, bz1}:
          match c:
            case model.Box{cx0, cy0, cz0, cx1, cy1, cz1}:
              (
                nat_min_assoc(ax0, bx0, cx0),
                (
                  nat_min_assoc(ay0, by0, cy0),
                  (
                    nat_min_assoc(az0, bz0, cz0),
                    (
                      nat_max_assoc(ax1, bx1, cx1),
                      (
                        nat_max_assoc(ay1, by1, cy1),
                        nat_max_assoc(az1, bz1, cz1)
                      )
                    )
                  )
                )
              )

def LAWS.aabb_union_idempotent(a):
  match a:
    case model.Box{ax0, ay0, az0, ax1, ay1, az1}:
      (
        nat_min_idem(ax0),
        (
          nat_min_idem(ay0),
          (
            nat_min_idem(az0),
            (nat_max_idem(ax1), (nat_max_idem(ay1), nat_max_idem(az1)))
          )
        )
      )

def LAWS.aabb_union_contains_left(a, b):
  match a:
    case model.Box{ax0, ay0, az0, ax1, ay1, az1}:
      match b:
        case model.Box{bx0, by0, bz0, bx1, by1, bz1}:
          (
            le_min_l(ax0, bx0),
            (
              le_max_l(ax1, bx1),
              (
                le_min_l(ay0, by0),
                (
                  le_max_l(ay1, by1),
                  (le_min_l(az0, bz0), le_max_l(az1, bz1))
                )
              )
            )
          )

def LAWS.aabb_union_contains_right(a, b):
  match a:
    case model.Box{ax0, ay0, az0, ax1, ay1, az1}:
      match b:
        case model.Box{bx0, by0, bz0, bx1, by1, bz1}:
          (
            le_min_r(ax0, bx0),
            (
              le_max_r(ax1, bx1),
              (
                le_min_r(ay0, by0),
                (
                  le_max_r(ay1, by1),
                  (le_min_r(az0, bz0), le_max_r(az1, bz1))
                )
              )
            )
          )

# ===========================================================================
# Matrix identity laws
# ===========================================================================

def LAWS.mat2_identity_left(m):
  match m:
    case model.M2{+a00, +a01, +a10, +a11}:
      (
        nat_add_add_zero(a00),
        (nat_add_add_zero(a01), (nat_add_zero(a10), nat_add_zero(a11)))
      )

def LAWS.mat2_identity_right(m):
  match m:
    case model.M2{+a00, +a01, +a10, +a11}:
      (
        mul_one_zero_add(a00, a01),
        (zero_one_add(a00, a01), (mul_one_zero_add(a10, a11), zero_one_add(a10, a11)))
      )

# ===========================================================================
# Determinant guard
# ===========================================================================

def LAWS.inverse_nan_is_identity(n):
  {==}

def LAWS.inverse_inf_is_identity(n, neg):
  {==}

def LAWS.inverse_tiny_det_is_identity(n):
  {==}

def LAWS.inverse_never_undefined(d):
  match d:
    case model.DFinite{m}:
      {==}
    case model.DSmall{m}:
      {==}
    case model.DNaN{}:
      {==}
    case model.DInf{neg}:
      {==}

# ===========================================================================
# Orbit camera
# ===========================================================================

def LAWS.orbit_pitch_clamped(p):
  (Unit{}, le_min_r(p, 154n))

def LAWS.orbit_distance_clamped(d):
  (le_min_intro(15n, Nat.max(d, 15n), 20000n, le_max_r(d, 15n), Unit{}), le_min_r(Nat.max(d, 15n), 20000n))

def LAWS.orbit_zoom_clamped(old, steps):
  LAWS.orbit_distance_clamped(model.zoom_dist(old, steps))

def LAWS.orbit_drag_nan_x_noop(o, dy):
  match o:
    case model.OS{yaw, pitch, dist}:
      {==}

def LAWS.orbit_drag_nan_y_noop(o, dx):
  match o:
    case model.OS{yaw, pitch, dist}:
      match dx:
        case model.NFin{ax}:
          {==}
        case model.NNaN{}:
          {==}
        case model.NInf{}:
          {==}

def LAWS.orbit_drag_inf_x_noop(o, dy):
  match o:
    case model.OS{yaw, pitch, dist}:
      {==}

def LAWS.orbit_drag_inf_y_noop(o, dx):
  match o:
    case model.OS{yaw, pitch, dist}:
      match dx:
        case model.NFin{ax}:
          {==}
        case model.NNaN{}:
          {==}
        case model.NInf{}:
          {==}

def LAWS.orbit_round_trip(c):
  match c:
    case model.Cam{tx, ty, tz, ux, uy, uz, dist}:
      {==}

# ===========================================================================
# Picking and culling soundness
# ===========================================================================

# ----- 3D bounding-box machinery ------------------------------------------

def box_pt_sound(p: model.Pt) -> model.box_sound(model.bbox_pt(p)):
  match p:
    case model.Pt{x, y, z}:
      (le_refl(x), (le_refl(y), le_refl(z)))

def inside_pt_self(p: model.Pt) -> model.pt_inside_box(p, model.bbox_pt(p)):
  match p:
    case model.Pt{+x, +y, +z}:
      (le_refl(x), (le_refl(x), (le_refl(y), (le_refl(y), (le_refl(z), le_refl(z))))))

def join_preserves_left(
  +p: model.Pt,
  a: model.Box,
  b: model.Box,
  h: model.pt_inside_box(p, a)
) -> model.pt_inside_box(p, model.box_union(a, b)):
  match p:
    case model.Pt{+px, +py, +pz}:
      match a:
        case model.Box{+ax0, +ay0, +az0, +ax1, +ay1, +az1}:
          match b:
            case model.Box{+bx0, +by0, +bz0, +bx1, +by1, +bz1}:
              (hx0, (hx1, (hy0, (hy1, (hz0, hz1))))) = h
              (
                le_trans(Nat.min(ax0, bx0), ax0, px, le_min_l(ax0, bx0), hx0),
                (
                  le_trans(px, ax1, Nat.max(ax1, bx1), hx1, le_max_l(ax1, bx1)),
                  (
                    le_trans(Nat.min(ay0, by0), ay0, py, le_min_l(ay0, by0), hy0),
                    (
                      le_trans(py, ay1, Nat.max(ay1, by1), hy1, le_max_l(ay1, by1)),
                      (
                        le_trans(Nat.min(az0, bz0), az0, pz, le_min_l(az0, bz0), hz0),
                        le_trans(pz, az1, Nat.max(az1, bz1), hz1, le_max_l(az1, bz1))
                      )
                    )
                  )
                )
              )

def join_preserves_right(
  +p: model.Pt,
  a: model.Box,
  b: model.Box,
  h: model.pt_inside_box(p, b)
) -> model.pt_inside_box(p, model.box_union(a, b)):
  match p:
    case model.Pt{+px, +py, +pz}:
      match a:
        case model.Box{+ax0, +ay0, +az0, +ax1, +ay1, +az1}:
          match b:
            case model.Box{+bx0, +by0, +bz0, +bx1, +by1, +bz1}:
              (hx0, (hx1, (hy0, (hy1, (hz0, hz1))))) = h
              (
                le_trans(Nat.min(ax0, bx0), bx0, px, le_min_r(ax0, bx0), hx0),
                (
                  le_trans(px, bx1, Nat.max(ax1, bx1), hx1, le_max_r(ax1, bx1)),
                  (
                    le_trans(Nat.min(ay0, by0), by0, py, le_min_r(ay0, by0), hy0),
                    (
                      le_trans(py, by1, Nat.max(ay1, by1), hy1, le_max_r(ay1, by1)),
                      (
                        le_trans(Nat.min(az0, bz0), bz0, pz, le_min_r(az0, bz0), hz0),
                        le_trans(pz, bz1, Nat.max(az1, bz1), hz1, le_max_r(az1, bz1))
                      )
                    )
                  )
                )
              )

def join_sound(
  a: model.Box,
  b: model.Box,
  ha: model.box_sound(a),
  hb: model.box_sound(b)
) -> model.box_sound(model.box_union(a, b)):
  match a:
    case model.Box{+ax0, +ay0, +az0, +ax1, +ay1, +az1}:
      match b:
        case model.Box{+bx0, +by0, +bz0, +bx1, +by1, +bz1}:
          (hax, (hay, haz)) = ha
          (hbx, (hby, hbz)) = hb
          (
            le_trans(
              Nat.min(ax0, bx0),
              ax0,
              Nat.max(ax1, bx1),
              le_min_l(ax0, bx0),
              le_trans(ax0, ax1, Nat.max(ax1, bx1), hax, le_max_l(ax1, bx1))
            ),
            (
              le_trans(
                Nat.min(ay0, by0),
                ay0,
                Nat.max(ay1, by1),
                le_min_l(ay0, by0),
                le_trans(ay0, ay1, Nat.max(ay1, by1), hay, le_max_l(ay1, by1))
              ),
              le_trans(
                Nat.min(az0, bz0),
                az0,
                Nat.max(az1, bz1),
                le_min_l(az0, bz0),
                le_trans(az0, az1, Nat.max(az1, bz1), haz, le_max_l(az1, bz1))
              )
            )
          )

def all_inside_monotone_right(
  ps: model.PtList,
  +a: model.Box,
  +b: model.Box,
  h: model.all_inside(ps, b)
) -> model.all_inside(ps, model.box_union(a, b)):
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

def sound_list(ps: model.PtList) -> model.box_sound(model.list_box(ps)):
  match ps:
    case model.PNil{}:
      (Unit{}, (Unit{}, Unit{}))
    case model.POne{p}:
      box_pt_sound(p)
    case model.PCons{+p, +rest}:
      join_sound(model.bbox_pt(p), model.list_box(rest), box_pt_sound(p), sound_list(rest))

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

def inside_nth4(
  +v0: model.Pt,
  +v1: model.Pt,
  +v2: model.Pt,
  +hit: model.Pt,
  h: model.all_inside(
    model.PCons{v0, model.PCons{v1, model.PCons{v2, model.POne{hit}}}},
    model.list_box(model.PCons{v0, model.PCons{v1, model.PCons{v2, model.POne{hit}}}})
  )
) -> model.pt_inside_box(hit, model.list_box(model.PCons{v0, model.PCons{v1, model.PCons{v2, model.POne{hit}}}})):
  (h0, (h1, (h2, h3))) = h
  h3

def tri_hit_inside(t: model.Tri) -> model.pt_inside_box(model.tri_hit(t), model.tri_aabb(t)):
  match t:
    case model.Tri{+v0, +v1, +v2, +hit, _}:
      inside_nth4(
        v0,
        v1,
        v2,
        hit,
        contains_list(model.PCons{v0, model.PCons{v1, model.PCons{v2, model.POne{hit}}}})
      )

def LAWS.tri_aabb_contains_points(t):
  contains_list(model.tri_pts(t))

def LAWS.ray_aabb_never_false_culls(t, max_t, ht):
  (tri_hit_inside(t), ht)

def LAWS.reverse_ray_misses(t):
  {==}

# ----- Closest-hit fold ---------------------------------------------------

def le_all_weaken_min(
  +a: Nat,
  +b: Nat,
  hl: model.HitList,
  h: model.le_all(b, hl)
) -> model.le_all(Nat.min(a, b), hl):
  match hl:
    case model.HNil{}:
      Unit{}
    case model.HCons{d, rest}:
      (h1, h2) = h
      (
        le_trans(Nat.min(a, b), b, d, le_min_r(a, b), h1),
        le_all_weaken_min(a, b, rest, h2)
      )

def LAWS.pick_selects_closest(hl):
  match hl:
    case model.HNil{}:
      Unit{}
    case model.HCons{+d, +rest}:
      (
        le_min_l(d, model.min_hit(rest)),
        le_all_weaken_min(d, model.min_hit(rest), rest, LAWS.pick_selects_closest(rest))
      )
# ===========================================================================
# Shadow projections
# ===========================================================================

def ndc_le_max(v: Nat, e: model.Ext) -> model.le(model.ndc(v, e), 200n):
  match e:
    case model.Ext{lo, hi}:
      le_min_r(Nat.sub(v, lo), 200n)

def ndc_z_le_max(v: Nat, e: model.Ext) -> model.le(model.ndc_z(v, e), 100n):
  match e:
    case model.Ext{lo, hi}:
      le_min_r(Nat.sub(v, lo), 100n)

def LAWS.shadow_ndc_in_unit(v, e):
  (Unit{}, ndc_le_max(v, e))

def LAWS.shadow_depth_in_unit(v, e):
  (Unit{}, ndc_z_le_max(v, e))

def LAWS.shadow_ortho_corners_in_ndc(x, y, z, ex, ey, ez):
  (LAWS.shadow_ndc_in_unit(x, ex), (LAWS.shadow_ndc_in_unit(y, ey), LAWS.shadow_depth_in_unit(z, ez)))

def LAWS.spot_angle_finite(a):
  (Unit{}, le_min_r(a, 1800n))

def LAWS.spot_angle_nonfinite_safe(n, m):
  match n:
    case model.NFin{an}:
      match m:
        case model.NFin{am}:
          (Unit{}, le_min_r(am, 1800n))
        case model.NNaN{}:
          (Unit{}, Unit{})
        case model.NInf{}:
          (Unit{}, Unit{})
    case model.NNaN{}:
      match m:
        case model.NFin{am}:
          (Unit{}, le_min_r(am, 1800n))
        case model.NNaN{}:
          (Unit{}, Unit{})
        case model.NInf{}:
          (Unit{}, Unit{})
    case model.NInf{}:
      match m:
        case model.NFin{am}:
          (Unit{}, le_min_r(am, 1800n))
        case model.NNaN{}:
          (Unit{}, Unit{})
        case model.NInf{}:
          (Unit{}, Unit{})

def LAWS.spot_coords_nonfinite_safe(n, m):
  (Unit{}, Unit{})
