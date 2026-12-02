import Base
import ./model.bend as model

# ---------------------------------------------------------------------------
# T-4 laws: window placement, monitor selection, edge snapping, hotkey chords.
# Every law is universally quantified over arbitrary inputs; proofs live in
# PROOF.bend as `def Laws.<name>`.
# ---------------------------------------------------------------------------

# ----- 1. clamp_to_rect ----------------------------------------------------

# clamp_to_rect clamps each axis with place_axis; clamping an already
# clamped rect is therefore idempotent.
law clamp_idempotent:
  for +r: model.Rect
  for +b: model.Rect
  {model.clamp_to_rect(model.clamp_to_rect(r, b), b) == model.clamp_to_rect(r, b) : model.Rect}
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

# ----- 3b. Selection fallback and primary-monitor properties ---------------

# An absent TName falls back to the primary monitor.
law select_name_absent_falls_back:
  for +m: model.Mon
  for +rest: model.MonList
  for +name: model.Mid
  for h: {model.has_id(name, model.MCons{m, rest}) == False{} : Bool}
  {model.select_monitor(model.TName{name}, model.MCons{m, rest})
     == Some{model.primary_mon(model.MCons{m, rest})} : Maybe<model.Mon>}

# An out-of-bounds TIndex falls back to the primary monitor.
law select_index_oob_falls_back:
  for +m: model.Mon
  for +rest: model.MonList
  for +n: Nat
  for h: {Nat.is_le(model.len(model.MCons{m, rest}), n) == True{} : Bool}
  {model.select_monitor(model.TIndex{n}, model.MCons{m, rest})
     == Some{model.primary_mon(model.MCons{m, rest})} : Maybe<model.Mon>}

# If the list has a primary, primary_mon is primary.
law primary_mon_is_primary:
  for +l: model.MonList
  for h: {model.has_primary(l) == True{} : Bool}
  {model.mon_primary(model.primary_mon(l)) == True{} : Bool}

# With no primary, primary_mon falls back to the head monitor.
law primary_mon_head_fallback:
  for +m: model.Mon
  for +rest: model.MonList
  for h: {model.has_primary(model.MCons{m, rest}) == False{} : Bool}
  {model.primary_mon(model.MCons{m, rest}) == m : model.Mon}

# ----- 4. snap_rect_to_edges ----------------------------------------------

law snap_preserves_width:
  for +r: model.Rect
  for +wa: model.Rect
  for +t: Nat
  {model.rect_w(model.snap_rect_to_edges(r, wa, t)) == model.rect_w(r) : Nat}

law snap_preserves_height:
  for +r: model.Rect
  for +wa: model.Rect
  for +t: Nat
  {model.rect_h(model.snap_rect_to_edges(r, wa, t)) == model.rect_h(r) : Nat}

# Per-axis snap displacement, and idempotence of the snapped rect.
law snap_displacement_x:
  for +r: model.Rect
  for +wa: model.Rect
  for +t: Nat
  {Nat.is_le(model.dist(model.rect_x(model.snap_rect_to_edges(r, wa, t)), model.rect_x(r)), t) == True{} : Bool}

law snap_displacement_y:
  for +r: model.Rect
  for +wa: model.Rect
  for +t: Nat
  {Nat.is_le(model.dist(model.rect_y(model.snap_rect_to_edges(r, wa, t)), model.rect_y(r)), t) == True{} : Bool}

law snap_idempotent:
  for +r: model.Rect
  for +wa: model.Rect
  for +t: Nat
  {model.snap_rect_to_edges(model.snap_rect_to_edges(r, wa, t), wa, t)
     == model.snap_rect_to_edges(r, wa, t) : model.Rect}
# ----- 5. parse_hotkey_chord ----------------------------------------------

# Chords are token lists folded by parse_hotkey_chord; the parsed mods are
# independent of modifier-token order.
law hotkey_modifier_commutes:
  for +a: model.Mod
  for +b: model.Mod
  for +rest: model.Tokens
  {model.parsed_mods(model.parse_hotkey_chord(model.TCons{model.ModTok{a}, model.TCons{model.ModTok{b}, rest}}))
     == model.parsed_mods(model.parse_hotkey_chord(model.TCons{model.ModTok{b}, model.TCons{model.ModTok{a}, rest}})) : model.Mods}

# A duplicated modifier token does not change the parsed mods.
law hotkey_modifier_idempotent:
  for +a: model.Mod
  for +rest: model.Tokens
  {model.parsed_mods(model.parse_hotkey_chord(model.TCons{model.ModTok{a}, model.TCons{model.ModTok{a}, rest}}))
     == model.parsed_mods(model.parse_hotkey_chord(model.TCons{model.ModTok{a}, rest})) : model.Mods}

law hotkey_norepeat_always_set:
  for +ts: model.Tokens
  {model.parsed_norepeat(model.parse_hotkey_chord(ts)) == True{} : Bool}

law hotkey_key_count_governs_acceptance:
  for +ts: model.Tokens
  {model.parsed_ok(model.parse_hotkey_chord(ts)) == model.valid_key_count(model.key_count(ts)) : Bool}

law hotkey_rejects_zero_keys:
  for +ts: model.Tokens
  for h: {model.key_count(ts) == 0n : Nat}
  {model.parsed_ok(model.parse_hotkey_chord(ts)) == False{} : Bool}

law hotkey_rejects_two_or_more_keys:
  for +ts: model.Tokens
  for k: Nat
  for h: {model.key_count(ts) == (2n + k : Nat) : Nat}
  {model.parsed_ok(model.parse_hotkey_chord(ts)) == False{} : Bool}

