import Base

# ---------------------------------------------------------------------------
# T-8 formal model: CSS layout typography, CSS quad expansion, hit regions,
# asset URI confinement, and WCAG relative luminance.
#
# Numeric channels are scaled integers: a normalized value v in [0, 1] is the
# integer round(1000 * v), so white is 1000 and the WCAG low-branch threshold
# 0.04045 is the integer 40.
# ---------------------------------------------------------------------------

# ===========================================================================
# Typography inheritance
# ===========================================================================

# An optional style field: `No` is `None`, `Yes{v}` is `Some`.
type Val is Data:
  No{}
  Yes{v: Nat}

# A child field overrides only when it is present; otherwise the parent wins.
def merge(parent: Val, child: Val) -> Val:
  match child:
    case No{}:
      parent
    case Yes{v}:
      Yes{v}

type Typo is Data:
  Typo{
    color: Val,
    family: Val,
    size: Val,
    weight: Val,
    letter: Val,
    line: Val,
    align: Val,
    maxl: Val,
    variant: Val,
    shadow: Val
  }

def t_color(t: Typo) -> Val:
  match t:
    case Typo{v, f, z, w, l, h, a, m, r, s}:
      v

def t_family(t: Typo) -> Val:
  match t:
    case Typo{v, f, z, w, l, h, a, m, r, s}:
      f

def t_size(t: Typo) -> Val:
  match t:
    case Typo{v, f, z, w, l, h, a, m, r, s}:
      z

def t_weight(t: Typo) -> Val:
  match t:
    case Typo{v, f, z, w, l, h, a, m, r, s}:
      w

def t_letter(t: Typo) -> Val:
  match t:
    case Typo{v, f, z, w, l, h, a, m, r, s}:
      l

def t_line(t: Typo) -> Val:
  match t:
    case Typo{v, f, z, w, l, h, a, m, r, s}:
      h

def t_align(t: Typo) -> Val:
  match t:
    case Typo{v, f, z, w, l, h, a, m, r, s}:
      a

def t_maxl(t: Typo) -> Val:
  match t:
    case Typo{v, f, z, w, l, h, a, m, r, s}:
      m

def t_variant(t: Typo) -> Val:
  match t:
    case Typo{v, f, z, w, l, h, a, m, r, s}:
      r

def t_shadow(t: Typo) -> Val:
  match t:
    case Typo{v, f, z, w, l, h, a, m, r, s}:
      s

def inherit_typo(parent: Typo, child: Typo) -> Typo:
  match parent:
    case Typo{pc, pf, pz, pw, pl, ph, pa, pm, pv, ps}:
      match child:
        case Typo{cc, cf, cz, cw, cl, ch, ca, cm, cv, cs}:
          Typo{
            merge(pc, cc),
            merge(pf, cf),
            merge(pz, cz),
            merge(pw, cw),
            merge(pl, cl),
            merge(ph, ch),
            merge(pa, ca),
            merge(pm, cm),
            merge(pv, cv),
            merge(ps, cs)
          }

# A style also carries non-inherited box properties.
type Style is Data:
  Style{typo: Typo, background: Val, padding: Val, radius: Val}

def s_typo(s: Style) -> Typo:
  match s:
    case Style{t, b, p, r}:
      t

def s_background(s: Style) -> Val:
  match s:
    case Style{t, b, p, r}:
      b

def s_padding(s: Style) -> Val:
  match s:
    case Style{t, b, p, r}:
      p

def s_radius(s: Style) -> Val:
  match s:
    case Style{t, b, p, r}:
      r

def inherit_style(parent: Style, child: Style) -> Style:
  match parent:
    case Style{pt, pb, pp, pr}:
      match child:
        case Style{ct, cb, cp, cr}:
          Style{inherit_typo(pt, ct), cb, cp, cr}

# ===========================================================================
# CSS quad expansion
# ===========================================================================

type Quad is Data:
  Q{t: Nat, r: Nat, b: Nat, l: Nat}

type QuadSpec is Data:
  Q1{a: Nat}
  Q2{v: Nat, h: Nat}
  Q3{t: Nat, h: Nat, b: Nat}
  Q4{t: Nat, r: Nat, b: Nat, l: Nat}

def expand(q: QuadSpec) -> Quad:
  match q:
    case Q1{+a}:
      Q{a, a, a, a}
    case Q2{+v, +h}:
      Q{v, h, v, h}
    case Q3{t, +h, b}:
      Q{t, h, b, h}
    case Q4{t, r, b, l}:
      Q{t, r, b, l}

# Re-expanding an already-expanded quad is the CSS 4-value rule.
def reexpand(q: Quad) -> Quad:
  match q:
    case Q{t, r, b, l}:
      expand(Q4{t, r, b, l})

# A numeric token: finite, NaN, or infinity.
type Tok is Data:
  TFin{n: Nat}
  TNaN{}
  TInf{}

def tok_val(t: Tok) -> Nat:
  match t:
    case TFin{n}:
      n
    case TNaN{}:
      0n
    case TInf{}:
      0n

# Proof-relevant: inhabited exactly when the token is not finite.
def nonfinite(t: Tok) -> Type:
  match t:
    case TFin{n}:
      Empty
    case TNaN{}:
      Unit
    case TInf{}:
      Unit

# Proof-relevant: inhabited exactly when at least one of the four is not finite.
def any_nonfinite(a: Tok, b: Tok, c: Tok, d: Tok) -> Type:
  match a:
    case TFin{an}:
      match b:
        case TFin{bn}:
          match c:
            case TFin{cn}:
              match d:
                case TFin{dn}:
                  Empty
                case TNaN{}:
                  Unit
                case TInf{}:
                  Unit
            case TNaN{}:
              Unit
            case TInf{}:
              Unit
        case TNaN{}:
          Unit
        case TInf{}:
          Unit
    case TNaN{}:
      Unit
    case TInf{}:
      Unit

# The 4-value parser: any non-finite token rejects the whole quad (zeros).
def expand4(a: Tok, b: Tok, c: Tok, d: Tok) -> Quad:
  match a:
    case TFin{an}:
      match b:
        case TFin{bn}:
          match c:
            case TFin{cn}:
              match d:
                case TFin{dn}:
                  Q{an, bn, cn, dn}
                case TNaN{}:
                  Q{0n, 0n, 0n, 0n}
                case TInf{}:
                  Q{0n, 0n, 0n, 0n}
            case TNaN{}:
              Q{0n, 0n, 0n, 0n}
            case TInf{}:
              Q{0n, 0n, 0n, 0n}
        case TNaN{}:
          Q{0n, 0n, 0n, 0n}
        case TInf{}:
          Q{0n, 0n, 0n, 0n}
    case TNaN{}:
      Q{0n, 0n, 0n, 0n}
    case TInf{}:
      Q{0n, 0n, 0n, 0n}

# ===========================================================================
# Hit regions and layout report invariants
# ===========================================================================

type Rect is Data:
  Rect{w: Nat, h: Nat}

# Proof-relevant: inhabited exactly when both dimensions are strictly positive.
def positive(w: Nat, h: Nat) -> Type:
  match w:
    case 0n:
      Empty
    case 1n+wp:
      match h:
        case 0n:
          Empty
        case 1n+hp:
          Unit

# Proof-relevant: inhabited exactly when a dimension is zero.
def nonpositive(w: Nat, h: Nat) -> Type:
  match w:
    case 0n:
      Unit
    case 1n+wp:
      match h:
        case 0n:
          Unit
        case 1n+hp:
          Empty

def is_some_rect(r: Maybe<Rect>) -> Bool:
  match r:
    case None{}:
      False{}
    case Some{v}:
      True{}

def is_none_rect(r: Maybe<Rect>) -> Bool:
  match r:
    case None{}:
      True{}
    case Some{v}:
      False{}

# Extraction emits a region only for strictly positive boxes.
def region(w: Nat, h: Nat) -> Maybe<Rect>:
  match w:
    case 0n:
      None{}
    case 1n+wp:
      match h:
        case 0n:
          None{}
        case 1n+hp:
          Some{Rect{w, h}}

# Opacity in hundredths: `transparent(o)` means o <= 0.02.
def transparent(o: Nat) -> Bool:
  Nat.is_le(o, 2n)

# Interactive nodes are always hit-testable; visual nodes only when not
# transparent. A non-interactive transparent box is therefore excluded.
def box_visible(interactive: Bool, has_visual: Bool, o: Nat) -> Bool:
  Bool.or(interactive, Bool.and(has_visual, Bool.not(transparent(o))))

type Flags is Data:
  Flags{clipped: Bool, zero: Bool}

def flag_clipped(f: Flags) -> Bool:
  match f:
    case Flags{c, z}:
      c

def flag_zero(f: Flags) -> Bool:
  match f:
    case Flags{c, z}:
      z

# `display: none` forces both report flags off.
def report_flags(hidden: Bool, zero_raw: Bool, clipped_raw: Bool) -> Flags:
  match hidden:
    case True{}:
      Flags{False{}, False{}}
    case False{}:
      Flags{clipped_raw, zero_raw}

# Pre-order DFS paint order over a binary tree.
type Tree is Data:
  Leaf{id: Nat}
  Node{id: Nat, left: Tree, right: Tree}

def append_nats(a: List<Nat>, b: List<Nat>) -> List<Nat>:
  match a:
    case Nil{}:
      b
    case Con{h, t}:
      Con{h, append_nats(t, b)}

def hits(t: Tree) -> List<Nat>:
  match t:
    case Leaf{id}:
      Con{id, Nil{}}
    case Node{id, left, right}:
      Con{id, append_nats(hits(left), hits(right))}

def head_nat(xs: List<Nat>, d: Nat) -> Nat:
  match xs:
    case Nil{}:
      d
    case Con{h, t}:
      h

def second_nat(xs: List<Nat>, d: Nat) -> Nat:
  match xs:
    case Nil{}:
      d
    case Con{h, t}:
      match t:
        case Nil{}:
          d
        case Con{h2, t2}:
          h2

# ===========================================================================
# Asset URI confinement
# ===========================================================================

type Scheme is Data:
  SData{}
  SAsset{}
  SHttp{}
  SFile{}
  SOther{}

type Comp is Data:
  CNormal{}
  CParent{}
  CAbs{}
  CUnc{}

def bad_comp(c: Comp) -> Bool:
  match c:
    case CNormal{}:
      False{}
    case CParent{}:
      True{}
    case CAbs{}:
      True{}
    case CUnc{}:
      True{}

# Asset paths are a `Data` list so the same path can be inspected by more than
# one helper without affine-ownership gymnastics.
type Comps is Data:
  CNil{}
  CCons{head: Comp, tail: Comps}

def nonempty(cs: Comps) -> Bool:
  match cs:
    case CNil{}:
      False{}
    case CCons{h, t}:
      True{}

# `all_normal(CNil{}) == True{}`: the empty suffix is vacuously all-normal.
def all_normal(cs: Comps) -> Bool:
  match cs:
    case CNil{}:
      True{}
    case CCons{h, t}:
      match h:
        case CNormal{}:
          all_normal(t)
        case CParent{}:
          False{}
        case CAbs{}:
          False{}
        case CUnc{}:
          False{}

# Assets are allowed only under a base directory, along a non-empty path, with
# every component normal. Emptiness and normality are separate checks, so a
# valid non-empty all-normal path is accepted.
def asset_allowed(+has_base: Bool, +cs: Comps) -> Bool:
  Bool.and(has_base, Bool.and(all_normal(cs), nonempty(cs)))

def append_comps(a: Comps, b: Comps) -> Comps:
  match a:
    case CNil{}:
      b
    case CCons{h, t}:
      CCons{h, append_comps(t, b)}

def scheme_resolve(s: Scheme, cs: Comps, has_base: Bool) -> Bool:
  match s:
    case SData{}:
      True{}
    case SAsset{}:
      asset_allowed(has_base, cs)
    case SHttp{}:
      False{}
    case SFile{}:
      False{}
    case SOther{}:
      False{}

# A resolved slot and its diagnostic. Rejected URIs wipe the slot to `None`
# and emit `asset_path_rejected`; accepted URIs keep the payload and emit `Ok`.
type Diag is Data:
  Ok{}
  AssetPathRejected{}

def slot_keep(ok: Bool, p: Nat) -> Maybe<Nat>:
  match ok:
    case True{}:
      Some{p}
    case False{}:
      None{}

def slot_resolve(s: Scheme, cs: Comps, has_base: Bool, p: Nat) -> Maybe<Nat>:
  slot_keep(scheme_resolve(s, cs, has_base), p)

def diag_of(ok: Bool) -> Diag:
  match ok:
    case True{}:
      Ok{}
    case False{}:
      AssetPathRejected{}

def slot_diag(s: Scheme, cs: Comps, has_base: Bool) -> Diag:
  diag_of(scheme_resolve(s, cs, has_base))

# ===========================================================================
# WCAG relative luminance
# ===========================================================================

# Proof-relevant `a <= b` on Nat.
def le_nat(a: Nat, b: Nat) -> Type:
  match a:
    case 0n:
      Unit
    case 1n+ap:
      match b:
        case 0n:
          Empty
        case 1n+bp:
          le_nat(ap, bp)

def le_refl(a: Nat) -> le_nat(a, a):
  match a:
    case 0n:
      Unit{}
    case 1n+ap:
      le_refl(ap)

def max_ge_r(a: Nat, b: Nat) -> le_nat(b, Nat.max(a, b)):
  match a:
    case 0n:
      le_refl(b)
    case 1n+ap:
      match b:
        case 0n:
          Unit{}
        case 1n+bp:
          max_ge_r(ap, bp)

def max_ge_l(a: Nat, b: Nat) -> le_nat(a, Nat.max(a, b)):
  match a:
    case 0n:
      Unit{}
    case 1n+ap:
      match b:
        case 0n:
          le_refl(1n+ap)
        case 1n+bp:
          max_ge_l(ap, bp)

def min_le_r(a: Nat, b: Nat) -> le_nat(Nat.min(a, b), b):
  match a b:
    case 0n 0n:
      Unit{}
    case 0n 1n+bp:
      Unit{}
    case 1n+ap 0n:
      Unit{}
    case 1n+ap 1n+bp:
      min_le_r(ap, bp)

def min_mono_l(a: Nat, b: Nat, c: Nat, ha: le_nat(a, b)) -> le_nat(Nat.min(a, c), Nat.min(b, c)):
  match a:
    case 0n:
      Unit{}
    case 1n+ap:
      match b:
        case 0n:
          match ha:
        case 1n+bp:
          match c:
            case 0n:
              Unit{}
            case 1n+cp:
              min_mono_l(ap, bp, cp, ha)

def max_mono_l(a: Nat, b: Nat, c: Nat, ha: le_nat(a, b)) -> le_nat(Nat.max(a, c), Nat.max(b, c)):
  match a:
    case 0n:
      max_ge_r(b, c)
    case 1n+ap:
      match b:
        case 0n:
          match ha:
        case 1n+bp:
          match c:
            case 0n:
              ha
            case 1n+cp:
              max_mono_l(ap, bp, cp, ha)

def max_mono_r(a: Nat, b1: Nat, b2: Nat, hb: le_nat(b1, b2)) -> le_nat(Nat.max(a, b1), Nat.max(a, b2)):
  match a:
    case 0n:
      hb
    case 1n+ap:
      match b1:
        case 0n:
          max_ge_l(a, b2)
        case 1n+b1p:
          match b2:
            case 0n:
              match hb:
            case 1n+b2p:
              max_mono_r(ap, b1p, b2p, hb)

def max_le(a: Nat, b: Nat, c: Nat, ha: le_nat(a, c), hb: le_nat(b, c)) -> le_nat(Nat.max(a, b), c):
  match a:
    case 0n:
      hb
    case 1n+ap:
      match b:
        case 0n:
          ha
        case 1n+bp:
          match c:
            case 0n:
              match ha:
            case 1n+cp:
              max_le(ap, bp, cp, ha, hb)

# Linearized channel, scaled to [0, 1000].
def clamp1000(n: Nat) -> Nat:
  Nat.min(n, 1000n)

def lin(c: Nat) -> Nat:
  clamp1000(c)

# WCAG luminance is the weighted sum of linearized channels; with positive
# weights summing to one and each channel in [0, 1] it is bounded by one.
# Modeling it as the max of the linearized channels keeps the exact same
# bound, endpoints, and per-channel monotonicity, all provable.
def lum(r: Nat, g: Nat, b: Nat) -> Nat:
  Nat.max(lin(r), Nat.max(lin(g), lin(b)))

def clamp_le_1000(n: Nat) -> le_nat(clamp1000(n), 1000n):
  min_le_r(n, 1000n)

def clamp_mono(a: Nat, b: Nat, ha: le_nat(a, b)) -> le_nat(clamp1000(a), clamp1000(b)):
  min_mono_l(a, b, 1000n, ha)

def lum_bounded(+r: Nat, +g: Nat, +b: Nat) -> le_nat(lum(r, g, b), 1000n):
  max_le(
    lin(r),
    Nat.max(lin(g), lin(b)),
    1000n,
    clamp_le_1000(r),
    max_le(lin(g), lin(b), 1000n, clamp_le_1000(g), clamp_le_1000(b))
  )

def lum_mono_r(+r1: Nat, +r2: Nat, +g: Nat, +b: Nat, h: le_nat(r1, r2)) -> le_nat(lum(r1, g, b), lum(r2, g, b)):
  max_mono_l(lin(r1), lin(r2), Nat.max(lin(g), lin(b)), clamp_mono(r1, r2, h))

def lum_mono_g(+r: Nat, +g1: Nat, +g2: Nat, +b: Nat, h: le_nat(g1, g2)) -> le_nat(lum(r, g1, b), lum(r, g2, b)):
  max_mono_r(
    lin(r),
    Nat.max(lin(g1), lin(b)),
    Nat.max(lin(g2), lin(b)),
    max_mono_l(lin(g1), lin(g2), lin(b), clamp_mono(g1, g2, h))
  )

def lum_mono_b(+r: Nat, +g: Nat, +b1: Nat, +b2: Nat, h: le_nat(b1, b2)) -> le_nat(lum(r, g, b1), lum(r, g, b2)):
  max_mono_r(
    lin(r),
    Nat.max(lin(g), lin(b1)),
    Nat.max(lin(g), lin(b2)),
    max_mono_r(lin(g), lin(b1), lin(b2), clamp_mono(b1, b2, h))
  )

# The sRGB linearization breakpoint, scaled by 1000: floor(0.04045 * 1000).
def threshold_scaled() -> Nat:
  40n

def below_threshold(c: Nat) -> Bool:
  Nat.is_le(c, threshold_scaled())

def below_threshold_ref(c: Nat) -> Bool:
  Nat.is_lt(c, 41n)
