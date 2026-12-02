import Base
import ./LAWS.bend as LAWS
import model.bend as model

# ===========================================================================
# Shared reasoning helpers
# ===========================================================================

def bool_and_left(a: Bool, b: Bool, h: {Bool.and(a, b) == True{} : Bool}) -> {a == True{} : Bool}:
  match a:
    case False{}:
      h
    case True{}:
      {==}

def bool_and_right(a: Bool, b: Bool, h: {Bool.and(a, b) == True{} : Bool}) -> {b == True{} : Bool}:
  match a:
    case False{}:
      match b:
        case False{}:
          h
        case True{}:
          {==}
    case True{}:
      h

def bool_both_true(a: Bool, b: Bool, ha: {a == True{} : Bool}, hb: {b == True{} : Bool}) -> {Bool.and(a, b) == True{} : Bool}:
  match a:
    case False{}:
      ha
    case True{}:
      match b:
        case False{}:
          hb
        case True{}:
          {==}

def le_refl(n: Nat) -> model.le(n, n):
  match n:
    case 0n:
      Unit{}
    case 1n+np:
      le_refl(np)

def le_trans(a: Nat, b: Nat, c: Nat, h1: model.le(a, b), h2: model.le(b, c)) -> model.le(a, c):
  match a:
    case 0n:
      Unit{}
    case 1n+ap:
      match b:
        case 0n:
          match h1:
        case 1n+bp:
          match c:
            case 0n:
              match h2:
            case 1n+cp:
              le_trans(ap, bp, cp, h1, h2)

def le_min_l(a: Nat, b: Nat) -> model.le(Nat.min(a, b), a):
  match a b:
    case 0n 0n:
      Unit{}
    case 0n 1n+bp:
      Unit{}
    case 1n+ap 0n:
      Unit{}
    case 1n+ap 1n+bp:
      le_min_l(ap, bp)

def le_min_r(a: Nat, b: Nat) -> model.le(Nat.min(a, b), b):
  match a b:
    case 0n 0n:
      Unit{}
    case 0n 1n+bp:
      Unit{}
    case 1n+ap 0n:
      Unit{}
    case 1n+ap 1n+bp:
      le_min_r(ap, bp)

def le_succ_mono(a: Nat, b: Nat, h: model.le(a, b)) -> model.le(Nat.add(1n, a), Nat.add(1n, b)):
  match a:
    case 0n:
      Unit{}
    case 1n+ap:
      h

def le_bool(a: Nat, b: Nat, h: model.le(a, b)) -> {Nat.is_le(a, b) == True{} : Bool}:
  match a:
    case 0n:
      match b:
        case 0n:
          {==}
        case 1n+bp:
          {==}
    case 1n+ap:
      match b:
        case 0n:
          match h:
        case 1n+bp:
          le_bool(ap, bp, h)

def lt_bool(a: Nat, b: Nat, h: model.lt(a, b)) -> {Nat.is_lt(a, b) == True{} : Bool}:
  match a:
    case 0n:
      match b:
        case 0n:
          match h:
        case 1n+bp:
          {==}
    case 1n+ap:
      match b:
        case 0n:
          match h:
        case 1n+bp:
          lt_bool(ap, bp, h)

def positive_bool(n: Nat, h: model.lt(0n, n)) -> {Nat.is_gt(n, 0n) == True{} : Bool}:
  match n:
    case 0n:
      match h:
    case 1n+np:
      {==}

def nat_eq_refl(n: Nat) -> {Nat.is_eq(n, n) == True{} : Bool}:
  match n:
    case 0n:
      {==}
    case 1n+np:
      nat_eq_refl(np)

# ===========================================================================
# Geometry
# ===========================================================================

def mult3_plus_three(x: Nat, h: {model.mult3(x) == True{} : Bool}) -> {model.mult3(Nat.add(3n, x)) == True{} : Bool}:
  h

def LAWS.tri_index_count_divisible_by_three(ts):
  match ts:
    case model.TNil{}:
      {==}
    case model.TCons{t, +rest}:
      mult3_plus_three(
        model.tri_index_count(rest),
        LAWS.tri_index_count_divisible_by_three(rest)
      )

def even_double(n: Nat) -> {model.even(Nat.double(n)) == True{} : Bool}:
  match n:
    case 0n:
      {==}
    case 1n+np:
      even_double(np)

def LAWS.wireframe_index_count_even(ts):
  even_double(model.edge_count(model.wire_edges(ts)))

def insert_nodup_if(found: Bool, e: model.Edge, es: model.Edges, h: {model.nodup(es) == True{} : Bool}) -> {model.nodup(model.edge_insert_if(found, e, es)) == True{} : Bool}:
  match found:
    case True{}:
      h
    case False{}:
      h

def insert_nodup(+e: model.Edge, +es: model.Edges, h: {model.nodup(es) == True{} : Bool}) -> {model.nodup(model.edge_insert(e, es)) == True{} : Bool}:
  insert_nodup_if(model.edge_elem(e, es), e, es, h)

def insert_all_nodup(src: model.Edges, +acc: model.Edges, h: {model.nodup(acc) == True{} : Bool}) -> {model.nodup(model.edge_insert_all(src, acc)) == True{} : Bool}:
  match src:
    case model.ENil{}:
      h
    case model.ECons{+e, dup, rest}:
      insert_all_nodup(rest, model.edge_insert(e, acc), insert_nodup(e, acc, h))

def wire_nodup(ts: model.Tris) -> {model.nodup(model.wire_edges(ts)) == True{} : Bool}:
  match ts:
    case model.TNil{}:
      {==}
    case model.TCons{t, +rest}:
      insert_all_nodup(model.edges_of_tri(t), model.wire_edges(rest), wire_nodup(rest))

def LAWS.wireframe_has_no_duplicate_undirected_edges(ts):
  wire_nodup(ts)

def tri_bool(t: model.Tri, +n: Nat, h: model.tri_in_range_p(t, n)) -> {model.tri_in_range(t, n) == True{} : Bool}:
  match t:
    case model.Tri{+a, +b, +c}:
      (ha, (hb, hc)) = h
      bool_both_true(
        Nat.is_le(Nat.add(1n, a), n),
        Bool.and(
          Nat.is_le(Nat.add(1n, b), n),
          Nat.is_le(Nat.add(1n, c), n)
        ),
        le_bool(Nat.add(1n, a), n, ha),
        bool_both_true(
          Nat.is_le(Nat.add(1n, b), n),
          Nat.is_le(Nat.add(1n, c), n),
          le_bool(Nat.add(1n, b), n, hb),
          le_bool(Nat.add(1n, c), n, hc)
        )
      )

def all_bool(ts: model.Tris, +n: Nat, h: model.all_in_range_p(ts, n)) -> {model.all_in_range(ts, n) == True{} : Bool}:
  match ts:
    case model.TNil{}:
      {==}
    case model.TCons{+t, +rest}:
      (ht, hr) = h
      bool_both_true(
        model.tri_in_range(t, n),
        model.all_in_range(rest, n),
        tri_bool(t, n, ht),
        all_bool(rest, n, hr)
      )

def LAWS.checked_indices_are_in_range(ts, n, h):
  all_bool(ts, n, h)

# ----- build_custom flags ---------------------------------------------------

def LAWS.build_rejects_empty_positions(pm, am, fi, ir, ul):
  {==}

def LAWS.build_rejects_non_multiple_of_three_positions(pn, am, fi, ir, ul):
  match pn:
    case False{}:
      {==}
    case True{}:
      {==}

def LAWS.build_rejects_mismatched_attributes(pn, p3, fi, ir, ul):
  match pn:
    case False{}:
      {==}
    case True{}:
      match p3:
        case False{}:
          {==}
        case True{}:
          {==}

def LAWS.build_rejects_non_finite_values(pn, p3, am, ir, ul):
  match pn:
    case False{}:
      {==}
    case True{}:
      match p3:
        case False{}:
          {==}
        case True{}:
          match am:
            case False{}:
              {==}
            case True{}:
              {==}

def LAWS.build_rejects_out_of_range_indices(pn, p3, am, fi, ul):
  match pn:
    case False{}:
      {==}
    case True{}:
      match p3:
        case False{}:
          {==}
        case True{}:
          match am:
            case False{}:
              {==}
            case True{}:
              match fi:
                case False{}:
                  {==}
                case True{}:
                  {==}

def LAWS.build_rejects_too_many_vertices(pn, p3, am, fi, ir):
  match pn:
    case False{}:
      {==}
    case True{}:
      match p3:
        case False{}:
          {==}
        case True{}:
          match am:
            case False{}:
              {==}
            case True{}:
              match fi:
                case False{}:
                  {==}
                case True{}:
                  match ir:
                    case False{}:
                      {==}
                    case True{}:
                      {==}

def LAWS.build_accepts_all_checks_passing(n):
  {==}

# ===========================================================================
# glTF: keyframe intervals
# ===========================================================================

def kf_ordered_proof(low: Bool, high: Bool, +ts: model.TimeList, +t: Nat) -> model.le(
  model.kf_i0(model.kf_select(low, high, ts, t)),
  model.kf_i1(model.kf_select(low, high, ts, t))
):
  match low:
    case True{}:
      Unit{}
    case False{}:
      match high:
        case True{}:
          le_refl(model.last_idx(ts))
        case False{}:
          le_min_r(
            Nat.sub(model.count_le(ts, t), 1n),
            Nat.min(
              Nat.add(Nat.sub(model.count_le(ts, t), 1n), 1n),
              model.last_idx(ts)
            )
          )

def LAWS.keyframe_interval_indices_ordered(low, high, ts, t):
  kf_ordered_proof(low, high, ts, t)

def kf_upper_proof(low: Bool, high: Bool, +ts: model.TimeList, t: Nat) -> model.le(
  model.kf_i1(model.kf_select(low, high, ts, t)),
  model.last_idx(ts)
):
  match low:
    case True{}:
      Unit{}
    case False{}:
      match high:
        case True{}:
          le_refl(model.last_idx(ts))
        case False{}:
          le_min_r(
            Nat.add(Nat.sub(model.count_le(ts, t), 1n), 1n),
            model.last_idx(ts)
          )

def LAWS.keyframe_interval_upper_within_last(low, high, ts, t):
  kf_upper_proof(low, high, ts, t)

def last_lt_len(tail: model.TimeList, first: Nat) -> model.lt(model.last_idx(model.TimesMore{first, tail}), model.time_len(model.TimesMore{first, tail})):
  match tail:
    case model.TimesNil{}:
      Unit{}
    case model.TimesOne{n}:
      Unit{}
    case model.TimesMore{h, rest}:
      last_lt_len(rest, h)

def LAWS.last_index_is_below_length(first, tail):
  last_lt_len(tail, first)

def kf_strict_proof(low: Bool, high: Bool, +first: Nat, +tail: model.TimeList, +t: Nat) -> model.lt(
  model.kf_i1(model.kf_select(low, high, model.TimesMore{first, tail}, t)),
  model.time_len(model.TimesMore{first, tail})
):
  match low:
    case True{}:
      match tail:
        case model.TimesNil{}:
          Unit{}
        case model.TimesOne{n}:
          Unit{}
        case model.TimesMore{h, rest}:
          Unit{}
    case False{}:
      match high:
        case True{}:
          last_lt_len(tail, first)
        case False{}:
          +i0 = Nat.sub(model.count_le(model.TimesMore{first, tail}, t), 1n)
          +last = model.last_idx(model.TimesMore{first, tail})
          le_trans(
            Nat.add(1n, Nat.min(Nat.add(i0, 1n), last)),
            Nat.add(1n, last),
            model.time_len(model.TimesMore{first, tail}),
            le_succ_mono(
              Nat.min(Nat.add(i0, 1n), last),
              last,
              le_min_r(Nat.add(i0, 1n), last)
            ),
            last_lt_len(tail, first)
          )

def LAWS.keyframe_interval_strictly_below_length(low, high, first, tail, t):
  kf_strict_proof(low, high, first, tail, t)

def kf_unit_proof(low: Bool, high: Bool, +ts: model.TimeList, +t: Nat) -> model.le(
  model.kf_num(model.kf_select(low, high, ts, t)),
  model.kf_den(model.kf_select(low, high, ts, t))
):
  match low:
    case True{}:
      Unit{}
    case False{}:
      match high:
        case True{}:
          Unit{}
        case False{}:
          le_min_r(
            Nat.sub(t, model.time_nth(ts, Nat.sub(model.count_le(ts, t), 1n))),
            Nat.max(
              Nat.max(
                Nat.sub(
                  model.time_nth(ts, Nat.add(1n, Nat.sub(model.count_le(ts, t), 1n))),
                  model.time_nth(ts, Nat.sub(model.count_le(ts, t), 1n))
                ),
                1n
              ),
              1n
            )
          )

def LAWS.keyframe_fraction_is_unit(low, high, ts, t):
  kf_unit_proof(low, high, ts, t)

def LAWS.keyframe_clamps_at_or_before_first(first, tail, t, high):
  {==}

def LAWS.keyframe_clamps_at_or_after_last(first, tail, t):
  {==}

# ===========================================================================
# glTF: Hermite and quaternions
# ===========================================================================

def imul_ipos(n: Nat, p: model.Int) -> {model.imul(model.ipos(n), p) == model.iscale(n, p) : model.Int}:
  match n:
    case 0n:
      {==}
    case 1n+np:
      {==}

def LAWS.hermite_left_endpoint(den, p0, m0, p1, m1, dt):
  imul_ipos(model.pow3(den), p0)

def LAWS.hermite_right_endpoint(den, p0, m0, p1, m1, dt):
  {==}

def qabs_self(q: model.Quat) -> {model.qabs_eq(q, q) == True{} : Bool}:
  match q:
    case model.Quat{+mx, +my, +mz, +mw, flip}:
      bool_both_true(
        Nat.is_eq(mx, mx),
        Bool.and(
          Nat.is_eq(my, my),
          Bool.and(Nat.is_eq(mz, mz), Nat.is_eq(mw, mw))
        ),
        nat_eq_refl(mx),
        bool_both_true(
          Nat.is_eq(my, my),
          Bool.and(Nat.is_eq(mz, mz), Nat.is_eq(mw, mw)),
          nat_eq_refl(my),
          bool_both_true(
            Nat.is_eq(mz, mz),
            Nat.is_eq(mw, mw),
            nat_eq_refl(mz),
            nat_eq_refl(mw)
          )
        )
      )

def pick_by_dot_rotation(d: model.Int, +b: model.Quat) -> {model.same_rotation(model.pick_by_dot(d, b), b) == True{} : Bool}:
  match d:
    case model.INeg{n}:
      match b:
        case model.Quat{mx, my, mz, mw, flip}:
          match flip:
            case True{}:
              qabs_self(b)
            case False{}:
              qabs_self(b)
    case model.IZero{}:
      match b:
        case model.Quat{mx, my, mz, mw, flip}:
          qabs_self(b)
    case model.IPos{n}:
      qabs_self(b)

def LAWS.slerp_left_endpoint(a, b):
  {==}

def slerp_right_proof(+a: model.Quat, +b: model.Quat) -> {model.same_rotation(
    model.out_point(model.slerp_quat(a, b, model.TEnd{})),
    b
  ) == True{} : Bool}:
  pick_by_dot_rotation(model.qdot(a, b), b)

def LAWS.slerp_right_endpoint_is_same_rotation(a, b):
  slerp_right_proof(a, b)

def pick_by_dot_antipodal(d: model.Int, +b: model.Quat) -> {model.same_rotation(model.pick_by_dot(d, b), model.pick_by_dot(d, model.qneg(b))) == True{} : Bool}:
  match d:
    case model.INeg{n}:
      match b:
        case model.Quat{mx, my, mz, mw, flip}:
          match flip:
            case True{}:
              qabs_self(b)
            case False{}:
              qabs_self(b)
    case model.IZero{}:
      match b:
        case model.Quat{mx, my, mz, mw, flip}:
          match flip:
            case True{}:
              qabs_self(b)
            case False{}:
              qabs_self(b)
    case model.IPos{n}:
      match b:
        case model.Quat{mx, my, mz, mw, flip}:
          match flip:
            case True{}:
              qabs_self(b)
            case False{}:
              qabs_self(b)

def slerp_antipodal_proof(+a: model.Quat, +b: model.Quat, t: model.TParam) -> {model.same_rotation(
    model.out_point(model.slerp_quat(a, b, t)),
    model.out_point(model.slerp_quat(a, model.qneg(b), t))
  ) == True{} : Bool}:
  match a:
    case model.Quat{ax, ay, az, aw, aflip}:
      match b:
        case model.Quat{mx, my, mz, mw, flip}:
          match flip:
            case True{}:
              match t:
                case model.TStart{}:
                  qabs_self(a)
                case model.TEnd{}:
                  pick_by_dot_antipodal(model.qdot(a, b), b)
                case model.TMid{num, den}:
                  pick_by_dot_antipodal(model.qdot(a, b), b)
            case False{}:
              match t:
                case model.TStart{}:
                  qabs_self(a)
                case model.TEnd{}:
                  pick_by_dot_antipodal(model.qdot(a, b), b)
                case model.TMid{num, den}:
                  pick_by_dot_antipodal(model.qdot(a, b), b)

def LAWS.slerp_antipodal_same_rotation(a, b, t):
  slerp_antipodal_proof(a, b, t)

def LAWS.mat4_trs_antipodal_invariant(tx, ty, tz, q, sx, sy, sz):
  match q:
    case model.Quat{mx, my, mz, mw, flip}:
      match flip:
        case True{}:
          {==}
        case False{}:
          {==}

# ----- rig pose -------------------------------------------------------------

def LAWS.pose_finite_excludes_non_finite_speed(tf):
  match tf:
    case False{}:
      {==}
    case True{}:
      {==}

def LAWS.pose_finite_excludes_non_finite_time(sf):
  match sf:
    case False{}:
      {==}
    case True{}:
      {==}

def LAWS.pose_finite_when_both_finite(n):
  {==}

def LAWS.pose_is_finite_matches_the_guard(tf, sf):
  {==}

# ===========================================================================
# Radiance HDR
# ===========================================================================

def LAWS.rgbe_zero_exponent_is_black(r, g, b):
  {==}

def and_false(a: Bool) -> {Bool.and(a, False{}) == False{} : Bool}:
  match a:
    case False{}:
      {==}
    case True{}:
      {==}

def LAWS.hdr_zero_height_rejected(w):
  and_false(model.valid_dim(w, 8192n))

def LAWS.hdr_zero_width_rejected(h):
  {==}

def LAWS.hdr_too_wide_rejected(hok):
  {==}

def LAWS.hdr_too_tall_rejected(wok):
  and_false(wok)

def valid_width_true(+w: Nat, h1: model.le(w, 8192n), h2: model.lt(0n, w)) -> {model.valid_dim(w, 8192n) == True{} : Bool}:
  bool_both_true(
    Nat.is_le(w, 8192n),
    Nat.is_gt(w, 0n),
    le_bool(w, 8192n, h1),
    positive_bool(w, h2)
  )

def valid_height_true(+h: Nat, h1: model.le(h, 4096n), h2: model.lt(0n, h)) -> {model.valid_dim(h, 4096n) == True{} : Bool}:
  bool_both_true(
    Nat.is_le(h, 4096n),
    Nat.is_gt(h, 0n),
    le_bool(h, 4096n, h1),
    positive_bool(h, h2)
  )

def LAWS.hdr_width_bound_accepted(w, h1, h2):
  valid_width_true(w, h1, h2)

def LAWS.hdr_height_bound_accepted(h, h1, h2):
  valid_height_true(h, h1, h2)

def dims_accepted_proof(+w: Nat, +h: Nat, hw1: model.le(w, 8192n), hw2: model.lt(0n, w), hh1: model.le(h, 4096n), hh2: model.lt(0n, h)) -> {model.dims_ok(w, h) == True{} : Bool}:
  bool_both_true(
    model.valid_dim(w, 8192n),
    model.valid_dim(h, 4096n),
    valid_width_true(w, hw1, hw2),
    valid_height_true(h, hh1, hh2)
  )

def LAWS.hdr_dims_accepted(w, h, hw1, hw2, hh1, hh2):
  dims_accepted_proof(w, h, hw1, hw2, hh1, hh2)

def LAWS.hdr_overflowing_run_flagged(n, w, h):
  match n:
    case 0n:
      match h:
    case 1n+np:
      match w:
        case 0n:
          {==}
        case 1n+wp:
          LAWS.hdr_overflowing_run_flagged(np, wp, h)

def LAWS.hdr_truncated_scanline_rejected(rp, rest):
  {==}

def LAWS.hdr_rle_scanline_equals_flat(v, rest):
  {==}

def LAWS.hdr_rle_run_expands(n, v, rest):
  {==}

def LAWS.hdr_rle_encode_step(v, rest):
  {==}

def LAWS.hdr_rle_encode_empty(n):
  {==}

# ===========================================================================
# sRGB and mips
# ===========================================================================

def LAWS.srgb_8bit_roundtrip(b):
  {==}

def LAWS.mip_chain_length(w, h):
  {==}

def LAWS.mip_final_level_is_one_by_one(w, h):
  match w:
    case model.DEnd{}:
      match h:
        case model.DEnd{}:
          {==}
        case model.DExt{bit, hr}:
          LAWS.mip_final_level_is_one_by_one(model.DEnd{}, hr)
    case model.DExt{bit, wr}:
      match h:
        case model.DEnd{}:
          LAWS.mip_final_level_is_one_by_one(wr, model.DEnd{})
        case model.DExt{bit2, hr}:
          LAWS.mip_final_level_is_one_by_one(wr, hr)

def LAWS.mip_constant_image_stays_constant(c, levels):
  match levels:
    case 0n:
      {==}
    case 1n+np:
      LAWS.mip_constant_image_stays_constant(c, np)
