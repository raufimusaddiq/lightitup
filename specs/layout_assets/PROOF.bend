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
  {==}

def Laws.asset_empty_path_rejected(hb):
  match hb:
    case True{}:
      {==}
    case False{}:
      {==}

def Laws.asset_accepts_valid_path(cs, hne, hok):
  %Equal.sym(Bool, M.all_normal(cs), True{}, hok) : {Bool.and(True{}, Bool.and(_, M.nonempty(cs))) == True{} : Bool}
  %Equal.sym(Bool, M.nonempty(cs), True{}, hne) : {Bool.and(True{}, Bool.and(True{}, _)) == True{} : Bool}
  {==}

def all_normal_parent_false(pre: M.Comps, suf: M.Comps) -> {M.all_normal(M.append_comps(pre, M.CCons{M.CParent{}, suf})) == False{} : Bool}:
  match pre:
    case M.CNil{}:
      {==}
    case M.CCons{h, t}:
      match h:
        case M.CNormal{}:
          all_normal_parent_false(t, suf)
        case M.CParent{}:
          {==}
        case M.CAbs{}:
          {==}
        case M.CUnc{}:
          {==}

def all_normal_abs_false(pre: M.Comps, suf: M.Comps) -> {M.all_normal(M.append_comps(pre, M.CCons{M.CAbs{}, suf})) == False{} : Bool}:
  match pre:
    case M.CNil{}:
      {==}
    case M.CCons{h, t}:
      match h:
        case M.CNormal{}:
          all_normal_abs_false(t, suf)
        case M.CParent{}:
          {==}
        case M.CAbs{}:
          {==}
        case M.CUnc{}:
          {==}

def all_normal_unc_false(pre: M.Comps, suf: M.Comps) -> {M.all_normal(M.append_comps(pre, M.CCons{M.CUnc{}, suf})) == False{} : Bool}:
  match pre:
    case M.CNil{}:
      {==}
    case M.CCons{h, t}:
      match h:
        case M.CNormal{}:
          all_normal_unc_false(t, suf)
        case M.CParent{}:
          {==}
        case M.CAbs{}:
          {==}
        case M.CUnc{}:
          {==}

def Laws.asset_parent_dir_rejected_anywhere(pre, suf, hb):
  match hb:
    case True{}:
      %Equal.sym(Bool, M.all_normal(M.append_comps(pre, M.CCons{M.CParent{}, suf})), False{}, all_normal_parent_false(pre, suf)) : {Bool.and(True{}, Bool.and(_, M.nonempty(M.append_comps(pre, M.CCons{M.CParent{}, suf})))) == False{} : Bool}
      {==}
    case False{}:
      {==}

def Laws.asset_absolute_rejected_anywhere(pre, suf, hb):
  match hb:
    case True{}:
      %Equal.sym(Bool, M.all_normal(M.append_comps(pre, M.CCons{M.CAbs{}, suf})), False{}, all_normal_abs_false(pre, suf)) : {Bool.and(True{}, Bool.and(_, M.nonempty(M.append_comps(pre, M.CCons{M.CAbs{}, suf})))) == False{} : Bool}
      {==}
    case False{}:
      {==}

def Laws.asset_unc_rejected_anywhere(pre, suf, hb):
  match hb:
    case True{}:
      %Equal.sym(Bool, M.all_normal(M.append_comps(pre, M.CCons{M.CUnc{}, suf})), False{}, all_normal_unc_false(pre, suf)) : {Bool.and(True{}, Bool.and(_, M.nonempty(M.append_comps(pre, M.CCons{M.CUnc{}, suf})))) == False{} : Bool}
      {==}
    case False{}:
      {==}

def Laws.rejected_slot_wiped_to_none(s, cs, hb, p, h):
  %Equal.sym(Bool, M.scheme_resolve(s, cs, hb), False{}, h) : {M.slot_keep(_, p) == None{} : Maybe<Nat>}
  {==}

def Laws.rejected_uri_emits_asset_path_rejected(s, cs, hb, h):
  %Equal.sym(Bool, M.scheme_resolve(s, cs, hb), False{}, h) : {M.diag_of(_) == M.AssetPathRejected{} : M.Diag}
  {==}

def Laws.accepted_slot_kept(s, cs, hb, p, h):
  %Equal.sym(Bool, M.scheme_resolve(s, cs, hb), True{}, h) : {M.slot_keep(_, p) == Some{p} : Maybe<Nat>}
  {==}

def Laws.accepted_uri_emits_ok(s, cs, hb, h):
  %Equal.sym(Bool, M.scheme_resolve(s, cs, hb), True{}, h) : {M.diag_of(_) == M.Ok{} : M.Diag}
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
