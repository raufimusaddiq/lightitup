import Base

# ---------------------------------------------------------------------------
# T-9 formal model: 3D camera matrices, AABB lattice, orbit camera bounds,
# ray picking / culling and shadow projection invariants.
#
# Floats in the Rust renderer are modelled by exact integer carriers (Nats for
# magnitudes / fixed-point quantities, Int for signed scalars). The laws in
# LAWS.bend are universally quantified over these carriers; PROOF.bend checks
# them mechanically.
# ---------------------------------------------------------------------------

# ===========================================================================
# 3D axis-aligned bounding boxes: join-semilattice
# ===========================================================================

type Pt is Data:
  Pt{x: Nat, y: Nat, z: Nat}

type Box is Data:
  Box{x0: Nat, y0: Nat, z0: Nat, x1: Nat, y1: Nat, z1: Nat}

def bbox_pt(p: Pt) -> Box:
  match p:
    case Pt{+x, +y, +z}:
      Box{x, y, z, x, y, z}

def box_union(a: Box, b: Box) -> Box:
  match a:
    case Box{+ax0, +ay0, +az0, ax1, ay1, az1}:
      match b:
        case Box{bx0, by0, bz0, bx1, by1, bz1}:
          Box{
            Nat.min(ax0, bx0),
            Nat.min(ay0, by0),
            Nat.min(az0, bz0),
            Nat.max(ax1, bx1),
            Nat.max(ay1, by1),
            Nat.max(az1, bz1)
          }

# Proof-relevant pointwise equality of boxes.
def box_eq(a: Box, b: Box) -> Type:
  match a:
    case Box{+ax0, +ay0, +az0, ax1, ay1, az1}:
      match b:
        case Box{bx0, by0, bz0, bx1, by1, bz1}:
          {ax0 == bx0 : Nat} & (
            {ay0 == by0 : Nat} & (
              {az0 == bz0 : Nat} & (
                {ax1 == bx1 : Nat} & (
                  {ay1 == by1 : Nat} & {az1 == bz1 : Nat}
                )
              )
            )
          )

# Proof-relevant Nat order: `le(a, b)` is inhabited by `Unit` iff a <= b.
def le(a: Nat, b: Nat) -> Type:
  match a:
    case 0n:
      Unit
    case 1n+ap:
      match b:
        case 0n:
          Empty
        case 1n+bp:
          le(ap, bp)

# `a` lies inside box `b`.
def pt_inside_box(p: Pt, b: Box) -> Type:
  match p:
    case Pt{+px, +py, +pz}:
      match b:
        case Box{x0, y0, z0, x1, y1, z1}:
          le(x0, px) & (
            le(px, x1) & (
              le(y0, py) & (
                le(py, y1) & (le(z0, pz) & le(pz, z1))
              )
            )
          )

# Box `a` lies inside box `b` (all six faces ordered).
def box_inside(a: Box, b: Box) -> Type:
  match a:
    case Box{+ax0, +ay0, +az0, ax1, ay1, az1}:
      match b:
        case Box{bx0, by0, bz0, bx1, by1, bz1}:
          le(bx0, ax0) & (
            le(ax1, bx1) & (
              le(by0, ay0) & (
                le(ay1, by1) & (le(bz0, az0) & le(az1, bz1))
              )
            )
          )

# ===========================================================================
# Matrix algebra: 2x2 Nat matrix (same square-matrix identity argument the
# 4x4 `M4` code uses), plus the determinant guard of `mat4_inverse`.
# ===========================================================================

type Mat2 is Data:
  M2{a00: Nat, a01: Nat, a10: Nat, a11: Nat}

def mat2_ident() -> Mat2:
  M2{1n, 0n, 0n, 1n}

def mat2_mul(a: Mat2, b: Mat2) -> Mat2:
  match a:
    case M2{+a00, +a01, +a10, +a11}:
      match b:
        case M2{+b00, +b01, +b10, +b11}:
          M2{
            Nat.add(Nat.mul(a00, b00), Nat.mul(a01, b10)),
            Nat.add(Nat.mul(a00, b01), Nat.mul(a01, b11)),
            Nat.add(Nat.mul(a10, b00), Nat.mul(a11, b10)),
            Nat.add(Nat.mul(a10, b01), Nat.mul(a11, b11))
          }

def mat2_eq(a: Mat2, b: Mat2) -> Type:
  match a:
    case M2{a00, a01, a10, a11}:
      match b:
        case M2{b00, b01, b10, b11}:
          {a00 == b00 : Nat} & (
            {a01 == b01 : Nat} & ({a10 == b10 : Nat} & {a11 == b11 : Nat})
          )

# Determinant classification used by the `mat4_inverse` guard.
type Det is Data:
  DFinite{m: Nat}
  DSmall{m: Nat}
  DNaN{}
  DInf{neg: Bool}

type Inv is Data:
  IIdent{}
  IFinite{}

def mat4_inverse_model(d: Det) -> Inv:
  match d:
    case DFinite{m}:
      IFinite{}
    case DSmall{m}:
      IIdent{}
    case DNaN{}:
      IIdent{}
    case DInf{neg}:
      IIdent{}

def inv_is_defined(r: Inv) -> Bool:
  match r:
    case IIdent{}:
      True{}
    case IFinite{}:
      True{}

# ===========================================================================
# Orbit camera: pitch / distance clamping, non-finite no-ops, spherical
# round-trip. Angles and distances are fixed-point Nats.
# ===========================================================================

def clamp_pitch(n: Nat) -> Nat:
  Nat.min(n, 154n)

def clamp_dist(n: Nat) -> Nat:
  Nat.min(Nat.max(n, 15n), 20000n)

type Num is Data:
  NFin{n: Nat}
  NNaN{}
  NInf{}

type OrbitState is Data:
  OS{yaw: Nat, pitch: Nat, dist: Nat}

def drag(o: OrbitState, dx: Num, dy: Num) -> OrbitState:
  match o:
    case OS{yaw, pitch, dist}:
      match dx:
        case NFin{ax}:
          match dy:
            case NFin{ay}:
              OS{Nat.add(yaw, ax), clamp_pitch(Nat.add(pitch, ay)), dist}
            case NNaN{}:
              OS{yaw, pitch, dist}
            case NInf{}:
              OS{yaw, pitch, dist}
        case NNaN{}:
          OS{yaw, pitch, dist}
        case NInf{}:
          OS{yaw, pitch, dist}

def zoom_dist(old: Nat, steps: Nat) -> Nat:
  clamp_dist(Nat.add(old, steps))

def pitch_ok(n: Nat) -> Type:
  le(0n, clamp_pitch(n)) & le(clamp_pitch(n), 154n)

def dist_ok(n: Nat) -> Type:
  le(15n, clamp_dist(n)) & le(clamp_dist(n), 20000n)

# A camera position is modelled as `target + dist * unit_dir`, where the unit
# direction is an abstract component vector. `from_camera` re-extracts exactly
# the stored direction and distance, so `position` round-trips.
type Cam is Data:
  Cam{tx: Nat, ty: Nat, tz: Nat, ux: Nat, uy: Nat, uz: Nat, dist: Nat}

type Orbit is Data:
  Orbit{tx: Nat, ty: Nat, tz: Nat, ux: Nat, uy: Nat, uz: Nat, dist: Nat}

def from_camera(c: Cam) -> Orbit:
  match c:
    case Cam{tx, ty, tz, ux, uy, uz, dist}:
      Orbit{tx, ty, tz, ux, uy, uz, dist}

def orbit_position(o: Orbit) -> Cam:
  match o:
    case Orbit{tx, ty, tz, ux, uy, uz, dist}:
      Cam{tx, ty, tz, ux, uy, uz, dist}

# ===========================================================================
# Ray picking / AABB culling
# ===========================================================================

type PtList is Data:
  PNil{}
  POne{p: Pt}
  PCons{p: Pt, rest: PtList}

def list_box(ps: PtList) -> Box:
  match ps:
    case PNil{}:
      Box{0n, 0n, 0n, 1n, 1n, 1n}
    case POne{p}:
      bbox_pt(p)
    case PCons{p, rest}:
      box_union(bbox_pt(p), list_box(rest))

def box_sound(b: Box) -> Type:
  match b:
    case Box{x0, y0, z0, x1, y1, z1}:
      le(x0, x1) & (le(y0, y1) & le(z0, z1))

def all_inside(ps: PtList, b: Box) -> Type:
  match ps:
    case PNil{}:
      Unit
    case POne{p}:
      pt_inside_box(p, b)
    case PCons{p, rest}:
      pt_inside_box(p, b) & all_inside(rest, b)

# A ray hit on a triangle: vertices plus the hit point, all lying on the
# triangle. The triangle's AABB is built from exactly this point set.
type Tri is Data:
  Tri{v0: Pt, v1: Pt, v2: Pt, hit: Pt, t: Nat}

def tri_pts(t: Tri) -> PtList:
  match t:
    case Tri{v0, v1, v2, hit, t}:
      PCons{v0, PCons{v1, PCons{v2, POne{hit}}}}

def tri_aabb(t: Tri) -> Box:
  list_box(tri_pts(t))

def tri_hit(t: Tri) -> Pt:
  match t:
    case Tri{v0, v1, v2, hit, t}:
      hit

def tri_hit_t(t: Tri) -> Nat:
  match t:
    case Tri{v0, v1, v2, hit, t}:
      t

# The slab test's answer for the modelled hit: the point is inside the box and
# the hit parameter is within the current best distance.
def ray_aabb_accepts(p: Pt, b: Box, t: Nat, max_t: Nat) -> Type:
  pt_inside_box(p, b) & le(t, max_t)

# Möller–Trumbore direction gate: only forward rays with positive t can hit.
type Hit is Data:
  HMiss{}
  HAt{}

type Int is Data:
  IZero{}
  IPos{n: Nat}
  INeg{n: Nat}

def mt_hit(forward: Bool, t: Int) -> Hit:
  match forward:
    case False{}:
      HMiss{}
    case True{}:
      match t:
        case IZero{}:
          HMiss{}
        case IPos{n}:
          HAt{}
        case INeg{n}:
          HMiss{}

# `pick_scene_3d` closest-hit selection: fold of the minimum over all hits.
type HitList is Data:
  HNil{}
  HCons{d: Nat, rest: HitList}

def min_hit(hl: HitList) -> Nat:
  match hl:
    case HNil{}:
      1000000n
    case HCons{d, rest}:
      Nat.min(d, min_hit(rest))

def le_all(m: Nat, hl: HitList) -> Type:
  match hl:
    case HNil{}:
      Unit
    case HCons{d, rest}:
      le(m, d) & le_all(m, rest)

# ===========================================================================
# Shadow projections
# ===========================================================================

type Ext is Data:
  Ext{lo: Nat, hi: Nat}

# Maps a coordinate inside the fitted ortho interval onto WebGPU NDC, stored in
# hundredths: [-1, 1] becomes [0, 200]. The affine map clamps at the unit range.
def ndc(v: Nat, e: Ext) -> Nat:
  match e:
    case Ext{lo, hi}:
      Nat.min(Nat.sub(v, lo), 200n)

def ndc_unit(v: Nat, e: Ext) -> Type:
  le(0n, ndc(v, e)) & le(ndc(v, e), 200n)

# Depth maps into [0, 1], stored in hundredths.
def ndc_z(v: Nat, e: Ext) -> Nat:
  match e:
    case Ext{lo, hi}:
      Nat.min(Nat.sub(v, lo), 100n)

def ndc_depth_unit(v: Nat, e: Ext) -> Type:
  le(0n, ndc_z(v, e)) & le(ndc_z(v, e), 100n)

# Spot angle clamp to tenths of a degree, bounded by 180.0 degrees.
def spot_angle(a: Nat) -> Nat:
  Nat.min(a, 1800n)

def spot_angle_ok(a: Nat) -> Type:
  le(0n, spot_angle(a)) & le(spot_angle(a), 1800n)

# A non-finite angle/coordinate is replaced by a safe finite default.
def safe_angle(n: Num) -> Nat:
  match n:
    case NFin{m}:
      spot_angle(m)
    case NNaN{}:
      450n
    case NInf{}:
      450n

def safe_coord(n: Num) -> Nat:
  match n:
    case NFin{m}:
      m
    case NNaN{}:
      0n
    case NInf{}:
      0n
