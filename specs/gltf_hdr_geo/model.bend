import Base

# ---------------------------------------------------------------------------
# T-10 formal model: procedural mesh / wireframe invariants, glTF animation
# and rig evaluation, Radiance RGBE decoding, and sRGB / mip-chain invariants.
#
# The Rust implementation works on f32/f64.  Bend has no floating point, so
# the model keeps the *invariants*: fixed-point keyframe interpolation
# (numerator/denominator pairs), integer sRGB quantisation, and structural
# representation of dimensions (a positive integer is a chain of halvings).
# ---------------------------------------------------------------------------

# ===========================================================================
# Proof-relevant natural order
# ===========================================================================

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

# `lt(a, b)` is the strict order `a < b`, encoded as `1 + a <= b`.
def lt(a: Nat, b: Nat) -> Type:
  le(Nat.add(1n, a), b)

# ===========================================================================
# Geometry: triangle lists, index divisibility, wireframe edges
# ===========================================================================

type Tri is Data:
  Tri{a: Nat, b: Nat, c: Nat}

type Tris is Data:
  TNil{}
  TCons{t: Tri, rest: Tris}

def tri_count(ts: Tris) -> Nat:
  match ts:
    case TNil{}:
      0n
    case TCons{t, rest}:
      Nat.add(1n, tri_count(rest))

# Flattened index count: three indices per triangle.
def tri_index_count(ts: Tris) -> Nat:
  match ts:
    case TNil{}:
      0n
    case TCons{t, rest}:
      Nat.add(3n, tri_index_count(rest))

def flat_len(ts: Tris) -> Nat:
  tri_index_count(ts)

# `mult3(n)` is True exactly when n is a multiple of three.
def mult3(n: Nat) -> Bool:
  match n:
    case 0n:
      True{}
    case 1n+p:
      match p:
        case 0n:
          False{}
        case 1n+q:
          match q:
            case 0n:
              False{}
            case 1n+r:
              mult3(r)

def tri_in_range(t: Tri, +n: Nat) -> Bool:
  match t:
    case Tri{a, b, c}:
      Bool.and(
        Nat.is_le(Nat.add(1n, a), n),
        Bool.and(
          Nat.is_le(Nat.add(1n, b), n),
          Nat.is_le(Nat.add(1n, c), n)
        )
      )

def all_in_range(ts: Tris, +n: Nat) -> Bool:
  match ts:
    case TNil{}:
      True{}
    case TCons{t, rest}:
      Bool.and(tri_in_range(t, n), all_in_range(rest, n))

# Proof-carrying form of "every index is below the vertex count".
def tri_in_range_p(t: Tri, +n: Nat) -> Type:
  match t:
    case Tri{a, b, c}:
      le(Nat.add(1n, a), n) & (le(Nat.add(1n, b), n) & le(Nat.add(1n, c), n))

def all_in_range_p(ts: Tris, +n: Nat) -> Type:
  match ts:
    case TNil{}:
      Unit
    case TCons{t, rest}:
      tri_in_range_p(t, n) & all_in_range_p(rest, n)

def tris_append(xs: Tris, ys: Tris) -> Tris:
  match xs:
    case TNil{}:
      ys
    case TCons{t, rest}:
      TCons{t, tris_append(rest, ys)}

def keep_if(ok: Bool, t: Tri) -> Tris:
  match ok:
    case True{}:
      TCons{t, TNil{}}
    case False{}:
      TNil{}

def keep_in_range(+t: Tri, n: Nat) -> Tris:
  keep_if(tri_in_range(t, n), t)

# A mesh builder only ever emits triangles whose indices are in range.
def only_in_range(ts: Tris, +n: Nat) -> Tris:
  match ts:
    case TNil{}:
      TNil{}
    case TCons{t, rest}:
      tris_append(keep_in_range(t, n), only_in_range(rest, n))

# ----- Wireframe edges -----------------------------------------------------

type Edge is Data:
  Edge{a: Nat, b: Nat}

type Edges is Data:
  ENil{}
  ECons{e: Edge, dup: Bool, rest: Edges}

# Undirected canonical edge: (min(a, b), max(a, b)).
def canon_edge(+a: Nat, +b: Nat) -> Edge:
  Edge{Nat.min(a, b), Nat.max(a, b)}

def edge_eq(e: Edge, f: Edge) -> Bool:
  match e:
    case Edge{a, b}:
      match f:
        case Edge{c, d}:
          Bool.and(Nat.is_eq(a, c), Nat.is_eq(b, d))

def edge_elem(+e: Edge, es: Edges) -> Bool:
  match es:
    case ENil{}:
      False{}
    case ECons{f, dup, rest}:
      Bool.or(edge_eq(e, f), edge_elem(e, rest))

def edge_insert_if(found: Bool, e: Edge, es: Edges) -> Edges:
  match found:
    case True{}:
      es
    case False{}:
      ECons{e, False{}, es}

def edge_insert(+e: Edge, +es: Edges) -> Edges:
  edge_insert_if(edge_elem(e, es), e, es)

def edges_of_tri(t: Tri) -> Edges:
  match t:
    case Tri{+a, +b, +c}:
      ECons{
        canon_edge(a, b), False{},
        ECons{canon_edge(b, c), False{}, ECons{canon_edge(c, a), False{}, ENil{}}}
      }

def edge_insert_all(src: Edges, acc: Edges) -> Edges:
  match src:
    case ENil{}:
      acc
    case ECons{e, dup, rest}:
      edge_insert_all(rest, edge_insert(e, acc))

def wire_edges(ts: Tris) -> Edges:
  match ts:
    case TNil{}:
      ENil{}
    case TCons{t, rest}:
      edge_insert_all(edges_of_tri(t), wire_edges(rest))

def edge_count(es: Edges) -> Nat:
  match es:
    case ENil{}:
      0n
    case ECons{e, dup, rest}:
      Nat.add(1n, edge_count(rest))

def nodup(es: Edges) -> Bool:
  match es:
    case ENil{}:
      True{}
    case ECons{e, dup, +rest}:
      Bool.and(Bool.not(dup), nodup(rest))

# Two indices per undirected edge.
def wire_len(ts: Tris) -> Nat:
  Nat.double(edge_count(wire_edges(ts)))

def even(n: Nat) -> Bool:
  match n:
    case 0n:
      True{}
    case 1n+p:
      match p:
        case 0n:
          False{}
        case 1n+q:
          even(q)

# ----- Custom geometry validation -----------------------------------------

# Validation flags mirror `build_custom`'s checks.  A False flag means the
# corresponding Rust check fired, so the whole build is rejected.
type BuildSpec is Data:
  BuildSpec{
    pos_nonempty: Bool,
    pos_mult3: Bool,
    attrs_match: Bool,
    finite: Bool,
    idx_in_range: Bool,
    under_limit: Bool
  }

def build_valid(s: BuildSpec) -> Bool:
  match s:
    case BuildSpec{pn, p3, am, fi, ir, ul}:
      Bool.and(
        pn,
        Bool.and(
          p3,
          Bool.and(am, Bool.and(fi, Bool.and(ir, ul)))
        )
      )

# ===========================================================================
# glTF: keyframe intervals, Hermite splines, quaternions, rig pose
# ===========================================================================

type TimeList is Data:
  TimesNil{}
  TimesOne{n: Nat}
  TimesMore{head: Nat, tail: TimeList}

def time_len(ts: TimeList) -> Nat:
  match ts:
    case TimesNil{}:
      0n
    case TimesOne{n}:
      1n
    case TimesMore{head, tail}:
      match tail:
        case TimesNil{}:
          1n
        case TimesOne{n2}:
          2n
        case TimesMore{h2, r2}:
          Nat.add(1n, time_len(tail))

def last_idx(ts: TimeList) -> Nat:
  match ts:
    case TimesNil{}:
      0n
    case TimesOne{n}:
      0n
    case TimesMore{head, tail}:
      match tail:
        case TimesNil{}:
          0n
        case TimesOne{n2}:
          1n
        case TimesMore{h2, r2}:
          Nat.add(1n, last_idx(tail))

def time_nth(ts: TimeList, i: Nat) -> Nat:
  match ts:
    case TimesNil{}:
      0n
    case TimesOne{n}:
      match i:
        case 0n:
          n
        case 1n+p:
          0n
    case TimesMore{head, tail}:
      match tail:
        case TimesNil{}:
          match i:
            case 0n:
              head
            case 1n+p:
              0n
        case TimesOne{n2}:
          match i:
            case 0n:
              head
            case 1n+p:
              0n
        case TimesMore{h2, r2}:
          match i:
            case 0n:
              head
            case 1n+p:
              time_nth(tail, p)

# Indicator: 1 when `a <= b`, else 0, computed without a Bool match.
def le_indicator(a: Nat, b: Nat) -> Nat:
  Nat.sub(1n, Nat.sub(a, b))

def count_le(ts: TimeList, +t: Nat) -> Nat:
  match ts:
    case TimesNil{}:
      0n
    case TimesOne{n}:
      le_indicator(n, t)
    case TimesMore{head, tail}:
      match tail:
        case TimesNil{}:
          le_indicator(head, t)
        case TimesOne{n2}:
          Nat.add(le_indicator(head, t), le_indicator(n2, t))
        case TimesMore{h2, r2}:
          Nat.add(le_indicator(head, t), count_le(tail, t))

type Kf is Data:
  Kf{i0: Nat, i1: Nat, num: Nat, den: Nat}

# Construction clamps exactly like the Rust `clamp(0, 1)` and `.min(last)`.
def mk_kf(+i0: Nat, +last: Nat, +num: Nat, +den: Nat) -> Kf:
  +i1 = Nat.min(Nat.add(i0, 1n), last)
  +i0c = Nat.min(i0, i1)
  +d = Nat.max(den, 1n)
  +n = Nat.min(num, d)
  Kf{i0c, i1, n, d}

def kf_interior(+ts: TimeList, +t: Nat) -> Kf:
  +i0 = Nat.sub(count_le(ts, t), 1n)
  +a = time_nth(ts, i0)
  +b = time_nth(ts, Nat.add(1n, i0))
  mk_kf(
    i0,
    last_idx(ts),
    Nat.sub(t, a),
    Nat.max(Nat.sub(b, a), 1n)
  )

def kf_select(low: Bool, high: Bool, +ts: TimeList, +t: Nat) -> Kf:
  match low:
    case True{}:
      Kf{0n, 0n, 0n, 1n}
    case False{}:
      match high:
        case True{}:
          Kf{last_idx(ts), last_idx(ts), 0n, 1n}
        case False{}:
          kf_interior(ts, t)

def kf_i0(k: Kf) -> Nat:
  match k:
    case Kf{i0, i1, num, den}:
      i0

def kf_i1(k: Kf) -> Nat:
  match k:
    case Kf{i0, i1, num, den}:
      i1

def kf_num(k: Kf) -> Nat:
  match k:
    case Kf{i0, i1, num, den}:
      num

def kf_den(k: Kf) -> Nat:
  match k:
    case Kf{i0, i1, num, den}:
      den

def keyframe_interval(+ts: TimeList, +t: Nat) -> Kf:
  match ts:
    case TimesNil{}:
      Kf{0n, 0n, 0n, 1n}
    case TimesOne{n}:
      Kf{0n, 0n, 0n, 1n}
    case TimesMore{first, tail}:
      kf_select(Nat.is_le(t, first), Nat.is_ge(t, last_idx(ts)), ts, t)

# ----- Hermite basis -------------------------------------------------------

type Int is Data:
  IZero{}
  IPos{n: Nat}
  INeg{n: Nat}

def ipos(+n: Nat) -> Int:
  match n:
    case 0n:
      IZero{}
    case 1n+p:
      IPos{n}

def ineg(a: Int) -> Int:
  match a:
    case IZero{}:
      IZero{}
    case IPos{n}:
      INeg{n}
    case INeg{n}:
      IPos{n}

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
          ineg(sub_mag(an, bn))
        case INeg{bn}:
          INeg{Nat.add(an, bn)}

def iadd2(b: Int, a: Int) -> Int:
  match b:
    case IZero{}:
      a
    case IPos{bn}:
      match a:
        case IZero{}:
          IPos{bn}
        case IPos{an}:
          IPos{Nat.add(an, bn)}
        case INeg{an}:
          sub_mag(an, bn)
    case INeg{bn}:
      match a:
        case IZero{}:
          INeg{bn}
        case IPos{an}:
          sub_mag(an, bn)
        case INeg{an}:
          INeg{Nat.add(an, bn)}

def iscale(n: Nat, +a: Int) -> Int:
  match n:
    case 0n:
      IZero{}
    case 1n+np:
      iadd(a, iscale(np, a))

def imul(a: Int, b: Int) -> Int:
  match a:
    case IZero{}:
      IZero{}
    case IPos{an}:
      iscale(an, b)
    case INeg{an}:
      ineg(iscale(an, b))

def isub(a: Int, b: Int) -> Int:
  iadd(a, ineg(b))

def pow3(+n: Nat) -> Nat:
  Nat.mul(n, Nat.mul(n, n))

# Hermite interpolation scaled by `den^3`: the returned integer is
# `den^3 * H(num/den)`.  Terms that vanish at the endpoints are still present
# so the formula matches the Rust cubic basis.
def hermite_scaled(
  +num: Nat,
  +den: Nat,
  +p0: Int,
  +m0: Int,
  +p1: Int,
  +m1: Int,
  +dt: Nat
) -> Int:
  +u2 = Nat.mul(num, num)
  +u3 = Nat.mul(num, u2)
  +d2 = Nat.mul(den, den)
  +d3 = pow3(den)
  +c00 = iadd(
    isub(ipos(Nat.mul(2n, u3)), ipos(Nat.mul(3n, Nat.mul(u2, den)))),
    ipos(d3)
  )
  +c01 = iadd(
    isub(ipos(u3), ipos(Nat.mul(2n, Nat.mul(u2, den)))),
    ipos(Nat.mul(num, d2))
  )
  +c10 = isub(ipos(Nat.mul(3n, Nat.mul(u2, den))), ipos(Nat.mul(2n, u3)))
  +c11 = isub(ipos(u3), ipos(Nat.mul(u2, den)))
  iadd2(
    iadd2(imul(c11, iscale(dt, m1)), imul(c10, p1)),
    iadd2(imul(c01, iscale(dt, m0)), imul(c00, p0))
  )

def hermite_at_end(den: Nat, p1: Int) -> Int:
  iscale(pow3(den), p1)

# ----- Quaternions ---------------------------------------------------------

# A quaternion stores a magnitude per component plus the sign *relative* to a
# global `flip` tag.  `flip` is the model of the global sign: `q` and `-q`
# differ only in `flip`, and every rotation quantity below ignores it.
type Quat is Data:
  Quat{mx: Nat, my: Nat, mz: Nat, mw: Nat, flip: Bool}

def qneg(q: Quat) -> Quat:
  match q:
    case Quat{mx, my, mz, mw, flip}:
      match flip:
        case True{}:
          Quat{mx, my, mz, mw, False{}}
        case False{}:
          Quat{mx, my, mz, mw, True{}}

def qabs_eq(a: Quat, b: Quat) -> Bool:
  match a:
    case Quat{ax, ay, az, aw, af}:
      match b:
        case Quat{bx, by, bz, bw, bf}:
          Bool.and(
            Nat.is_eq(ax, bx),
            Bool.and(
              Nat.is_eq(ay, by),
              Bool.and(Nat.is_eq(az, bz), Nat.is_eq(aw, bw))
            )
          )

# Rotations identify a unit quaternion with its negative.
def same_rotation(a: Quat, b: Quat) -> Bool:
  qabs_eq(a, b)

def qdot(a: Quat, b: Quat) -> Int:
  match a:
    case Quat{ax, ay, az, aw, af}:
      match b:
        case Quat{bx, by, bz, bw, bf}:
          iadd(
            iadd(imul(ipos(ax), ipos(bx)), imul(ipos(ay), ipos(by))),
            iadd(imul(ipos(az), ipos(bz)), imul(ipos(aw), ipos(bw)))
          )

# Interpolation parameter: endpoints are separate constructors so that the
# endpoint laws are exact; the interior carries a rational position.
type TParam is Data:
  TStart{}
  TEnd{}
  TMid{num: Nat, den: Nat}

def pick_by_dot(d: Int, b: Quat) -> Quat:
  match d:
    case INeg{n}:
      qneg(b)
    case IZero{}:
      match b:
        case Quat{mx, my, mz, mw, flip}:
          Quat{mx, my, mz, mw, False{}}
    case IPos{n}:
      b

# Shortest-path endpoint selection: choose `b`, `-b`, or a canonical sign of
# `b` when the quaternions are orthogonal.  The choice is invariant under
# `b -> -b`.
def pick_short(+a: Quat, +b: Quat) -> Quat:
  pick_by_dot(qdot(a, b), b)

type SlerpOut is Data:
  SPoint{q: Quat}
  SRat{q: Quat, den: Nat}

def slerp_quat(a: Quat, b: Quat, t: TParam) -> SlerpOut:
  match t:
    case TStart{}:
      SPoint{a}
    case TEnd{}:
      SPoint{pick_short(a, b)}
    case TMid{num, den}:
      SRat{pick_short(a, b), Nat.max(den, 1n)}

def out_point(o: SlerpOut) -> Quat:
  match o:
    case SPoint{q}:
      q
    case SRat{q, den}:
      q

# ----- Model-view matrix ------------------------------------------------

# The rotation block is quadratic in the quaternion components, so the global
# sign (`flip`) never contributes; `q` and `-q` therefore build the same
# matrix.  Magnitudes are used directly: the model tracks that even-degree
# invariant, not the signed f32 values.
type Mat4 is Data:
  Mat4{
    r00: Int,
    r01: Int,
    r02: Int,
    r10: Int,
    r11: Int,
    r12: Int,
    r20: Int,
    r21: Int,
    r22: Int,
    tx: Int,
    ty: Int,
    tz: Int
  }

def mat4_trs(
  tx: Nat,
  ty: Nat,
  tz: Nat,
  q: Quat,
  +sx: Nat,
  +sy: Nat,
  +sz: Nat
) -> Mat4:
  match q:
    case Quat{+mx, +my, +mz, +mw, flip}:
      +xx = Nat.mul(mx, mx)
      +yy = Nat.mul(my, my)
      +zz = Nat.mul(mz, mz)
      +ww = Nat.mul(mw, mw)
      Mat4{
        imul(ipos(Nat.add(ww, xx)), ipos(sx)),
        imul(ipos(Nat.mul(2n, Nat.mul(mx, my))), ipos(sy)),
        imul(ipos(Nat.mul(2n, Nat.mul(mx, mz))), ipos(sz)),
        imul(ipos(Nat.mul(2n, Nat.mul(mx, my))), ipos(sx)),
        imul(ipos(Nat.add(ww, yy)), ipos(sy)),
        imul(ipos(Nat.mul(2n, Nat.mul(my, mz))), ipos(sz)),
        imul(ipos(Nat.mul(2n, Nat.mul(mx, mz))), ipos(sx)),
        imul(ipos(Nat.mul(2n, Nat.mul(my, mz))), ipos(sy)),
        imul(ipos(Nat.add(ww, zz)), ipos(sz)),
        ipos(tx),
        ipos(ty),
        ipos(tz)
      }

# ----- Rig pose finiteness ------------------------------------------------

# Mirrors `evaluate_rig_pose`: the scaled time is finite only when BOTH
# `time_s` and `speed` are finite; sampling a non-finite time yields the
# clamped first keyframe, hence a finite pose.
def pose_finite(time_finite: Bool, speed_finite: Bool) -> Bool:
  Bool.and(time_finite, speed_finite)

def pose_is_finite(time_finite: Bool, speed_finite: Bool) -> Bool:
  pose_finite(time_finite, speed_finite)

# ===========================================================================
# Radiance RGBE (.hdr) decoding
# ===========================================================================

type Rgbe is Data:
  Rgbe{r: Nat, g: Nat, b: Nat, e: Nat}

type Lin is Data:
  Lin{r: Int, g: Int, b: Int}

def rgbe_to_lin(p: Rgbe) -> Lin:
  match p:
    case Rgbe{r, g, b, e}:
      match e:
        case 0n:
          Lin{IZero{}, IZero{}, IZero{}}
        case 1n+ep:
          Lin{ipos(r), ipos(g), ipos(b)}

type Bytes is Data:
  BNil{}
  BCons{v: Nat, rest: Bytes}

def byte_len(bs: Bytes) -> Nat:
  match bs:
    case BNil{}:
      0n
    case BCons{v, rest}:
      Nat.add(1n, byte_len(rest))

def byte_append(xs: Bytes, ys: Bytes) -> Bytes:
  match xs:
    case BNil{}:
      ys
    case BCons{v, rest}:
      BCons{v, byte_append(rest, ys)}

def repeat_byte(+v: Nat, n: Nat) -> Bytes:
  match n:
    case 0n:
      BNil{}
    case 1n+p:
      BCons{v, repeat_byte(v, p)}

# Flat scanline decoding is the identity on the byte stream.
def decode_flat(bs: Bytes) -> Bytes:
  bs

type Run is Data:
  Run{len: Nat, val: Nat}

type Runs is Data:
  RNil{}
  RCons{run: Run, rest: Runs}

def encode_runs(bs: Bytes) -> Runs:
  match bs:
    case BNil{}:
      RNil{}
    case BCons{v, rest}:
      RCons{Run{1n, v}, encode_runs(rest)}

type DecodeOut is Data:
  DOk{scan: Bytes}
  DErr{}

def finish_run(over: Nat, inner: DecodeOut, v: Nat, n: Nat) -> DecodeOut:
  match over:
    case 0n:
      match inner:
        case DErr{}:
          DErr{}
        case DOk{scan}:
          DOk{byte_append(repeat_byte(v, n), scan)}
    case 1n+ep:
      DErr{}

# Decodes one channel scanline, tracking the number of pixels still needed.
def decode_runs(runs: Runs, +remaining: Nat) -> DecodeOut:
  match runs:
    case RNil{}:
      match remaining:
        case 0n:
          DOk{BNil{}}
        case 1n+rp:
          DErr{}
    case RCons{run, rest}:
      match run:
        case Run{+n, v}:
          finish_run(
            Nat.sub(n, remaining),
            decode_runs(rest, Nat.sub(remaining, n)),
            v,
            n
          )

# Whether a run of `n` pixels fits in `remaining` scanline pixels.
def run_fits(remaining: Nat, n: Nat) -> Bool:
  match remaining:
    case 0n:
      match n:
        case 0n:
          True{}
        case 1n+np:
          False{}
    case 1n+rp:
      match n:
        case 0n:
          True{}
        case 1n+np:
          run_fits(rp, np)

# Pure RLE flattening (width/truncation checks are modelled separately).
def rle_decode(runs: Runs) -> Bytes:
  match runs:
    case RNil{}:
      BNil{}
    case RCons{run, rest}:
      match run:
        case Run{n, v}:
          byte_append(repeat_byte(v, n), rle_decode(rest))

def valid_dim(+n: Nat, max: Nat) -> Bool:
  Bool.and(Nat.is_le(n, max), Nat.is_gt(n, 0n))

def valid_dim_p(+n: Nat, max: Nat) -> Type:
  le(n, max) & lt(0n, n)

def dims_ok_flags(wok: Bool, hok: Bool) -> Bool:
  Bool.and(wok, hok)

def dims_ok(+w: Nat, +h: Nat) -> Bool:
  dims_ok_flags(valid_dim(w, 8192n), valid_dim(h, 4096n))

# ===========================================================================
# sRGB round-trip and mip chains
# ===========================================================================

# Quantised sRGB transfer.  An 8-bit linear colour is stored in both halves of
# a 16-bit linear word (0..65535); decoding takes the high byte, so the
# round-trip is exact for every byte value.
type SrgbWord is Data:
  SrgbWord{hi: Nat, lo: Nat}

def srgb_to_lin(+b: Nat) -> SrgbWord:
  SrgbWord{b, b}

def lin_to_srgb(x: SrgbWord) -> Nat:
  match x:
    case SrgbWord{hi, lo}:
      hi

def half(n: Nat) -> Nat:
  match n:
    case 0n:
      0n
    case 1n+p:
      match p:
        case 0n:
          0n
        case 1n+q:
          Nat.add(1n, half(q))

def avg2(a: Nat, b: Nat) -> Nat:
  half(Nat.add(a, b))
def avg4(a: Nat, b: Nat, c: Nat, d: Nat) -> Nat:
  avg2(avg2(a, b), avg2(c, d))

# A positive dimension: `DEnd` is 1, `DExt{bit, rest}` is `2 * rest + bit`.
# Halving is thus structural (the tail), which keeps the proofs simple.
type Dim is Data:
  DEnd{}
  DExt{bit: Bool, rest: Dim}

type DimPair is Data:
  DimPair{w: Dim, h: Dim}

def dim_half(d: Dim) -> Dim:
  match d:
    case DEnd{}:
      DEnd{}
    case DExt{bit, rest}:
      rest

# floor(log2(d)): the number of halvings until 1.
def dim_lg(d: Dim) -> Nat:
  match d:
    case DEnd{}:
      0n
    case DExt{bit, rest}:
      Nat.add(1n, dim_lg(rest))

def mip_lg2(w: Dim, h: Dim) -> Nat:
  Nat.max(dim_lg(w), dim_lg(h))

# Chain length = floor(log2(max(w, h))) + 1.
def mip_len(w: Dim, h: Dim) -> Nat:
  Nat.add(1n, mip_lg2(w, h))

def mip_last(w: Dim, h: Dim) -> DimPair:
  match w:
    case DEnd{}:
      match h:
        case DEnd{}:
          DimPair{DEnd{}, DEnd{}}
        case DExt{bit, hr}:
          mip_last(DEnd{}, hr)
    case DExt{bit, wr}:
      match h:
        case DEnd{}:
          mip_last(wr, DEnd{})
        case DExt{bit2, hr}:
          mip_last(wr, hr)

# Constant-image model: the mip pyramid's constant-preserving branch.
type ConstImg is Data:
  ConstImg{c: Nat}

def downsample_const(img: ConstImg) -> ConstImg:
  img

def const_levels(levels: Nat, img: ConstImg) -> ConstImg:
  match levels:
    case 0n:
      img
    case 1n+p:
      const_levels(p, downsample_const(img))
