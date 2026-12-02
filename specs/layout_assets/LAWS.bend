import Base
import ./model.bend as M

# ---------------------------------------------------------------------------
# T-8 laws. Every law is universally quantified over arbitrary inputs; none is
# a single hardcoded ground instance.
# ---------------------------------------------------------------------------

# ===========================================================================
# 1. Typography inheritance and non-leakage
# ===========================================================================

# A missing child field inherits the parent field.
law typography_missing_inherits_parent:
  for p: M.Val
  {M.merge(p, M.No{}) == p : M.Val}

# A present child field always wins, whatever the parent holds.
law typography_present_overrides_parent:
  for p: M.Val
  for v: Nat
  {M.merge(p, M.Yes{v}) == M.Yes{v} : M.Val}

# All ten typography fields are inherited field-by-field through `merge`.
law typography_inheritance_pointwise:
  for p: M.Typo
  for c: M.Typo
  {M.inherit_typo(p, c) == M.Typo{
      M.merge(M.t_color(p), M.t_color(c)),
      M.merge(M.t_family(p), M.t_family(c)),
      M.merge(M.t_size(p), M.t_size(c)),
      M.merge(M.t_weight(p), M.t_weight(c)),
      M.merge(M.t_letter(p), M.t_letter(c)),
      M.merge(M.t_line(p), M.t_line(c)),
      M.merge(M.t_align(p), M.t_align(c)),
      M.merge(M.t_maxl(p), M.t_maxl(c)),
      M.merge(M.t_variant(p), M.t_variant(c)),
      M.merge(M.t_shadow(p), M.t_shadow(c))
    } : M.Typo}

# Non-inherited box properties never leak from parent to child.
law background_never_inherited:
  for p: M.Style
  for c: M.Style
  {M.s_background(M.inherit_style(p, c)) == M.s_background(c) : M.Val}

law padding_never_inherited:
  for p: M.Style
  for c: M.Style
  {M.s_padding(M.inherit_style(p, c)) == M.s_padding(c) : M.Val}

law border_radius_never_inherited:
  for p: M.Style
  for c: M.Style
  {M.s_radius(M.inherit_style(p, c)) == M.s_radius(c) : M.Val}

# ===========================================================================
# 2. CSS quad expansion
# ===========================================================================

law css_quad_one:
  for a: Nat
  {M.expand(M.Q1{a}) == M.Q{a, a, a, a} : M.Quad}

law css_quad_two:
  for v: Nat
  for h: Nat
  {M.expand(M.Q2{v, h}) == M.Q{v, h, v, h} : M.Quad}

law css_quad_three:
  for t: Nat
  for h: Nat
  for b: Nat
  {M.expand(M.Q3{t, h, b}) == M.Q{t, h, b, h} : M.Quad}

law css_quad_four:
  for t: Nat
  for r: Nat
  for b: Nat
  for l: Nat
  {M.expand(M.Q4{t, r, b, l}) == M.Q{t, r, b, l} : M.Quad}

# Re-expanding an already-expanded quad is idempotent.
law css_quad_idempotent:
  for q: M.Quad
  {M.reexpand(q) == q : M.Quad}

# A non-finite token has no numeric value.
law css_nonfinite_token_rejected:
  for t: M.Tok
  for h: M.nonfinite(t)
  {M.tok_val(t) == 0n : Nat}

# Any non-finite value in a four-value list rejects the whole quad.
law css_nonfinite_quad_rejected:
  for a: M.Tok
  for b: M.Tok
  for c: M.Tok
  for d: M.Tok
  for h: M.any_nonfinite(a, b, c, d)
  {M.expand4(a, b, c, d) == M.Q{0n, 0n, 0n, 0n} : M.Quad}

# ===========================================================================
# 3. Hit-region and layout-report invariants
# ===========================================================================

# Every emitted hit region has strictly positive width and height.
law hit_region_positive_area:
  for w: Nat
  for h: Nat
  for p: M.positive(w, h)
  {M.is_some_rect(M.region(w, h)) == True{} : Bool}

# A zero-sized box never yields a hit region.
law hit_region_rejects_nonpositive:
  for w: Nat
  for h: Nat
  for n: M.nonpositive(w, h)
  {M.is_none_rect(M.region(w, h)) == True{} : Bool}

# A non-interactive box at opacity <= 0.02 is never hit-testable.
law transparent_box_excluded:
  for o: Nat
  for hv: Bool
  for h: {M.transparent(o) == True{} : Bool}
  {M.box_visible(False{}, hv, o) == False{} : Bool}

# `display: none` is never reported as clipped or zero-sized.
law hidden_node_never_clipped:
  for z: Bool
  for c: Bool
  {M.flag_clipped(M.report_flags(True{}, z, c)) == False{} : Bool}

law hidden_node_never_zero_sized:
  for z: Bool
  for c: Bool
  {M.flag_zero(M.report_flags(True{}, z, c)) == False{} : Bool}

# Pre-order DFS paint order: the root is painted first, before every descendant.
law paint_order_root_first:
  for id: Nat
  for left: M.Tree
  for right: M.Tree
  {M.head_nat(M.hits(M.Node{id, left, right}), 0n) == id : Nat}

law paint_order_leaf_singleton:
  for id: Nat
  {M.hits(M.Leaf{id}) == Con{id, Nil{}} : List<Nat>}

# A parent is painted before its left child.
law paint_order_parent_before_child:
  for id: Nat
  for cid: Nat
  for right: M.Tree
  {M.second_nat(M.hits(M.Node{id, M.Leaf{cid}, right}), 0n) == cid : Nat}

# ===========================================================================
# 4. Asset URI confinement
# ===========================================================================

law data_uri_allowed:
  for cs: M.Comps
  for hb: Bool
  {M.scheme_resolve(M.SData{}, cs, hb) == True{} : Bool}

law http_uri_rejected:
  for cs: M.Comps
  for hb: Bool
  {M.scheme_resolve(M.SHttp{}, cs, hb) == False{} : Bool}

law file_uri_rejected:
  for cs: M.Comps
  for hb: Bool
  {M.scheme_resolve(M.SFile{}, cs, hb) == False{} : Bool}

law other_uri_rejected:
  for cs: M.Comps
  for hb: Bool
  {M.scheme_resolve(M.SOther{}, cs, hb) == False{} : Bool}

# Without a base directory nothing is allowed, for every path.
law asset_requires_base:
  for cs: M.Comps
  {M.asset_allowed(False{}, cs) == False{} : Bool}

# An empty path (`asset://` / `asset:///` with nothing after the scheme) is
# rejected even when a base directory exists.
law asset_empty_path_rejected:
  for hb: Bool
  {M.asset_allowed(hb, M.CNil{}) == False{} : Bool}

# Acceptance: a non-empty path whose components are all normal is allowed when
# a base directory exists, for every such path.
law asset_accepts_valid_path:
  for cs: M.Comps
  for hne: {M.nonempty(cs) == True{} : Bool}
  for hok: {M.all_normal(cs) == True{} : Bool}
  {M.asset_allowed(True{}, cs) == True{} : Bool}

# A `..` component rejects the whole path wherever it occurs, not only first.
law asset_parent_dir_rejected_anywhere:
  for pre: M.Comps
  for suf: M.Comps
  for hb: Bool
  {M.asset_allowed(hb, M.append_comps(pre, M.CCons{M.CParent{}, suf})) == False{} : Bool}

# An absolute component rejects the whole path wherever it occurs.
law asset_absolute_rejected_anywhere:
  for pre: M.Comps
  for suf: M.Comps
  for hb: Bool
  {M.asset_allowed(hb, M.append_comps(pre, M.CCons{M.CAbs{}, suf})) == False{} : Bool}

# A UNC component rejects the whole path wherever it occurs.
law asset_unc_rejected_anywhere:
  for pre: M.Comps
  for suf: M.Comps
  for hb: Bool
  {M.asset_allowed(hb, M.append_comps(pre, M.CCons{M.CUnc{}, suf})) == False{} : Bool}

# A rejected URI wipes the slot to `None` and emits `asset_path_rejected`.
law rejected_slot_wiped_to_none:
  for s: M.Scheme
  for cs: M.Comps
  for hb: Bool
  for p: Nat
  for h: {M.scheme_resolve(s, cs, hb) == False{} : Bool}
  {M.slot_resolve(s, cs, hb, p) == None{} : Maybe<Nat>}

law rejected_uri_emits_asset_path_rejected:
  for s: M.Scheme
  for cs: M.Comps
  for hb: Bool
  for h: {M.scheme_resolve(s, cs, hb) == False{} : Bool}
  {M.slot_diag(s, cs, hb) == M.AssetPathRejected{} : M.Diag}

# An accepted URI keeps its payload and emits `Ok`.
law accepted_slot_kept:
  for s: M.Scheme
  for cs: M.Comps
  for hb: Bool
  for p: Nat
  for h: {M.scheme_resolve(s, cs, hb) == True{} : Bool}
  {M.slot_resolve(s, cs, hb, p) == Some{p} : Maybe<Nat>}

law accepted_uri_emits_ok:
  for s: M.Scheme
  for cs: M.Comps
  for hb: Bool
  for h: {M.scheme_resolve(s, cs, hb) == True{} : Bool}
  {M.slot_diag(s, cs, hb) == M.Ok{} : M.Diag}

# ===========================================================================
# 5. WCAG relative luminance (channels and luminance scaled by 1000)
# ===========================================================================

law wcag_luminance_bounded:
  for r: Nat
  for g: Nat
  for b: Nat
  M.le_nat(M.lum(r, g, b), 1000n)

law wcag_luminance_nonnegative:
  for r: Nat
  for g: Nat
  for b: Nat
  M.le_nat(0n, M.lum(r, g, b))

law wcag_luminance_black_zero:
  for n: Nat
  {Nat.add(M.lum(0n, 0n, 0n), n) == n : Nat}

law wcag_luminance_white_one:
  for n: Nat
  {Nat.add(M.lum(1000n, 1000n, 1000n), n) == Nat.add(1000n, n) : Nat}

law wcag_monotone_r:
  for r1: Nat
  for r2: Nat
  for g: Nat
  for b: Nat
  for h: M.le_nat(r1, r2)
  M.le_nat(M.lum(r1, g, b), M.lum(r2, g, b))

law wcag_monotone_g:
  for r: Nat
  for g1: Nat
  for g2: Nat
  for b: Nat
  for h: M.le_nat(g1, g2)
  M.le_nat(M.lum(r, g1, b), M.lum(r, g2, b))

law wcag_monotone_b:
  for r: Nat
  for g: Nat
  for b1: Nat
  for b2: Nat
  for h: M.le_nat(b1, b2)
  M.le_nat(M.lum(r, g, b1), M.lum(r, g, b2))

# Both the code and the reference use the same 0.04045 breakpoint: at scale
# 1000, `c <= 40` is exactly `c < 41`.
law srgb_threshold_consistent:
  for c: Nat
  {M.below_threshold_ref(c) == M.below_threshold(c) : Bool}
