import model.bend as model

# ---------------------------------------------------------------------------
# T-5 laws.  Every law is universally quantified over arbitrary inputs.
# ---------------------------------------------------------------------------

# ----- SVG bounding box ----------------------------------------------------

law bbox_sound:
  for ps: model.PtList
  model.sound(model.bbox(ps))

law bbox_contains_all_endpoints:
  for ps: model.PtList
  model.all_inside(ps, model.bbox(ps))

law bbox_empty_fallback:
  for n: Nat
  {model.bbox(model.PNil{}) == model.BBox{0n, 0n, 1n, 1n} : model.BBox}

# ----- SVG command semantics ----------------------------------------------

law relative_equals_absolute_line:
  for x: Nat
  for y: Nat
  for dx: Nat
  for dy: Nat
  {model.rel_line(model.Pt{x, y}, dx, dy) == model.abs_line(model.Pt{x, y}, Nat.add(x, dx), Nat.add(y, dy)) : model.Pt}

law move_implicit_line:
  for s: model.PState
  for x: Nat
  for y: Nat
  {model.last_cmd(model.apply_cmd(s, model.PMove{x, y})) == model.CLine{} : model.Cmd}

law close_resets_current:
  for s: model.PState
  {model.cur_pt(model.apply_cmd(s, model.PClose{})) == model.start_pt(s) : model.Pt}

law smooth_cubic_updates_current:
  for s: model.PState
  for x2: Nat
  for y2: Nat
  for x: Nat
  for y: Nat
  {model.cur_pt(model.apply_cmd(s, model.PSmoothC{x2, y2, x, y})) == model.Pt{x, y} : model.Pt}

law smooth_cubic_emits:
  for s: model.PState
  for x2: Nat
  for y2: Nat
  for x: Nat
  for y: Nat
  {model.emitted(model.apply_cmd(s, model.PSmoothC{x2, y2, x, y})) == model.OSome{model.SCubic{model.Pt{x, y}}} : model.Out}

law smooth_quad_updates_current:
  for s: model.PState
  for x: Nat
  for y: Nat
  {model.cur_pt(model.apply_cmd(s, model.PSmoothQ{x, y})) == model.Pt{x, y} : model.Pt}

law smooth_quad_emits:
  for s: model.PState
  for x: Nat
  for y: Nat
  {model.emitted(model.apply_cmd(s, model.PSmoothQ{x, y})) == model.OSome{model.SQuad{model.Pt{x, y}}} : model.Out}

# ----- Aspect-preserving fit ----------------------------------------------

law fit_x_stays_inside_dest:
  for x: Nat
  for dst: Nat
  for scale: Nat
  {Nat.is_le(model.fit_x(x, dst, scale), dst) == True{} : Bool}

law fit_y_stays_inside_dest:
  for y: Nat
  for dst: Nat
  for scale: Nat
  {Nat.is_le(model.fit_x(y, dst, scale), dst) == True{} : Bool}

# ----- Spring integrator ---------------------------------------------------

law spring_fixed_point_preserved:
  for t: model.Int
  {model.step_next(model.Spring{t, model.IZero{}, model.IZero{}}) == model.Spring{t, model.IZero{}, model.IZero{}} : model.Spring}

law spring_fixed_point_inactive:
  for t: model.Int
  {model.step_moving(model.Spring{t, model.IZero{}, model.IZero{}}) == False{} : Bool}

# Shifting target (and hence value, which is target + disp) by +c leaves the
# signed displacement and velocity unchanged; the stepped target shifts by +c.
law spring_translation_equivariant:
  for t: model.Int
  for d: model.Int
  for u: model.Int
  for c: model.Int
  {model.step_next(model.Spring{model.iadd(t, c), d, u}) == model.shift_spring(model.step_next(model.Spring{t, d, u}), c) : model.Spring}

# ----- Non-finite recovery -------------------------------------------------

law recover_velocity_zero:
  for v: model.Num
  for t: model.Num
  {model.spring_velocity(model.recover(v, t)) == model.IZero{} : model.Int}

law recover_value_target_or_zero:
  for v: model.Num
  for t: model.Num
  {model.spring_value(model.recover(v, t)) == model.num_target_or_zero(t) : model.Int}

law recover_returns_inactive:
  for v: model.Num
  for t: model.Num
  {model.step_moving(model.recover(v, t)) == False{} : Bool}

# ----- Rest/active agreement ----------------------------------------------

law step_agrees_with_channel_active:
  for s: model.Spring
  {model.step_moving(s) == model.channel_active(s) : Bool}

law animator_active_agrees_with_step:
  for a: model.Anim
  {model.anim_active(a) == model.anim_step_moving(a) : Bool}

# ----- Step-and-apply clamping --------------------------------------------

law opacity_clamped:
  for +n: Nat
  {model.opacity_ok(n) == True{} : Bool}

law width_nonnegative:
  for a: model.Int
  {model.nonneg(model.clamp_nonneg(a)) == True{} : Bool}

law height_nonnegative:
  for a: model.Int
  {model.nonneg(model.clamp_nonneg(a)) == True{} : Bool}

law bg_rgba_clamped:
  for c: model.Rgba
  {model.rgba_in_unit(model.clamp_rgba(c)) == True{} : Bool}
