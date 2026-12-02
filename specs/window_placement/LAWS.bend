import Base
import ./model.bend as model

# ---------------------------------------------------------------------------
# T-4 laws: window placement, monitor selection, edge snapping, hotkey chords.
# Every law is universally quantified over arbitrary inputs; proofs live in
# PROOF.bend as `def Laws.<name>`.
# ---------------------------------------------------------------------------

# ----- 1. clamp_to_rect ----------------------------------------------------

# clamp_to_rect clamps each axis with place_axis; clamping an already
# clamped axis is therefore idempotent.
law clamp_idempotent:
  for +v: Nat
  for +lo: Nat
  for +s: Nat
  {model.place_axis(model.place_axis(v, lo, s), lo, s) == model.place_axis(v, lo, s) : Nat}
law clamp_preserves_width:
  for +r: model.Rect
  for +b: model.Rect
  {model.rect_w(model.clamp_to_rect(r, b)) == model.rect_w(r) : Nat}

law clamp_preserves_height:
  for +r: model.Rect
  for +b: model.Rect
  {model.rect_h(model.clamp_to_rect(r, b)) == model.rect_h(r) : Nat}

# Containment when the rect fits: the left/top edge is respected and the
# right/bottom edge never passes the bounds' right/bottom edge.
law clamp_contained_left:
  for +r: model.Rect
  for +b: model.Rect
  for h: {Nat.is_le(model.rect_w(r), model.rect_w(b)) == True{} : Bool}
  {Nat.is_le(model.rect_x(b), model.rect_x(model.clamp_to_rect(r, b))) == True{} : Bool}

law clamp_contained_right:
  for +r: model.Rect
  for +b: model.Rect
  for h: {Nat.is_le(model.rect_w(r), model.rect_w(b)) == True{} : Bool}
  {Nat.is_le(model.rect_x(model.clamp_to_rect(r, b)),
             Nat.add(model.rect_x(b), Nat.sub(model.rect_w(b), model.rect_w(r)))) == True{} : Bool}

law clamp_contained_top:
  for +r: model.Rect
  for +b: model.Rect
  for h: {Nat.is_le(model.rect_h(r), model.rect_h(b)) == True{} : Bool}
  {Nat.is_le(model.rect_y(b), model.rect_y(model.clamp_to_rect(r, b))) == True{} : Bool}

law clamp_contained_bottom:
  for +r: model.Rect
  for +b: model.Rect
  for h: {Nat.is_le(model.rect_h(r), model.rect_h(b)) == True{} : Bool}
  {Nat.is_le(model.rect_y(model.clamp_to_rect(r, b)),
             Nat.add(model.rect_y(b), Nat.sub(model.rect_h(b), model.rect_h(r)))) == True{} : Bool}
# Oversized rects pin to the bounds' origin on each axis.
law clamp_oversized_x:
  for +r: model.Rect
  for +b: model.Rect
  for h: {Nat.is_lt(model.rect_w(b), model.rect_w(r)) == True{} : Bool}
  {model.rect_x(model.clamp_to_rect(r, b)) == model.rect_x(b) : Nat}

law clamp_oversized_y:
  for +r: model.Rect
  for +b: model.Rect
  for h: {Nat.is_lt(model.rect_h(b), model.rect_h(r)) == True{} : Bool}
  {model.rect_y(model.clamp_to_rect(r, b)) == model.rect_y(b) : Nat}

# ----- 2. resolve_widget_rect ---------------------------------------------

law resolve_positive_width:
  for +cfg: model.WinCfg
  for +w: Nat
  for +h: Nat
  for +l: model.MonList
  {Nat.is_le(1n, model.rect_w(model.resolve_widget_rect(cfg, w, h, l))) == True{} : Bool}

law resolve_positive_height:
  for +cfg: model.WinCfg
  for +w: Nat
  for +h: Nat
  for +l: model.MonList
  {Nat.is_le(1n, model.rect_h(model.resolve_widget_rect(cfg, w, h, l))) == True{} : Bool}

# ----- 3. select_monitor / is_target_monitor_connected ---------------------

# Any non-empty monitor list resolves to some monitor, for every target.
law select_totality:
  for +m: model.Mon
  for +rest: model.MonList
  for t: model.Target
  {model.is_some(model.select_monitor(t, model.MCons{m, rest})) == True{} : Bool}

# The empty list is the only way selection fails.
law select_nil:
  for t: model.Target
  {model.select_monitor(t, model.MNil{}) == None{} : Maybe<model.Mon>}

law select_primary_target:
  for +m: model.Mon
  for +rest: model.MonList
  {model.select_monitor(model.TPrimary{}, model.MCons{m, rest})
     == Some{model.primary_mon(model.MCons{m, rest})} : Maybe<model.Mon>}

# Exact index/name hits never fall back.
law select_exact_index0:
  for m: model.Mon
  for +rest: model.MonList
  {model.select_monitor(model.TIndex{0n}, model.MCons{m, rest}) == Some{m} : Maybe<model.Mon>}

law select_exact_name:
  for m: model.Mon
  for +rest: model.MonList
  {model.select_monitor(model.TName{model.mon_mid(m)}, model.MCons{m, rest}) == Some{m} : Maybe<model.Mon>}

# Connection agrees with exact membership, never with the fallback.
law connected_agrees_with_exact_name:
  for name: model.Mid
  for +l: model.MonList
  {model.is_target_monitor_connected(model.TName{name}, l) == model.has_id(name, l) : Bool}

law connected_nil:
  for t: model.Target
  {model.is_target_monitor_connected(t, model.MNil{}) == False{} : Bool}

law connected_index_bound:
  for n: Nat
  for +l: model.MonList
  {model.is_target_monitor_connected(model.TIndex{n}, l) == Nat.is_lt(n, model.len(l)) : Bool}

law connected_primary_alive:
  for +m: model.Mon
  for +rest: model.MonList
  {model.is_target_monitor_connected(model.TPrimary{}, model.MCons{m, rest}) == True{} : Bool}

law connected_absent_name:
  for name: model.Mid
  for +l: model.MonList
  for h: {model.has_id(name, l) == False{} : Bool}
  {model.is_target_monitor_connected(model.TName{name}, l) == False{} : Bool}

# ----- 4. snap_rect_to_edges ----------------------------------------------

law snap_preserves_width:
  for +r: model.Rect
  for +wa: model.Rect
  for t: Nat
  {model.rect_w(model.snap_rect_to_edges(r, wa, t)) == model.rect_w(r) : Nat}

law snap_preserves_height:
  for +r: model.Rect
  for +wa: model.Rect
  for t: Nat
  {model.rect_h(model.snap_rect_to_edges(r, wa, t)) == model.rect_h(r) : Nat}

# Per-axis snap decision (the one snap_rect_to_edges applies to x and y).
# 	ake is the within-threshold classification of  against candidate c.
law snap_displacement:
  for +v: Nat
  for +c: Nat
  for +t: Nat
  for take: Bool
  for h: {model.within(v, c, t) == take : Bool}
  {Nat.is_le(model.dist(model.snap_bool(v, c, t, take), v), t) == True{} : Bool}

law snap_idempotent:
  for +v: Nat
  for +c: Nat
  for +t: Nat
  for take: Bool
  for h: {model.within(v, c, t) == take : Bool}
  {model.snap_bool(model.snap_bool(v, c, t, take), c, t, model.within(model.snap_bool(v, c, t, take), c, t))
     == model.snap_bool(v, c, t, take) : Nat}
# ----- 5. parse_hotkey_chord ----------------------------------------------

law hotkey_modifier_commutes:
  for +s: model.Mods
  for a: model.Mod
  for b: model.Mod
  {model.set_mod(a, model.set_mod(b, s)) == model.set_mod(b, model.set_mod(a, s)) : model.Mods}

law hotkey_modifier_idempotent:
  for +s: model.Mods
  for a: model.Mod
  {model.set_mod(a, model.set_mod(a, s)) == model.set_mod(a, s) : model.Mods}

law hotkey_norepeat_always_set:
  for n: Nat
  for +s: model.Mods
  {model.parsed_norepeat(model.parse_hotkey_chord(n, s)) == True{} : Bool}

law hotkey_key_count_governs_acceptance:
  for n: Nat
  for +s: model.Mods
  {model.parsed_ok(model.parse_hotkey_chord(n, s)) == model.valid_key_count(n) : Bool}

law hotkey_rejects_zero_keys:
  for +s: model.Mods
  {model.parsed_ok(model.parse_hotkey_chord(0n, s)) == False{} : Bool}

law hotkey_rejects_two_or_more_keys:
  for +k: Nat
  for +s: model.Mods
  {model.parsed_ok(model.parse_hotkey_chord((2n + k : Nat), s)) == False{} : Bool}




