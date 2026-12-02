import model.bend as model

# ---------------------------------------------------------------------------
# T-10 laws.  Every law is universally quantified over arbitrary inputs.
# ---------------------------------------------------------------------------

# ----- Geometry: triangle indices and wireframe ---------------------------

law tri_index_count_divisible_by_three:
  for ts: model.Tris
  {model.mult3(model.flat_len(ts)) == True{} : Bool}

law wireframe_index_count_even:
  for ts: model.Tris
  {model.even(model.wire_len(ts)) == True{} : Bool}

law wireframe_has_no_duplicate_undirected_edges:
  for ts: model.Tris
  {model.nodup(model.wire_edges(ts)) == True{} : Bool}

law checked_indices_are_in_range:
  for ts: model.Tris
  for n: Nat
  for h: model.all_in_range_p(ts, n)
  {model.all_in_range(ts, n) == True{} : Bool}

# ----- Geometry: build_custom rejects bad input ---------------------------

law build_rejects_empty_positions:
  for pm: Bool
  for am: Bool
  for fi: Bool
  for ir: Bool
  for ul: Bool
  {model.build_valid(model.BuildSpec{False{}, pm, am, fi, ir, ul}) == False{} : Bool}

law build_rejects_non_multiple_of_three_positions:
  for pn: Bool
  for am: Bool
  for fi: Bool
  for ir: Bool
  for ul: Bool
  {model.build_valid(model.BuildSpec{pn, False{}, am, fi, ir, ul}) == False{} : Bool}

law build_rejects_mismatched_attributes:
  for pn: Bool
  for p3: Bool
  for fi: Bool
  for ir: Bool
  for ul: Bool
  {model.build_valid(model.BuildSpec{pn, p3, False{}, fi, ir, ul}) == False{} : Bool}

law build_rejects_non_finite_values:
  for pn: Bool
  for p3: Bool
  for am: Bool
  for ir: Bool
  for ul: Bool
  {model.build_valid(model.BuildSpec{pn, p3, am, False{}, ir, ul}) == False{} : Bool}

law build_rejects_out_of_range_indices:
  for pn: Bool
  for p3: Bool
  for am: Bool
  for fi: Bool
  for ul: Bool
  {model.build_valid(model.BuildSpec{pn, p3, am, fi, False{}, ul}) == False{} : Bool}

law build_rejects_too_many_vertices:
  for pn: Bool
  for p3: Bool
  for am: Bool
  for fi: Bool
  for ir: Bool
  {model.build_valid(model.BuildSpec{pn, p3, am, fi, ir, False{}}) == False{} : Bool}

law build_accepts_all_checks_passing:
  for n: Nat
  {model.build_valid(model.BuildSpec{True{}, True{}, True{}, True{}, True{}, True{}}) == True{} : Bool}

# ----- glTF: keyframe intervals -------------------------------------------

law keyframe_interval_indices_ordered:
  for ts: model.TimeList
  for t: Nat
  model.le(
    model.kf_i0(model.keyframe_interval(ts, t)),
    model.kf_i1(model.keyframe_interval(ts, t))
  )

law keyframe_interval_upper_within_last:
  for ts: model.TimeList
  for t: Nat
  model.le(
    model.kf_i1(model.keyframe_interval(ts, t)),
    model.last_idx(ts)
  )

law last_index_is_below_length:
  for first: Nat
  for tail: model.TimeList
  model.lt(
    model.last_idx(model.TimesMore{first, tail}),
    model.time_len(model.TimesMore{first, tail})
  )

law keyframe_interval_strictly_below_length:
  for first: Nat
  for tail: model.TimeList
  for t: Nat
  model.lt(
    model.kf_i1(model.keyframe_interval(model.TimesMore{first, tail}, t)),
    model.time_len(model.TimesMore{first, tail})
  )

law keyframe_fraction_is_unit:
  for ts: model.TimeList
  for t: Nat
  model.le(
    model.kf_num(model.keyframe_interval(ts, t)),
    model.kf_den(model.keyframe_interval(ts, t))
  )

law keyframe_clamps_at_or_before_first:
  for first: Nat
  for tail: model.TimeList
  for t: Nat
  for h: model.le(t, first)
  {model.keyframe_interval(model.TimesMore{first, tail}, t) == model.Kf{0n, 0n, 0n, 1n} : model.Kf}

law keyframe_clamps_at_or_after_last:
  for first: Nat
  for tail: model.TimeList
  for t: Nat
  for hlast: model.le(model.last_time(model.TimesMore{first, tail}), t)
  for hgt: model.lt(first, t)
  {model.keyframe_interval(model.TimesMore{first, tail}, t) == model.Kf{model.last_idx(model.TimesMore{first, tail}), model.last_idx(model.TimesMore{first, tail}), 0n, 1n} : model.Kf}

# ----- glTF: Hermite and quaternion evaluation ----------------------------

law hermite_left_endpoint:
  for den: Nat
  for p0: model.Int
  for m0: model.Int
  for p1: model.Int
  for m1: model.Int
  for dt: Nat
  {model.hermite_scaled(0n, den, p0, m0, p1, m1, dt) == model.iscale(model.pow3(den), p0) : model.Int}

law hermite_right_endpoint:
  for dn: Nat
  for p0: model.Int
  for m0: model.Int
  for p1: model.Int
  for m1: model.Int
  for dt: Nat
  {model.hermite_scaled(Nat.add(1n, dn), Nat.add(1n, dn), p0, m0, p1, m1, dt) == model.iscale(model.pow3(Nat.add(1n, dn)), p1) : model.Int}

law slerp_left_endpoint:
  for a: model.Quat
  for b: model.Quat
  {model.slerp_quat(a, b, model.TStart{}) == model.SPoint{a} : model.SlerpOut}

law slerp_right_endpoint_is_same_rotation:
  for a: model.Quat
  for b: model.Quat
  {model.same_rotation(
    model.out_point(model.slerp_quat(a, b, model.TEnd{})),
    b
  ) == True{} : Bool}

law slerp_antipodal_same_rotation:
  for a: model.Quat
  for b: model.Quat
  for t: model.TParam
  {model.slerp_quat(a, b, t) == model.slerp_quat(a, model.qneg(b), t) : model.SlerpOut}

law mat4_trs_antipodal_invariant:
  for tx: Nat
  for ty: Nat
  for tz: Nat
  for q: model.Quat
  for sx: Nat
  for sy: Nat
  for sz: Nat
  {model.mat4_trs(tx, ty, tz, model.qneg(q), sx, sy, sz) == model.mat4_trs(tx, ty, tz, q, sx, sy, sz) : model.Mat4}

# ----- glTF: rig pose finiteness ------------------------------------------

law pose_finite_excludes_non_finite_speed:
  for tf: Bool
  {model.pose_finite(tf, False{}) == False{} : Bool}

law pose_finite_excludes_non_finite_time:
  for sf: Bool
  {model.pose_finite(False{}, sf) == False{} : Bool}

law pose_finite_when_both_finite:
  for n: Nat
  {model.pose_finite(True{}, True{}) == True{} : Bool}

law pose_is_finite_matches_the_guard:
  for tf: Bool
  for sf: Bool
  {model.pose_is_finite(tf, sf) == model.pose_finite(tf, sf) : Bool}

# ----- Radiance RGBE (.hdr) ------------------------------------------------

law rgbe_zero_exponent_is_black:
  for r: Nat
  for g: Nat
  for b: Nat
  {model.rgbe_to_lin(model.Rgbe{r, g, b, 0n}) == model.Lin{model.IZero{}, model.IZero{}, model.IZero{}} : model.Lin}

law hdr_zero_height_rejected:
  for w: Nat
  {model.dims_ok(w, 0n) == False{} : Bool}

law hdr_zero_width_rejected:
  for h: Nat
  {model.dims_ok(0n, h) == False{} : Bool}

law hdr_too_wide_rejected:
  for w: Nat
  for h: Nat
  for hw: model.lt(8192n, w)
  {model.dims_ok(w, h) == False{} : Bool}

law hdr_too_tall_rejected:
  for w: Nat
  for h: Nat
  for hh: model.lt(4096n, h)
  {model.dims_ok(w, h) == False{} : Bool}

law hdr_width_bound_accepted:
  for w: Nat
  for h1: model.le(w, 8192n)
  for h2: model.lt(0n, w)
  {model.valid_dim(w, 8192n) == True{} : Bool}

law hdr_height_bound_accepted:
  for h: Nat
  for h1: model.le(h, 4096n)
  for h2: model.lt(0n, h)
  {model.valid_dim(h, 4096n) == True{} : Bool}

law hdr_dims_accepted:
  for w: Nat
  for h: Nat
  for hw1: model.le(w, 8192n)
  for hw2: model.lt(0n, w)
  for hh1: model.le(h, 4096n)
  for hh2: model.lt(0n, h)
  {model.dims_ok(w, h) == True{} : Bool}

law hdr_overflowing_run_rejected:
  for n: Nat
  for w: Nat
  for v: Nat
  for rest: model.Runs
  for h: model.lt(w, n)
  {model.decode_runs(model.RCons{model.Run{n, v}, rest}, w) == model.DErr{} : model.DecodeOut}
law hdr_truncated_scanline_rejected:
  for rp: Nat
  for rest: model.Runs
  {model.decode_runs(model.RNil{}, Nat.add(1n, rp)) == model.DErr{} : model.DecodeOut}

law hdr_rle_scanline_equals_flat:
  for bs: model.Bytes
  {model.decode_runs(model.encode_runs(bs), model.byte_len(bs)) == model.DOk{model.decode_flat(bs)} : model.DecodeOut}

law hdr_rle_run_expands:
  for n: Nat
  for v: Nat
  for rest: model.Runs
  {model.rle_decode(model.RCons{model.Run{n, v}, rest}) == model.byte_append(model.repeat_byte(v, n), model.rle_decode(rest)) : model.Bytes}

law hdr_rle_encode_step:
  for v: Nat
  for rest: model.Bytes
  {model.rle_decode(model.encode_runs(model.BCons{v, rest})) == model.BCons{v, model.rle_decode(model.encode_runs(rest))} : model.Bytes}

law hdr_rle_encode_empty:
  for n: Nat
  {model.rle_decode(model.encode_runs(model.BNil{})) == model.BNil{} : model.Bytes}

# ----- sRGB and mip chains -------------------------------------------------

law srgb_8bit_roundtrip:
  for b: Nat
  for hb: model.le(b, 255n)
  {model.lin_to_srgb(model.srgb_to_lin(b)) == b : Nat}

law mip_chain_length:
  for w: model.Dim
  for h: model.Dim
  {model.mip_len(w, h) == Nat.add(1n, Nat.max(model.dim_lg(w), model.dim_lg(h))) : Nat}

law mip_final_level_is_one_by_one:
  for w: model.Dim
  for h: model.Dim
  {model.mip_last(w, h) == model.DimPair{model.DEnd{}, model.DEnd{}} : model.DimPair}

law mip_constant_image_stays_constant:
  for c: Nat
  for levels: Nat
  {model.const_levels(levels, c) == c : Nat}
