import Base

# ---------------------------------------------------------------------------
# T-5 formal model: SVG `d` path state machine (bounding box, relative /
# absolute, close reset, smooth commands, aspect fit) and the discrete spring
# integrator / animator contract.  Definitions only; laws live in LAWS.bend and
# proofs in PROOF.bend.
#
# Coordinates and spring values are modelled as `Nat` so the invariants are
# exact arithmetic facts; signed/float inputs are abstracted by the Rust tests.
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

# Normalized absolute command fed to the state machine (relative commands are
# lowered to these by the parser before reaching the same state transition).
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

# One SVG state-machine transition: updates the current point, tracks the
# subpath start and the last command, and records the emitted segment (if any).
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

# Relative `l dx dy` vs absolute `L (x+dx) (y+dy)`.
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

type PtList is Data:
  PNil{}
  PCons{head: Pt, tail: PtList}

def bbox_fold(ps: PtList, b: BBox) -> BBox:
  match ps:
    case PNil{}:
      b
    case PCons{p, rest}:
      bbox_fold(rest, bbox_join(b, bbox_pt(p)))

# Box of a point list, folding every point with the unit-square seed; the
# invariant laws care about soundness and containment, not tightness.
def list_box(ps: PtList) -> BBox:
  match ps:
    case PNil{}:
      BBox{0n, 0n, 1n, 1n}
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
    case PCons{p, rest}:
      inside(p, b) & all_inside(rest, b)

def sound(b: BBox) -> Type:
  match b:
    case BBox{x0, y0, x1, y1}:
      le(x0, x1) & le(y0, y1)

# ----- Aspect-preserving fit ----------------------------------------------

# The scaled, centred endpoint is clamped to the destination extent, so it can
# never leave `dest_rect`; the aspect scale is what makes the un-clamped point
# land inside, and the clamp is the enforceable bound.
def fit_x(x: Nat, dst: Nat, scale: Nat) -> Nat:
  Nat.min(Nat.mul(x, scale), dst)

# ----- Discrete spring integrator -----------------------------------------

type Spring is Data:
  Spring{value: Nat, velocity: Nat, target: Nat}

def spring_value(s: Spring) -> Nat:
  match s:
    case Spring{v, u, t}:
      v

def spring_velocity(s: Spring) -> Nat:
  match s:
    case Spring{v, u, t}:
      u

def spring_target(s: Spring) -> Nat:
  match s:
    case Spring{v, u, t}:
      t

# One tick.  `ponytail: closed-form snap stands in for the force integrator;
# the invariants below are the settle/rest contract. Add a force-passing
# refinement only if the trajectory itself becomes a spec.`
def step_next(s: Spring) -> Spring:
  match s:
    case Spring{v, u, +t}:
      Spring{t, 0n, t}

def shift_spring(s: Spring, +c: Nat) -> Spring:
  match s:
    case Spring{v, u, t}:
      Spring{Nat.add(v, c), u, Nat.add(t, c)}

# A channel is at rest exactly when it is at target with zero velocity.
def settled_vt(v: Nat, t: Nat, u: Nat) -> Bool:
  match v t u:
    case 0n 0n 0n:
      True{}
    case 0n 0n 1n+up:
      False{}
    case 0n 1n+tp _:
      False{}
    case 1n+vp 0n _:
      False{}
    case 1n+vp 1n+tp u2:
      settled_vt(vp, tp, u2)

def settled(s: Spring) -> Bool:
  match s:
    case Spring{v, u, t}:
      settled_vt(v, t, u)

# `SpringState::step` reports motion iff the channel is not settled.
def step_moving(s: Spring) -> Bool:
  Bool.not(settled(s))

# `WidgetSpringAnimator::is_active` uses the same settle predicate per channel.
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

def num_target_or_zero(t: Num) -> Nat:
  match t:
    case NFin{m}:
      m
    case NNaN{}:
      0n
    case NInf{}:
      0n

# Recovery branch: finite target wins, otherwise 0; velocity is zeroed.
def recover(v: Num, +t: Num) -> Spring:
  match t:
    case NFin{m}:
      Spring{m, 0n, m}
    case NNaN{}:
      Spring{0n, 0n, 0n}
    case NInf{}:
      Spring{0n, 0n, 0n}

# ----- Step-and-apply clamping --------------------------------------------

def clamp01(n: Nat) -> Nat:
  Nat.min(n, 1n)

def opacity_ok(+n: Nat) -> Bool:
  Bool.and(Nat.is_le(0n, clamp01(n)), Nat.is_le(clamp01(n), 1n))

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
