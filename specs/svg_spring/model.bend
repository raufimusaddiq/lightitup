import Base

# ---------------------------------------------------------------------------
# T-5 formal model: SVG `d` path state machine (tight bounding box, relative /
# absolute, close reset, smooth commands, aspect fit) and a discrete Euler
# spring integrator / animator contract over signed integers.
# ---------------------------------------------------------------------------

# ----- SVG path state machine ----------------------------------------------

type Pt is Data:
  Pt{x: Nat, y: Nat}

type Cmd is Data:
  CMove{}
  CLine{}
  CClose{}
  CCubic{}
  CQuad{}

type Seg is Data:
  SMove{p: Pt}
  SLine{p: Pt}
  SCubic{p: Pt}
  SQuad{p: Pt}
  SClose{}

type PathCmd is Data:
  PMove{x: Nat, y: Nat}
  PLine{x: Nat, y: Nat}
  PCubic{x1: Nat, y1: Nat, x2: Nat, y2: Nat, x: Nat, y: Nat}
  PQuad{x1: Nat, y1: Nat, x: Nat, y: Nat}
  PSmoothC{x2: Nat, y2: Nat, x: Nat, y: Nat}
  PSmoothQ{x: Nat, y: Nat}
  PClose{}

type Out is Data:
  ONo{}
  OSome{seg: Seg}

type PState is Data:
  PState{cx: Nat, cy: Nat, sx: Nat, sy: Nat, last: Cmd, out: Out}

def apply_cmd(s: PState, c: PathCmd) -> PState:
  match s:
    case PState{+cx, +cy, +sx, +sy, +last, +out}:
      match c:
        case PMove{+x, +y}:
          PState{x, y, x, y, CLine{}, OSome{SMove{Pt{x, y}}}}
        case PLine{+x, +y}:
          PState{x, y, sx, sy, CLine{}, OSome{SLine{Pt{x, y}}}}
        case PCubic{x1, y1, x2, y2, +x, +y}:
          PState{x, y, sx, sy, CCubic{}, OSome{SCubic{Pt{x, y}}}}
        case PQuad{x1, y1, +x, +y}:
          PState{x, y, sx, sy, CQuad{}, OSome{SQuad{Pt{x, y}}}}
        case PSmoothC{x2, y2, +x, +y}:
          PState{x, y, sx, sy, CCubic{}, OSome{SCubic{Pt{x, y}}}}
        case PSmoothQ{+x, +y}:
          PState{x, y, sx, sy, CQuad{}, OSome{SQuad{Pt{x, y}}}}
        case PClose{}:
          PState{sx, sy, sx, sy, CClose{}, OSome{SClose{}}}

def cur_pt(s: PState) -> Pt:
  match s:
    case PState{cx, cy, sx, sy, last, out}:
      Pt{cx, cy}

def start_pt(s: PState) -> Pt:
  match s:
    case PState{cx, cy, sx, sy, last, out}:
      Pt{sx, sy}

def last_cmd(s: PState) -> Cmd:
  match s:
    case PState{cx, cy, sx, sy, last, out}:
      last

def emitted(s: PState) -> Out:
  match s:
    case PState{cx, cy, sx, sy, last, out}:
      out

def abs_line(start: Pt, x: Nat, y: Nat) -> Pt:
  match start:
    case Pt{sx, sy}:
      Pt{x, y}

def rel_line(start: Pt, dx: Nat, dy: Nat) -> Pt:
  match start:
    case Pt{sx, sy}:
      Pt{Nat.add(sx, dx), Nat.add(sy, dy)}

# ----- Bounding box --------------------------------------------------------

type BBox is Data:
  BBox{min_x: Nat, min_y: Nat, max_x: Nat, max_y: Nat}

type PtList is Data:
  PNil{}
  POne{p: Pt}
  PCons{p: Pt, rest: PtList}

def bbox_pt(p: Pt) -> BBox:
  match p:
    case Pt{+x, +y}:
      BBox{x, y, x, y}

def bbox_join(a: BBox, b: BBox) -> BBox:
  match a:
    case BBox{ax0, ay0, ax1, ay1}:
      match b:
        case BBox{bx0, by0, bx1, by1}:
          BBox{
            Nat.min(ax0, bx0),
            Nat.min(ay0, by0),
            Nat.max(ax1, bx1),
            Nat.max(ay1, by1)
          }

# Tight box for a non-empty point list; the unit square is reserved strictly
# for the empty path fallback.
def list_box(ps: PtList) -> BBox:
  match ps:
    case PNil{}:
      BBox{0n, 0n, 1n, 1n}
    case POne{p}:
      bbox_pt(p)
    case PCons{p, rest}:
      bbox_join(bbox_pt(p), list_box(rest))

def bbox(ps: PtList) -> BBox:
  list_box(ps)

# Proof-relevant order: `le(a, b)` is `Unit` when a <= b and `Empty` otherwise.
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

def inside_x_lo(p: Pt, b: BBox) -> Type:
  match p:
    case Pt{x, y}:
      match b:
        case BBox{x0, y0, x1, y1}:
          le(x0, x)

def inside_x_hi(p: Pt, b: BBox) -> Type:
  match p:
    case Pt{x, y}:
      match b:
        case BBox{x0, y0, x1, y1}:
          le(x, x1)

def inside_y_lo(p: Pt, b: BBox) -> Type:
  match p:
    case Pt{x, y}:
      match b:
        case BBox{x0, y0, x1, y1}:
          le(y0, y)

def inside_y_hi(p: Pt, b: BBox) -> Type:
  match p:
    case Pt{x, y}:
      match b:
        case BBox{x0, y0, x1, y1}:
          le(y, y1)

def inside(p: Pt, b: BBox) -> Type:
  inside_x_lo(p, b) & (inside_x_hi(p, b) & (inside_y_lo(p, b) & inside_y_hi(p, b)))

def all_inside(ps: PtList, +b: BBox) -> Type:
  match ps:
    case PNil{}:
      Unit
    case POne{p}:
      inside(p, b)
    case PCons{p, rest}:
      inside(p, b) & all_inside(rest, b)

def sound(b: BBox) -> Type:
  match b:
    case BBox{x0, y0, x1, y1}:
      le(x0, x1) & le(y0, y1)

# ----- Aspect-preserving fit ----------------------------------------------

def fit_x(x: Nat, dst: Nat, scale: Nat) -> Nat:
  Nat.min(Nat.mul(x, scale), dst)

# ----- Signed integers (Euler spring state) -------------------------------

type Int is Data:
  IZero{}
  IPos{n: Nat}
  INeg{n: Nat}

def int_neg(a: Int) -> Int:
  match a:
    case IZero{}:
      IZero{}
    case IPos{n}:
      INeg{n}
    case INeg{n}:
      IPos{n}

# a - b on magnitudes, returned as a signed integer.
def sub_mag(a: Nat, b: Nat) -> Int:
  match a b:
    case 0n 0n:
      IZero{}
    case 0n 1n+bp:
      INeg{1n+bp}
    case 1n+ap 0n:
      IPos{1n+ap}
    case 1n+ap 1n+bp:
      sub_mag(ap, bp)

def iadd(a: Int, b: Int) -> Int:
  match a:
    case IZero{}:
      b
    case IPos{an}:
      match b:
        case IZero{}:
          IPos{an}
        case IPos{bn}:
          IPos{Nat.add(an, bn)}
        case INeg{bn}:
          sub_mag(an, bn)
    case INeg{an}:
      match b:
        case IZero{}:
          INeg{an}
        case IPos{bn}:
          int_neg(sub_mag(an, bn))
        case INeg{bn}:
          INeg{Nat.add(an, bn)}

def isub(a: Int, b: Int) -> Int:
  iadd(a, int_neg(b))

def iscale(n: Nat, +a: Int) -> Int:
  match n:
    case 0n:
      IZero{}
    case 1n+np:
      iadd(a, iscale(np, a))

def stiffness() -> Nat:
  3n

def damping() -> Nat:
  2n

def dt_ticks() -> Nat:
  1n

# Signed-integer discrete Euler step:
#   disp = value - target          (stored as `disp`)
#   force = -k*disp - d*u
#   u' = u + force*dt
#   v' = v + u'*dt = target + (disp + u'*dt)
type Spring is Data:
  Spring{target: Int, disp: Int, velocity: Int}

def spring_state(v: Int, u: Int, +t: Int) -> Spring:
  Spring{t, isub(v, t), u}

def spring_value(s: Spring) -> Int:
  match s:
    case Spring{t, d, u}:
      iadd(t, d)

def spring_velocity(s: Spring) -> Int:
  match s:
    case Spring{t, d, u}:
      u

def spring_target(s: Spring) -> Int:
  match s:
    case Spring{t, d, u}:
      t

def shift_spring(s: Spring, +c: Int) -> Spring:
  match s:
    case Spring{t, d, u}:
      Spring{iadd(t, c), d, u}

def step_next(s: Spring) -> Spring:
  match s:
    case Spring{+t, +d, +u}:
      f = int_neg(iadd(iscale(stiffness(), d), iscale(damping(), u)))
      +u2 = iadd(u, iscale(dt_ticks(), f))
      d2 = iadd(d, iscale(dt_ticks(), u2))
      Spring{t, d2, u2}

# A channel is at rest exactly when disp == 0 and velocity == 0.
def settled_du(d: Int, u: Int) -> Bool:
  match d:
    case IZero{}:
      match u:
        case IZero{}:
          True{}
        case IPos{n}:
          False{}
        case INeg{n}:
          False{}
    case IPos{n}:
      False{}
    case INeg{n}:
      False{}

def settled(s: Spring) -> Bool:
  match s:
    case Spring{t, d, u}:
      settled_du(d, u)

def step_moving(s: Spring) -> Bool:
  Bool.not(settled(s))

def channel_active(s: Spring) -> Bool:
  Bool.not(settled(s))

type Anim is Data:
  Anim{opacity: Spring, scale: Spring, width: Spring, height: Spring, bg: Spring}

def anim_active(a: Anim) -> Bool:
  match a:
    case Anim{o, s, w, h, g}:
      Bool.or(
        channel_active(o),
        Bool.or(
          channel_active(s),
          Bool.or(
            channel_active(w),
            Bool.or(channel_active(h), channel_active(g))
          )
        )
      )

def anim_step_moving(a: Anim) -> Bool:
  match a:
    case Anim{o, s, w, h, g}:
      Bool.or(
        step_moving(o),
        Bool.or(
          step_moving(s),
          Bool.or(
            step_moving(w),
            Bool.or(step_moving(h), step_moving(g))
          )
        )
      )

# ----- Non-finite recovery -------------------------------------------------

type Num is Data:
  NFin{n: Nat}
  NNaN{}
  NInf{}

def num_target_or_zero(t: Num) -> Int:
  match t:
    case NFin{m}:
      IPos{m}
    case NNaN{}:
      IZero{}
    case NInf{}:
      IZero{}

# Recovery branch: finite target wins, otherwise 0; velocity is zeroed.
def recover(v: Num, +t: Num) -> Spring:
  match t:
    case NFin{m}:
      Spring{IPos{m}, IZero{}, IZero{}}
    case NNaN{}:
      Spring{IZero{}, IZero{}, IZero{}}
    case NInf{}:
      Spring{IZero{}, IZero{}, IZero{}}

# ----- Step-and-apply clamping --------------------------------------------

def clamp01(n: Nat) -> Nat:
  Nat.min(n, 1n)

def opacity_ok(+n: Nat) -> Bool:
  Bool.and(Nat.is_le(0n, clamp01(n)), Nat.is_le(clamp01(n), 1n))

# `.max(0.0)` on the signed width/height channels.
def clamp_nonneg(a: Int) -> Int:
  match a:
    case IZero{}:
      IZero{}
    case IPos{n}:
      IPos{n}
    case INeg{n}:
      IZero{}

def nonneg(a: Int) -> Bool:
  match a:
    case IZero{}:
      True{}
    case IPos{n}:
      True{}
    case INeg{n}:
      False{}

type Rgba is Data:
  Rgba{r: Nat, g: Nat, b: Nat, a: Nat}

def clamp_rgba(c: Rgba) -> Rgba:
  match c:
    case Rgba{r, g, b, a}:
      Rgba{clamp01(r), clamp01(g), clamp01(b), clamp01(a)}

def rgba_in_unit(c: Rgba) -> Bool:
  match c:
    case Rgba{r, g, b, a}:
      Bool.and(
        Nat.is_le(r, 1n),
        Bool.and(
          Nat.is_le(g, 1n),
          Bool.and(Nat.is_le(b, 1n), Nat.is_le(a, 1n))
        )
      )
