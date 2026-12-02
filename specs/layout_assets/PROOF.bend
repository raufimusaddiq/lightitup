import Base
import ./LAWS.bend as Laws
import ./model.bend as M

# ===========================================================================
# Shared arithmetic helper
# ===========================================================================

law nat_lt_succ_le:
  for n: Nat
  for c: Nat
  {Nat.is_lt(c, 1n+n) == Nat.is_le(c, n) : Bool}

def nat_lt_succ_le(n, c):
  match n:
    case 0n:
      match c:
        case 0n:
          {==}
        case 1n+cp:
          match cp:
            case 0n:
              {==}
            case 1n+cp2:
              {==}
    case 1n+np:
      match c:
        case 0n:
          {==}
        case 1n+cp:
          nat_lt_succ_le(np, cp)

# ===========================================================================
# 1. Typography inheritance and non-leakage
# ===========================================================================

def Laws.typography_missing_inherits_parent(p):
  {==}

def Laws.typography_present_overrides_parent(p, v):
  {==}

def Laws.typography_inheritance_pointwise(p, c):
  match p:
    case M.Typo{a0, a1, a2, a3, a4, a5, a6, a7, a8, a9}:
      match c:
        case M.Typo{b0, b1, b2, b3, b4, b5, b6, b7, b8, b9}:
          {==}

def Laws.background_never_inherited(p, c):
  match p:
    case M.Style{pt, pb, pp, pr}:
      match c:
        case M.Style{ct, cb, cp, cr}:
          {==}

def Laws.padding_never_inherited(p, c):
  match p:
    case M.Style{pt, pb, pp, pr}:
      match c:
        case M.Style{ct, cb, cp, cr}:
          {==}

def Laws.border_radius_never_inherited(p, c):
  match p:
    case M.Style{pt, pb, pp, pr}:
      match c:
        case M.Style{ct, cb, cp, cr}:
          {==}

# ===========================================================================
# 2. CSS quad expansion
# ===========================================================================

def Laws.css_quad_one(a):
  {==}

def Laws.css_quad_two(v, h):
  {==}

def Laws.css_quad_three(t, h, b):
  {==}

def Laws.css_quad_four(t, r, b, l):
  {==}

def Laws.css_quad_idempotent(q):
  match q:
    case M.Q{t, r, b, l}:
      {==}

def Laws.css_nonfinite_token_rejected(t, h):
  match t:
    case M.TFin{n}:
      match h:
    case M.TNaN{}:
      {==}
    case M.TInf{}:
      {==}

def Laws.css_nonfinite_quad_rejected(a, b, c, d, h):
  match a:
    case M.TFin{an}:
      match b:
        case M.TFin{bn}:
          match c:
            case M.TFin{cn}:
              match d:
                case M.TFin{dn}:
                  match h:
                case M.TNaN{}:
                  match h:
                    case Unit{}:
                      {==}
                case M.TInf{}:
                  match h:
                    case Unit{}:
                      {==}
            case M.TNaN{}:
              match h:
                case Unit{}:
                  {==}
            case M.TInf{}:
              match h:
                case Unit{}:
                  {==}
        case M.TNaN{}:
          match h:
            case Unit{}:
              {==}
        case M.TInf{}:
          match h:
            case Unit{}:
              {==}
    case M.TNaN{}:
      match h:
        case Unit{}:
          {==}
    case M.TInf{}:
      match h:
        case Unit{}:
          {==}

# ===========================================================================
# 3. Hit-region and layout-report invariants
# ===========================================================================

def Laws.hit_region_positive_area(w, h, p):
  match w:
    case 0n:
      match p:
    case 1n+wp:
      match h:
        case 0n:
          match p:
        case 1n+hp:
          match p:
            case Unit{}:
              {==}

def Laws.hit_region_rejects_nonpositive(w, h, n):
  match w:
    case 0n:
      match n:
        case Unit{}:
          {==}
    case 1n+wp:
      match h:
        case 0n:
          match n:
            case Unit{}:
              {==}
        case 1n+hp:
          match n:

def Laws.transparent_box_excluded(o, hv, h):
  match hv:
    case True{}:
      %Equal.sym(Bool, M.transparent(o), True{}, h) : {Bool.or(False{}, Bool.and(True{}, Bool.not(_))) == False{} : Bool}
      {==}
    case False{}:
      {==}

def Laws.hidden_node_never_clipped(z, c):
  {==}

def Laws.hidden_node_never_zero_sized(z, c):
  {==}

def Laws.paint_order_root_first(id, left, right):
  {==}

def Laws.paint_order_leaf_singleton(id):
  {==}

def Laws.paint_order_parent_before_child(id, cid, right):
  {==}

# ===========================================================================
# 4. Asset URI confinement
# ===========================================================================

def Laws.data_uri_allowed(cs, hb):
  {==}

def Laws.http_uri_rejected(cs, hb):
  {==}

def Laws.file_uri_rejected(cs, hb):
  {==}

def Laws.other_uri_rejected(cs, hb):
  {==}

def Laws.asset_requires_base(cs):
  match cs:
    case Nil{}:
      {==}
    case Con{h, t}:
      match h:
        case M.CNormal{}:
          {==}
        case M.CParent{}:
          {==}
        case M.CAbs{}:
          {==}
        case M.CUnc{}:
          {==}

def Laws.asset_empty_path_rejected(hb):
  {==}

def Laws.asset_normal_component_preserved(hb, cs):
  {==}

def Laws.asset_parent_dir_rejected(hb, cs):
  {==}

def Laws.asset_absolute_rejected(hb, cs):
  {==}

def Laws.asset_unc_rejected(hb, cs):
  {==}

# ===========================================================================
# 5. WCAG relative luminance
# ===========================================================================

def Laws.wcag_luminance_bounded(r, g, b):
  M.lum_bounded(r, g, b)

def Laws.wcag_luminance_nonnegative(r, g, b):
  Unit{}

def Laws.wcag_luminance_black_zero(n):
  {==}

def Laws.wcag_luminance_white_one(n):
  {==}

def Laws.wcag_monotone_r(r1, r2, g, b, h):
  M.lum_mono_r(r1, r2, g, b, h)

def Laws.wcag_monotone_g(r, g1, g2, b, h):
  M.lum_mono_g(r, g1, g2, b, h)

def Laws.wcag_monotone_b(r, g, b1, b2, h):
  M.lum_mono_b(r, g, b1, b2, h)

def Laws.srgb_threshold_consistent(c):
  nat_lt_succ_le(40n, c)
