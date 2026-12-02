import model.bend as model

# ---------------------------------------------------------------------------
# T-9 laws.  Every law is universally quantified over arbitrary inputs.
# ---------------------------------------------------------------------------

# ----- AABB join-semilattice ----------------------------------------------

law aabb_union_commutative:
  for a: model.Box
  for b: model.Box
  model.box_eq(model.box_union(a, b), model.box_union(b, a))

law aabb_union_associative:
  for a: model.Box
  for b: model.Box
  for c: model.Box
  model.box_eq(
    model.box_union(model.box_union(a, b), c),
    model.box_union(a, model.box_union(b, c))
  )

law aabb_union_idempotent:
  for a: model.Box
  model.box_eq(model.box_union(a, a), a)

law aabb_union_contains_left:
  for a: model.Box
  for b: model.Box
  model.box_inside(a, model.box_union(a, b))

law aabb_union_contains_right:
  for a: model.Box
  for b: model.Box
  model.box_inside(b, model.box_union(a, b))

# ----- Matrix identity + determinant guard --------------------------------

law mat2_identity_left:
  for m: model.Mat2
  model.mat2_eq(model.mat2_mul(model.mat2_ident(), m), m)

law mat2_identity_right:
  for m: model.Mat2
  model.mat2_eq(model.mat2_mul(m, model.mat2_ident()), m)

law inverse_nan_is_identity:
  for n: Nat
  {model.mat4_inverse_model(model.DNaN{}) == model.IIdent{} : model.Inv}

law inverse_inf_is_identity:
  for n: Nat
  for neg: Bool
  {model.mat4_inverse_model(model.DInf{neg}) == model.IIdent{} : model.Inv}

law inverse_tiny_det_is_identity:
  for n: Nat
  {model.mat4_inverse_model(model.DSmall{n}) == model.IIdent{} : model.Inv}

law inverse_never_undefined:
  for d: model.Det
  {model.inv_is_defined(model.mat4_inverse_model(d)) == True{} : Bool}

# ----- Orbit camera -------------------------------------------------------

law orbit_pitch_clamped:
  for p: Nat
  model.pitch_ok(p)

law orbit_distance_clamped:
  for +d: Nat
  model.dist_ok(d)

law orbit_zoom_clamped:
  for +old: Nat
  for +steps: Nat
  model.dist_ok(model.zoom_dist(old, steps))

law orbit_drag_nan_x_noop:
  for o: model.OrbitState
  for dy: model.Num
  {model.drag(o, model.NNaN{}, dy) == o : model.OrbitState}

law orbit_drag_nan_y_noop:
  for o: model.OrbitState
  for dx: model.Num
  {model.drag(o, dx, model.NNaN{}) == o : model.OrbitState}

law orbit_drag_inf_x_noop:
  for o: model.OrbitState
  for dy: model.Num
  {model.drag(o, model.NInf{}, dy) == o : model.OrbitState}

law orbit_drag_inf_y_noop:
  for o: model.OrbitState
  for dx: model.Num
  {model.drag(o, dx, model.NInf{}) == o : model.OrbitState}

law orbit_round_trip:
  for c: model.Cam
  {model.orbit_position(model.from_camera(c)) == c : model.Cam}

# ----- Picking and culling soundness --------------------------------------

law tri_aabb_contains_points:
  for t: model.Tri
  model.all_inside(model.tri_pts(t), model.tri_aabb(t))

law ray_aabb_never_false_culls:
  for t: model.Tri
  for max_t: Nat
  for ht: model.le(model.tri_hit_t(t), max_t)
  model.ray_aabb_accepts(
    model.tri_hit(t),
    model.tri_aabb(t),
    model.tri_hit_t(t),
    max_t
  )

law reverse_ray_misses:
  for t: model.Int
  {model.mt_hit(False{}, t) == model.HMiss{} : model.Hit}

law pick_selects_closest:
  for hl: model.HitList
  model.le_all(model.min_hit(hl), hl)

# ----- Shadow projections -------------------------------------------------

law shadow_ndc_in_unit:
  for v: Nat
  for e: model.Ext
  model.ndc_unit(v, e)

law shadow_depth_in_unit:
  for v: Nat
  for e: model.Ext
  model.ndc_depth_unit(v, e)

law shadow_ortho_corners_in_ndc:
  for x: Nat
  for y: Nat
  for z: Nat
  for ex: model.Ext
  for ey: model.Ext
  for ez: model.Ext
  model.ndc_unit(x, ex) & (model.ndc_unit(y, ey) & model.ndc_depth_unit(z, ez))

law spot_angle_finite:
  for a: Nat
  model.spot_angle_ok(a)

law spot_angle_nonfinite_safe:
  for n: model.Num
  for m: model.Num
  model.le(0n, model.safe_angle(n)) & model.le(model.safe_angle(m), 1800n)

law spot_coords_nonfinite_safe:
  for n: model.Num
  for m: model.Num
  model.le(0n, model.safe_coord(n)) & model.le(0n, model.safe_coord(m))
