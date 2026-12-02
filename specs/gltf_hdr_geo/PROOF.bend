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

def max_zero_r(n: Nat) -> {Nat.max(n, 0n) == n : Nat}:
  match n:
    case 0n:
      {==}
    case 1n+np:
      {==}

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

def insert_nodup_if(found: Bool, e: model.Edge, es: model.Edges, h: {model.nodup(es) == True{} : Bool}, hlink: {model.edge_elem(e, es) == found : Bool}) -> {model.nodup(model.edge_insert_if(found, e, es)) == True{} : Bool}:
  match found:
    case True{}:
      h
    case False{}:
      %(Equal.sym(Bool, model.edge_elem(e, es), False{}, hlink)) : {Bool.and(Bool.not(_), model.nodup(es)) == True{} : Bool}; h

def insert_nodup(+e: model.Edge, +es: model.Edges, h: {model.nodup(es) == True{} : Bool}) -> {model.nodup(model.edge_insert(e, es)) == True{} : Bool}:
  insert_nodup_if(model.edge_elem(e, es), e, es, h, {==})

def insert_all_nodup(src: model.Edges, +acc: model.Edges, h: {model.nodup(acc) == True{} : Bool}) -> {model.nodup(model.edge_insert_all(src, acc)) == True{} : Bool}:
  match src:
    case model.ENil{}:
      h
    case model.ECons{+e, rest}:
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

def kf_ordered_direct(+ts: model.TimeList, +t: Nat) -> model.le(
  model.kf_i0(model.keyframe_interval(ts, t)),
  model.kf_i1(model.keyframe_interval(ts, t))
):
  match ts:
    case model.TimesNil{}:
      Unit{}
    case model.TimesOne{n}:
      Unit{}
    case model.TimesMore{first, tail}:
      kf_ordered_proof(
        Nat.is_le(t, first),
        Nat.is_ge(t, model.last_time(ts)),
        ts,
        t
      )

def LAWS.keyframe_interval_indices_ordered(ts, t):
  kf_ordered_direct(ts, t)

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

def kf_upper_direct(+ts: model.TimeList, +t: Nat) -> model.le(
  model.kf_i1(model.keyframe_interval(ts, t)),
  model.last_idx(ts)
):
  match ts:
    case model.TimesNil{}:
      Unit{}
    case model.TimesOne{n}:
      Unit{}
    case model.TimesMore{first, tail}:
      kf_upper_proof(
        Nat.is_le(t, first),
        Nat.is_ge(t, model.last_time(ts)),
        ts,
        t
      )

def LAWS.keyframe_interval_upper_within_last(ts, t):
  kf_upper_direct(ts, t)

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

def kf_strict_direct(+first: Nat, +tail: model.TimeList, +t: Nat) -> model.lt(
  model.kf_i1(model.keyframe_interval(model.TimesMore{first, tail}, t)),
  model.time_len(model.TimesMore{first, tail})
):
  kf_strict_proof(
    Nat.is_le(t, first),
    Nat.is_ge(t, model.last_time(model.TimesMore{first, tail})),
    first,
    tail,
    t
  )

def LAWS.keyframe_interval_strictly_below_length(first, tail, t):
  kf_strict_direct(first, tail, t)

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

def kf_unit_direct(+ts: model.TimeList, +t: Nat) -> model.le(
  model.kf_num(model.keyframe_interval(ts, t)),
  model.kf_den(model.keyframe_interval(ts, t))
):
  match ts:
    case model.TimesNil{}:
      Unit{}
    case model.TimesOne{n}:
      Unit{}
    case model.TimesMore{first, tail}:
      kf_unit_proof(
        Nat.is_le(t, first),
        Nat.is_ge(t, model.last_time(ts)),
        ts,
        t
      )

def LAWS.keyframe_fraction_is_unit(ts, t):
  kf_unit_direct(ts, t)

def le_false_of_lt(a: Nat, b: Nat, h: model.lt(a, b)) -> {Nat.is_le(b, a) == False{} : Bool}:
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
          le_false_of_lt(ap, bp, h)

def ge_bool(a: Nat, b: Nat, h: model.le(b, a)) -> {Nat.is_ge(a, b) == True{} : Bool}:
  match a:
    case 0n:
      match b:
        case 0n:
          {==}
        case 1n+bp:
          match h:
    case 1n+ap:
      match b:
        case 0n:
          {==}
        case 1n+bp:
          ge_bool(ap, bp, h)

def kf_clamp_low_proof(+first: Nat, +tail: model.TimeList, +t: Nat, h: model.le(t, first)) -> {model.keyframe_interval(model.TimesMore{first, tail}, t) == model.Kf{0n, 0n, 0n, 1n} : model.Kf}:
  %(Equal.sym(Bool, Nat.is_le(t, first), True{}, le_bool(t, first, h))) : {model.kf_select(_, Nat.is_ge(t, model.last_time(model.TimesMore{first, tail})), model.TimesMore{first, tail}, t) == model.Kf{0n, 0n, 0n, 1n} : model.Kf}; {==}

def LAWS.keyframe_clamps_at_or_before_first(first, tail, t, h):
  kf_clamp_low_proof(first, tail, t, h)

def kf_clamp_high_proof(+first: Nat, +tail: model.TimeList, +t: Nat, hlast: model.le(model.last_time(model.TimesMore{first, tail}), t), hgt: model.lt(first, t)) -> {model.keyframe_interval(model.TimesMore{first, tail}, t) == model.Kf{model.last_idx(model.TimesMore{first, tail}), model.last_idx(model.TimesMore{first, tail}), 0n, 1n} : model.Kf}:
  %(Equal.sym(Bool, Nat.is_le(t, first), False{}, le_false_of_lt(first, t, hgt))) : {model.kf_select(_, Nat.is_ge(t, model.last_time(model.TimesMore{first, tail})), model.TimesMore{first, tail}, t) == model.Kf{model.last_idx(model.TimesMore{first, tail}), model.last_idx(model.TimesMore{first, tail}), 0n, 1n} : model.Kf}; %(Equal.sym(Bool, Nat.is_ge(t, model.last_time(model.TimesMore{first, tail})), True{}, ge_bool(t, model.last_time(model.TimesMore{first, tail}), hlast))) : {model.kf_select(False{}, _, model.TimesMore{first, tail}, t) == model.Kf{model.last_idx(model.TimesMore{first, tail}), model.last_idx(model.TimesMore{first, tail}), 0n, 1n} : model.Kf}; {==}

def LAWS.keyframe_clamps_at_or_after_last(first, tail, t, hlast, hgt):
  kf_clamp_high_proof(first, tail, t, hlast, hgt)

# ===========================================================================
# glTF: Hermite and quaternions
# ===========================================================================

def nat_sub_zero(n: Nat) -> {Nat.sub(n, 0n) == n : Nat}:
  match n:
    case 0n:
      {==}
    case 1n+np:
      {==}

def nat_sub_self(n: Nat) -> {Nat.sub(n, n) == 0n : Nat}:
  match n:
    case 0n:
      {==}
    case 1n+np:
      nat_sub_self(np)

def nat_mul_zero_r(n: Nat) -> {Nat.mul(n, 0n) == 0n : Nat}:
  match n:
    case 0n:
      {==}
    case 1n+np:
      nat_mul_zero_r(np)

def hermite_left_proof(+den: Nat, +p0: model.Int, +m0: model.Int, +p1: model.Int, +m1: model.Int, +dt: Nat) -> {model.hermite_poly(0n, den, p0, m0, p1, m1, dt) == model.imul(model.ipos(model.pow3(den)), p0) : model.Int}:
  %(Equal.sym(Nat, Nat.sub(den, 0n), den, nat_sub_zero(den))) : {model.hermite_with_dm(_, den, 0n, p0, m0, p1, m1, dt) == model.imul(model.ipos(model.pow3(den)), p0) : model.Int};
  {==}

def LAWS.hermite_left_endpoint(den, p0, m0, p1, m1, dt):
  hermite_left_proof(den, p0, m0, p1, m1, dt)

def iadd2_zero_r(a: model.Int) -> {model.iadd2(a, model.IZero{}) == a : model.Int}:
  match a:
    case model.IZero{}:
      {==}
    case model.IPos{n}:
      {==}
    case model.INeg{n}:
      {==}

def hermite_right_proof(+den: Nat, +p0: model.Int, +m0: model.Int, +p1: model.Int, +m1: model.Int, +dt: Nat) -> {model.hermite_poly(den, den, p0, m0, p1, m1, dt) == model.imul(model.ipos(model.pow3(den)), p1) : model.Int}:
  %(Equal.sym(Nat, Nat.sub(den, den), 0n, nat_sub_self(den))) : {model.hermite_with_dm(_, den, den, p0, m0, p1, m1, dt) == model.imul(model.ipos(model.pow3(den)), p1) : model.Int};
  %(Equal.sym(Nat, Nat.mul(den, 0n), 0n, nat_mul_zero_r(den))) : {model.hermite_combine(0n, _, Nat.mul(Nat.mul(den, den), den), Nat.mul(Nat.mul(den, den), 0n), p0, m0, p1, m1, dt) == model.imul(model.ipos(model.pow3(den)), p1) : model.Int};
  %(Equal.sym(Nat, Nat.mul(Nat.mul(den, den), 0n), 0n, nat_mul_zero_r(Nat.mul(den, den)))) : {model.hermite_combine(0n, 0n, Nat.mul(Nat.mul(den, den), den), _, p0, m0, p1, m1, dt) == model.imul(model.ipos(model.pow3(den)), p1) : model.Int};
  iadd2_zero_r(model.imul(model.ipos(Nat.mul(Nat.mul(den, den), den)), p1))

def LAWS.hermite_right_endpoint(den, p0, m0, p1, m1, dt):
  hermite_right_proof(den, p0, m0, p1, m1, dt)

def ineg_invol(a: model.Int) -> {model.ineg(model.ineg(a)) == a : model.Int}:
  match a:
    case model.IZero{}:
      {==}
    case model.IPos{n}:
      {==}
    case model.INeg{n}:
      {==}

def qneg_qneg(q: model.Quat) -> {model.qneg(model.qneg(q)) == q : model.Quat}:
  match q:
    case model.Quat{x, y, z, w}:
      %(Equal.sym(model.Int, model.ineg(model.ineg(x)), x, ineg_invol(x))) : {model.Quat{_, model.ineg(model.ineg(y)), model.ineg(model.ineg(z)), model.ineg(model.ineg(w))} == model.Quat{x, y, z, w} : model.Quat};
      %(Equal.sym(model.Int, model.ineg(model.ineg(y)), y, ineg_invol(y))) : {model.Quat{x, _, model.ineg(model.ineg(z)), model.ineg(model.ineg(w))} == model.Quat{x, y, z, w} : model.Quat};
      %(Equal.sym(model.Int, model.ineg(model.ineg(z)), z, ineg_invol(z))) : {model.Quat{x, y, _, model.ineg(model.ineg(w))} == model.Quat{x, y, z, w} : model.Quat};
      %(Equal.sym(model.Int, model.ineg(model.ineg(w)), w, ineg_invol(w))) : {model.Quat{x, y, z, _} == model.Quat{x, y, z, w} : model.Quat};
      {==}

def imul_neg_r(a: model.Int, b: model.Int) -> {model.imul(a, model.ineg(b)) == model.ineg(model.imul(a, b)) : model.Int}:
  match a b:
    case model.IZero{} model.IZero{}:
      {==}
    case model.IZero{} model.IPos{bn}:
      {==}
    case model.IZero{} model.INeg{bn}:
      {==}
    case model.IPos{an} model.IZero{}:
      {==}
    case model.IPos{an} model.IPos{bn}:
      {==}
    case model.IPos{an} model.INeg{bn}:
      %(Equal.sym(model.Int, model.ineg(model.ineg(model.ipos(Nat.mul(an, bn)))), model.ipos(Nat.mul(an, bn)), ineg_invol(model.ipos(Nat.mul(an, bn))))) : {model.ipos(Nat.mul(an, bn)) == _ : model.Int};
      {==}
    case model.INeg{an} model.IZero{}:
      {==}
    case model.INeg{an} model.IPos{bn}:
      %(Equal.sym(model.Int, model.ineg(model.ineg(model.ipos(Nat.mul(an, bn)))), model.ipos(Nat.mul(an, bn)), ineg_invol(model.ipos(Nat.mul(an, bn))))) : {model.ipos(Nat.mul(an, bn)) == _ : model.Int};
      {==}
    case model.INeg{an} model.INeg{bn}:
      {==}

def imul_neg_neg(a: model.Int, b: model.Int) -> {model.imul(model.ineg(a), model.ineg(b)) == model.imul(a, b) : model.Int}:
  match a b:
    case model.IZero{} model.IZero{}:
      {==}
    case model.IZero{} model.IPos{bn}:
      {==}
    case model.IZero{} model.INeg{bn}:
      {==}
    case model.IPos{an} model.IZero{}:
      {==}
    case model.IPos{an} model.IPos{bn}:
      {==}
    case model.IPos{an} model.INeg{bn}:
      {==}
    case model.INeg{an} model.IZero{}:
      {==}
    case model.INeg{an} model.IPos{bn}:
      {==}
    case model.INeg{an} model.INeg{bn}:
      {==}

def iadd_neg(a: model.Int, b: model.Int) -> {model.ineg(model.iadd(a, b)) == model.iadd(model.ineg(a), model.ineg(b)) : model.Int}:
  match a b:
    case model.IZero{} model.IZero{}:
      {==}
    case model.IZero{} model.IPos{bn}:
      {==}
    case model.IZero{} model.INeg{bn}:
      {==}
    case model.IPos{an} model.IZero{}:
      {==}
    case model.IPos{an} model.IPos{bn}:
      {==}
    case model.IPos{an} model.INeg{bn}:
      {==}
    case model.INeg{an} model.IZero{}:
      {==}
    case model.INeg{an} model.IPos{bn}:
      %(Equal.sym(model.Int, model.ineg(model.ineg(model.sub_mag(an, bn))), model.sub_mag(an, bn), ineg_invol(model.sub_mag(an, bn)))) : {_ == model.sub_mag(an, bn) : model.Int};
      {==}
    case model.INeg{an} model.INeg{bn}:
      {==}

def ieq_refl(a: model.Int) -> {model.ieq(a, a) == True{} : Bool}:
  match a:
    case model.IZero{}:
      {==}
    case model.IPos{n}:
      nat_eq_refl(n)
    case model.INeg{n}:
      nat_eq_refl(n)

def quat_eq_refl(q: model.Quat) -> {model.quat_eq(q, q) == True{} : Bool}:
  match q:
    case model.Quat{+x, +y, +z, +w}:
      bool_both_true(
        model.ieq(x, x),
        Bool.and(
          model.ieq(y, y),
          Bool.and(model.ieq(z, z), model.ieq(w, w))
        ),
        ieq_refl(x),
        bool_both_true(
          model.ieq(y, y),
          Bool.and(model.ieq(z, z), model.ieq(w, w)),
          ieq_refl(y),
          bool_both_true(
            model.ieq(z, z),
            model.ieq(w, w),
            ieq_refl(z),
            ieq_refl(w)
          )
        )
      )

def bool_or_true(x: Bool) -> {Bool.or(x, True{}) == True{} : Bool}:
  match x:
    case False{}:
      {==}
    case True{}:
      {==}

def same_rotation_refl(+q: model.Quat) -> {model.same_rotation(q, q) == True{} : Bool}:
  %(Equal.sym(Bool, model.quat_eq(q, q), True{}, quat_eq_refl(q))) : {Bool.or(_, model.quat_eq(q, model.qneg(q))) == True{} : Bool}; {==}

def same_rotation_neg(+q: model.Quat) -> {model.same_rotation(model.qneg(q), q) == True{} : Bool}:
  %(Equal.sym(Bool, model.quat_eq(model.qneg(q), model.qneg(q)), True{}, quat_eq_refl(model.qneg(q)))) : {Bool.or(model.quat_eq(model.qneg(q), q), _) == True{} : Bool};
  bool_or_true(model.quat_eq(model.qneg(q), q))

def qcanon_neg4(w: model.Int, z: model.Int, y: model.Int, x: model.Int) -> {model.qcanon(model.qneg(model.Quat{x, y, z, w})) == model.qcanon(model.Quat{x, y, z, w}) : model.Quat}:
  match w:
    case model.IZero{}:
      match z:
        case model.IZero{}:
          match y:
            case model.IZero{}:
              match x:
                case model.IZero{}:
                  {==}
                case model.IPos{n}:
                  qneg_qneg(model.Quat{x, y, z, w})
                case model.INeg{n}:
                  {==}
            case model.IPos{n}:
              qneg_qneg(model.Quat{x, y, z, w})
            case model.INeg{n}:
              {==}
        case model.IPos{n}:
          qneg_qneg(model.Quat{x, y, z, w})
        case model.INeg{n}:
          {==}
    case model.IPos{n}:
      qneg_qneg(model.Quat{x, y, z, w})
    case model.INeg{n}:
      {==}

def qcanon_same4(w: model.Int, z: model.Int, y: model.Int, x: model.Int) -> {model.same_rotation(model.qcanon(model.Quat{x, y, z, w}), model.Quat{x, y, z, w}) == True{} : Bool}:
  match w:
    case model.IZero{}:
      match z:
        case model.IZero{}:
          match y:
            case model.IZero{}:
              match x:
                case model.IZero{}:
                  same_rotation_refl(model.Quat{x, y, z, w})
                case model.IPos{n}:
                  same_rotation_refl(model.Quat{x, y, z, w})
                case model.INeg{n}:
                  same_rotation_neg(model.Quat{x, y, z, w})
            case model.IPos{n}:
              same_rotation_refl(model.Quat{x, y, z, w})
            case model.INeg{n}:
              same_rotation_neg(model.Quat{x, y, z, w})
        case model.IPos{n}:
          same_rotation_refl(model.Quat{x, y, z, w})
        case model.INeg{n}:
          same_rotation_neg(model.Quat{x, y, z, w})
    case model.IPos{n}:
      same_rotation_refl(model.Quat{x, y, z, w})
    case model.INeg{n}:
      same_rotation_neg(model.Quat{x, y, z, w})

def qcanon_neg(q: model.Quat) -> {model.qcanon(model.qneg(q)) == model.qcanon(q) : model.Quat}:
  match q:
    case model.Quat{x, y, z, w}:
      qcanon_neg4(w, z, y, x)

def qcanon_same(q: model.Quat) -> {model.same_rotation(model.qcanon(q), q) == True{} : Bool}:
  match q:
    case model.Quat{x, y, z, w}:
      qcanon_same4(w, z, y, x)

def pick_by_dot_rotation(d: model.Int, +b: model.Quat) -> {model.same_rotation(model.pick_by_dot(d, b), b) == True{} : Bool}:
  match d:
    case model.INeg{n}:
      %(Equal.sym(Bool, model.quat_eq(model.qneg(b), model.qneg(b)), True{}, quat_eq_refl(model.qneg(b)))) : {Bool.or(model.quat_eq(model.qneg(b), b), _) == True{} : Bool};
      bool_or_true(model.quat_eq(model.qneg(b), b))
    case model.IZero{}:
      qcanon_same(b)
    case model.IPos{n}:
      same_rotation_refl(b)

def pick_pair_eq(d: model.Int, +b: model.Quat) -> {model.pick_by_dot(d, b) == model.pick_by_dot(model.ineg(d), model.qneg(b)) : model.Quat}:
  match d:
    case model.INeg{n}:
      {==}
    case model.IZero{}:
      %(Equal.sym(model.Quat, model.qcanon(model.qneg(b)), model.qcanon(b), qcanon_neg(b))) : {model.qcanon(b) == _ : model.Quat};
      {==}
    case model.IPos{n}:
      %(Equal.sym(model.Quat, model.qneg(model.qneg(b)), b, qneg_qneg(b))) : {b == _ : model.Quat};
      {==}

def LAWS.slerp_left_endpoint(a, b):
  {==}

def slerp_right_proof(+a: model.Quat, +b: model.Quat) -> {model.same_rotation(
    model.out_point(model.slerp_quat(a, b, model.TEnd{})),
    b
  ) == True{} : Bool}:
  pick_by_dot_rotation(model.qdot(a, b), b)

def LAWS.slerp_right_endpoint_is_same_rotation(a, b):
  slerp_right_proof(a, b)

def qdot_neg_r(a: model.Quat, b: model.Quat) -> {model.qdot(a, model.qneg(b)) == model.ineg(model.qdot(a, b)) : model.Int}:
  match a:
    case model.Quat{+ax, +ay, +az, +aw}:
      match b:
        case model.Quat{+bx, +by, +bz, +bw}:
          %(Equal.sym(model.Int, model.imul(ax, model.ineg(bx)), model.ineg(model.imul(ax, bx)), imul_neg_r(ax, bx))) : {model.iadd(model.iadd(_, model.imul(ay, model.ineg(by))), model.iadd(model.imul(az, model.ineg(bz)), model.imul(aw, model.ineg(bw)))) == model.ineg(model.iadd(model.iadd(model.imul(ax, bx), model.imul(ay, by)), model.iadd(model.imul(az, bz), model.imul(aw, bw)))) : model.Int};
          %(Equal.sym(model.Int, model.imul(ay, model.ineg(by)), model.ineg(model.imul(ay, by)), imul_neg_r(ay, by))) : {model.iadd(model.iadd(model.ineg(model.imul(ax, bx)), _), model.iadd(model.imul(az, model.ineg(bz)), model.imul(aw, model.ineg(bw)))) == model.ineg(model.iadd(model.iadd(model.imul(ax, bx), model.imul(ay, by)), model.iadd(model.imul(az, bz), model.imul(aw, bw)))) : model.Int};
          %(Equal.sym(model.Int, model.imul(az, model.ineg(bz)), model.ineg(model.imul(az, bz)), imul_neg_r(az, bz))) : {model.iadd(model.iadd(model.ineg(model.imul(ax, bx)), model.ineg(model.imul(ay, by))), model.iadd(_, model.imul(aw, model.ineg(bw)))) == model.ineg(model.iadd(model.iadd(model.imul(ax, bx), model.imul(ay, by)), model.iadd(model.imul(az, bz), model.imul(aw, bw)))) : model.Int};
          %(Equal.sym(model.Int, model.imul(aw, model.ineg(bw)), model.ineg(model.imul(aw, bw)), imul_neg_r(aw, bw))) : {model.iadd(model.iadd(model.ineg(model.imul(ax, bx)), model.ineg(model.imul(ay, by))), model.iadd(model.ineg(model.imul(az, bz)), _)) == model.ineg(model.iadd(model.iadd(model.imul(ax, bx), model.imul(ay, by)), model.iadd(model.imul(az, bz), model.imul(aw, bw)))) : model.Int};
          %(Equal.sym(model.Int, model.ineg(model.iadd(model.iadd(model.imul(ax, bx), model.imul(ay, by)), model.iadd(model.imul(az, bz), model.imul(aw, bw)))), model.iadd(model.ineg(model.iadd(model.imul(ax, bx), model.imul(ay, by))), model.ineg(model.iadd(model.imul(az, bz), model.imul(aw, bw)))), iadd_neg(model.iadd(model.imul(ax, bx), model.imul(ay, by)), model.iadd(model.imul(az, bz), model.imul(aw, bw))))) : {model.iadd(model.iadd(model.ineg(model.imul(ax, bx)), model.ineg(model.imul(ay, by))), model.iadd(model.ineg(model.imul(az, bz)), model.ineg(model.imul(aw, bw)))) == _ : model.Int};
          %(Equal.sym(model.Int, model.ineg(model.iadd(model.imul(ax, bx), model.imul(ay, by))), model.iadd(model.ineg(model.imul(ax, bx)), model.ineg(model.imul(ay, by))), iadd_neg(model.imul(ax, bx), model.imul(ay, by)))) : {model.iadd(model.iadd(model.ineg(model.imul(ax, bx)), model.ineg(model.imul(ay, by))), model.iadd(model.ineg(model.imul(az, bz)), model.ineg(model.imul(aw, bw)))) == model.iadd(_, model.ineg(model.iadd(model.imul(az, bz), model.imul(aw, bw)))) : model.Int};
          %(Equal.sym(model.Int, model.ineg(model.iadd(model.imul(az, bz), model.imul(aw, bw))), model.iadd(model.ineg(model.imul(az, bz)), model.ineg(model.imul(aw, bw))), iadd_neg(model.imul(az, bz), model.imul(aw, bw)))) : {model.iadd(model.iadd(model.ineg(model.imul(ax, bx)), model.ineg(model.imul(ay, by))), model.iadd(model.ineg(model.imul(az, bz)), model.ineg(model.imul(aw, bw)))) == model.iadd(model.iadd(model.ineg(model.imul(ax, bx)), model.ineg(model.imul(ay, by))), _) : model.Int};
          {==}

def slerp_antipodal_proof(+a: model.Quat, +b: model.Quat, t: model.TParam) -> {model.slerp_quat(a, b, t) == model.slerp_quat(a, model.qneg(b), t) : model.SlerpOut}:
  match t:
    case model.TStart{}:
      {==}
    case model.TEnd{}:
      %(Equal.sym(model.Int, model.qdot(a, model.qneg(b)), model.ineg(model.qdot(a, b)), qdot_neg_r(a, b))) : {model.SPoint{model.pick_by_dot(model.qdot(a, b), b)} == model.SPoint{model.pick_by_dot(_, model.qneg(b))} : model.SlerpOut};
      %(pick_pair_eq(model.qdot(a, b), b)) : {model.SPoint{model.pick_by_dot(model.qdot(a, b), b)} == model.SPoint{_} : model.SlerpOut};
      {==}
    case model.TMid{num, +den}:
      %(Equal.sym(model.Int, model.qdot(a, model.qneg(b)), model.ineg(model.qdot(a, b)), qdot_neg_r(a, b))) : {model.SRat{model.qblend(a, model.pick_by_dot(model.qdot(a, b), b), num, den), Nat.max(den, 1n)} == model.SRat{model.qblend(a, model.pick_by_dot(_, model.qneg(b)), num, den), Nat.max(den, 1n)} : model.SlerpOut};
      %(pick_pair_eq(model.qdot(a, b), b)) : {model.SRat{model.qblend(a, model.pick_by_dot(model.qdot(a, b), b), num, den), Nat.max(den, 1n)} == model.SRat{model.qblend(a, _, num, den), Nat.max(den, 1n)} : model.SlerpOut};
      {==}

def LAWS.slerp_antipodal_same_rotation(a, b, t):
  slerp_antipodal_proof(a, b, t)

def LAWS.mat4_trs_antipodal_invariant(tx, ty, tz, q, sx, sy, sz):
  match q:
    case model.Quat{+x, +y, +z, +w}:
      %(Equal.sym(model.Int, model.imul(model.ineg(x), model.ineg(x)), model.imul(x, x), imul_neg_neg(x, x))) : {model.mat4_from(tx, ty, tz, _, model.imul(model.ineg(y), model.ineg(y)), model.imul(model.ineg(z), model.ineg(z)), model.imul(model.ineg(w), model.ineg(w)), model.imul(model.ineg(x), model.ineg(y)), model.imul(model.ineg(x), model.ineg(z)), model.imul(model.ineg(y), model.ineg(z)), model.imul(model.ineg(w), model.ineg(x)), model.imul(model.ineg(w), model.ineg(y)), model.imul(model.ineg(w), model.ineg(z)), sx, sy, sz) == model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), model.imul(y, z), model.imul(w, x), model.imul(w, y), model.imul(w, z), sx, sy, sz) : model.Mat4};
      %(Equal.sym(model.Int, model.imul(model.ineg(y), model.ineg(y)), model.imul(y, y), imul_neg_neg(y, y))) : {model.mat4_from(tx, ty, tz, model.imul(x, x), _, model.imul(model.ineg(z), model.ineg(z)), model.imul(model.ineg(w), model.ineg(w)), model.imul(model.ineg(x), model.ineg(y)), model.imul(model.ineg(x), model.ineg(z)), model.imul(model.ineg(y), model.ineg(z)), model.imul(model.ineg(w), model.ineg(x)), model.imul(model.ineg(w), model.ineg(y)), model.imul(model.ineg(w), model.ineg(z)), sx, sy, sz) == model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), model.imul(y, z), model.imul(w, x), model.imul(w, y), model.imul(w, z), sx, sy, sz) : model.Mat4};
      %(Equal.sym(model.Int, model.imul(model.ineg(z), model.ineg(z)), model.imul(z, z), imul_neg_neg(z, z))) : {model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), _, model.imul(model.ineg(w), model.ineg(w)), model.imul(model.ineg(x), model.ineg(y)), model.imul(model.ineg(x), model.ineg(z)), model.imul(model.ineg(y), model.ineg(z)), model.imul(model.ineg(w), model.ineg(x)), model.imul(model.ineg(w), model.ineg(y)), model.imul(model.ineg(w), model.ineg(z)), sx, sy, sz) == model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), model.imul(y, z), model.imul(w, x), model.imul(w, y), model.imul(w, z), sx, sy, sz) : model.Mat4};
      %(Equal.sym(model.Int, model.imul(model.ineg(w), model.ineg(w)), model.imul(w, w), imul_neg_neg(w, w))) : {model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), _, model.imul(model.ineg(x), model.ineg(y)), model.imul(model.ineg(x), model.ineg(z)), model.imul(model.ineg(y), model.ineg(z)), model.imul(model.ineg(w), model.ineg(x)), model.imul(model.ineg(w), model.ineg(y)), model.imul(model.ineg(w), model.ineg(z)), sx, sy, sz) == model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), model.imul(y, z), model.imul(w, x), model.imul(w, y), model.imul(w, z), sx, sy, sz) : model.Mat4};
      %(Equal.sym(model.Int, model.imul(model.ineg(x), model.ineg(y)), model.imul(x, y), imul_neg_neg(x, y))) : {model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), _, model.imul(model.ineg(x), model.ineg(z)), model.imul(model.ineg(y), model.ineg(z)), model.imul(model.ineg(w), model.ineg(x)), model.imul(model.ineg(w), model.ineg(y)), model.imul(model.ineg(w), model.ineg(z)), sx, sy, sz) == model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), model.imul(y, z), model.imul(w, x), model.imul(w, y), model.imul(w, z), sx, sy, sz) : model.Mat4};
      %(Equal.sym(model.Int, model.imul(model.ineg(x), model.ineg(z)), model.imul(x, z), imul_neg_neg(x, z))) : {model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), _, model.imul(model.ineg(y), model.ineg(z)), model.imul(model.ineg(w), model.ineg(x)), model.imul(model.ineg(w), model.ineg(y)), model.imul(model.ineg(w), model.ineg(z)), sx, sy, sz) == model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), model.imul(y, z), model.imul(w, x), model.imul(w, y), model.imul(w, z), sx, sy, sz) : model.Mat4};
      %(Equal.sym(model.Int, model.imul(model.ineg(y), model.ineg(z)), model.imul(y, z), imul_neg_neg(y, z))) : {model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), _, model.imul(model.ineg(w), model.ineg(x)), model.imul(model.ineg(w), model.ineg(y)), model.imul(model.ineg(w), model.ineg(z)), sx, sy, sz) == model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), model.imul(y, z), model.imul(w, x), model.imul(w, y), model.imul(w, z), sx, sy, sz) : model.Mat4};
      %(Equal.sym(model.Int, model.imul(model.ineg(w), model.ineg(x)), model.imul(w, x), imul_neg_neg(w, x))) : {model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), model.imul(y, z), _, model.imul(model.ineg(w), model.ineg(y)), model.imul(model.ineg(w), model.ineg(z)), sx, sy, sz) == model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), model.imul(y, z), model.imul(w, x), model.imul(w, y), model.imul(w, z), sx, sy, sz) : model.Mat4};
      %(Equal.sym(model.Int, model.imul(model.ineg(w), model.ineg(y)), model.imul(w, y), imul_neg_neg(w, y))) : {model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), model.imul(y, z), model.imul(w, x), _, model.imul(model.ineg(w), model.ineg(z)), sx, sy, sz) == model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), model.imul(y, z), model.imul(w, x), model.imul(w, y), model.imul(w, z), sx, sy, sz) : model.Mat4};
      %(Equal.sym(model.Int, model.imul(model.ineg(w), model.ineg(z)), model.imul(w, z), imul_neg_neg(w, z))) : {model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), model.imul(y, z), model.imul(w, x), model.imul(w, y), _, sx, sy, sz) == model.mat4_from(tx, ty, tz, model.imul(x, x), model.imul(y, y), model.imul(z, z), model.imul(w, w), model.imul(x, y), model.imul(x, z), model.imul(y, z), model.imul(w, x), model.imul(w, y), model.imul(w, z), sx, sy, sz) : model.Mat4};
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

def valid_dim_false(w: Nat, max: Nat, hbad: {Nat.is_le(w, max) == False{} : Bool}) -> {model.valid_dim(w, max) == False{} : Bool}:
  %(Equal.sym(Bool, Nat.is_le(w, max), False{}, hbad)) : {Bool.and(_, Nat.is_gt(w, 0n)) == False{} : Bool};
  {==}

def hdr_wide_proof(+w: Nat, +h: Nat, hw: model.lt(8192n, w)) -> {model.dims_ok(w, h) == False{} : Bool}:
  %(Equal.sym(Bool, model.valid_dim(w, 8192n), False{}, valid_dim_false(w, 8192n, le_false_of_lt(8192n, w, hw)))) : {model.dims_ok_flags(_, model.valid_dim(h, 4096n)) == False{} : Bool};
  {==}

def hdr_tall_proof(+w: Nat, +h: Nat, hh: model.lt(4096n, h)) -> {model.dims_ok(w, h) == False{} : Bool}:
  %(Equal.sym(Bool, model.valid_dim(h, 4096n), False{}, valid_dim_false(h, 4096n, le_false_of_lt(4096n, h, hh)))) : {model.dims_ok_flags(model.valid_dim(w, 8192n), _) == False{} : Bool};
  and_false(model.valid_dim(w, 8192n))

def LAWS.hdr_too_wide_rejected(w, h, hw):
  hdr_wide_proof(w, h, hw)

def LAWS.hdr_too_tall_rejected(w, h, hh):
  hdr_tall_proof(w, h, hh)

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

def run_fits_false(n: Nat, remaining: Nat, h: model.lt(remaining, n)) -> {model.run_fits(remaining, n) == False{} : Bool}:
  match n:
    case 0n:
      match h:
    case 1n+np:
      match remaining:
        case 0n:
          {==}
        case 1n+rp:
          run_fits_false(np, rp, h)

def hdr_overflow_proof(+n: Nat, +w: Nat, v: Nat, rest: model.Runs, h: model.lt(w, n)) -> {model.decode_runs(model.RCons{model.Run{n, v}, rest}, w) == model.DErr{} : model.DecodeOut}:
  %(Equal.sym(Bool, model.run_fits(w, n), False{}, run_fits_false(n, w, h))) : {model.finish_run(_, model.decode_runs(rest, Nat.sub(w, n)), v, n) == model.DErr{} : model.DecodeOut};
  {==}

def LAWS.hdr_overflowing_run_rejected(n, w, v, rest, h):
  hdr_overflow_proof(n, w, v, rest, h)

def LAWS.hdr_truncated_scanline_rejected(rp):
  {==}

def run_fits_zero(n: Nat) -> {model.run_fits(n, 0n) == True{} : Bool}:
  match n:
    case 0n:
      {==}
    case 1n+np:
      {==}

def rle_flat_proof(bs: model.Bytes) -> {model.decode_runs(model.encode_runs(bs), model.byte_len(bs)) == model.DOk{model.decode_flat(bs)} : model.DecodeOut}:
  match bs:
    case model.BNil{}:
      {==}
    case model.BCons{+v, +rest}:
      %(Equal.sym(Bool, model.run_fits(model.byte_len(rest), 0n), True{}, run_fits_zero(model.byte_len(rest)))) : {model.finish_run(_, model.decode_runs(model.encode_runs(rest), Nat.sub(Nat.add(1n, model.byte_len(rest)), 1n)), v, 1n) == model.DOk{model.BCons{v, rest}} : model.DecodeOut};
      %(Equal.sym(Nat, Nat.sub(model.byte_len(rest), 0n), model.byte_len(rest), nat_sub_zero(model.byte_len(rest)))) : {model.finish_run(True{}, model.decode_runs(model.encode_runs(rest), _), v, 1n) == model.DOk{model.BCons{v, rest}} : model.DecodeOut};
      %(Equal.sym(model.DecodeOut, model.decode_runs(model.encode_runs(rest), model.byte_len(rest)), model.DOk{model.decode_flat(rest)}, rle_flat_proof(rest))) : {model.finish_run(True{}, _, v, 1n) == model.DOk{model.BCons{v, rest}} : model.DecodeOut};
      {==}

def LAWS.hdr_rle_scanline_equals_flat(bs):
  rle_flat_proof(bs)

def LAWS.hdr_rle_run_expands(n, v, rest):
  {==}

def LAWS.hdr_rle_encode_step(v, rest):
  {==}

# ===========================================================================
# sRGB and mips
# ===========================================================================

def half_double(n: Nat) -> {model.half(model.double(n)) == n : Nat}:
  match n:
    case 0n:
      {==}
    case 1n+np:
      %(half_double(np)) : {Nat.add(1n, model.half(model.double(np))) == Nat.add(1n, _) : Nat};
      {==}

def LAWS.srgb_8bit_roundtrip(b, hb):
  half_double(b)

def mip_len_formula(w: model.Dim, h: model.Dim) -> {model.mip_len(w, h) == Nat.add(1n, Nat.max(model.dim_lg(w), model.dim_lg(h))) : Nat}:
  match w:
    case model.DEnd{}:
      match h:
        case model.DEnd{}:
          {==}
        case model.DExt{bit, +hr}:
          %(Equal.sym(Nat, model.mip_len(model.DEnd{}, hr), Nat.add(1n, Nat.max(model.dim_lg(model.DEnd{}), model.dim_lg(hr))), mip_len_formula(model.DEnd{}, hr))) : {Nat.add(1n, _) == Nat.add(1n, Nat.max(model.dim_lg(model.DEnd{}), model.dim_lg(model.DExt{bit, hr}))) : Nat};
          {==}
    case model.DExt{bit, +wr}:
      match h:
        case model.DEnd{}:
          %(Equal.sym(Nat, model.mip_len(wr, model.DEnd{}), Nat.add(1n, Nat.max(model.dim_lg(wr), model.dim_lg(model.DEnd{}))), mip_len_formula(wr, model.DEnd{}))) : {Nat.add(1n, _) == Nat.add(1n, Nat.max(model.dim_lg(model.DExt{bit, wr}), model.dim_lg(model.DEnd{}))) : Nat};
          %(Equal.sym(Nat, Nat.max(model.dim_lg(wr), 0n), model.dim_lg(wr), max_zero_r(model.dim_lg(wr)))) : {Nat.add(1n, Nat.add(1n, _)) == Nat.add(1n, Nat.max(Nat.add(1n, model.dim_lg(wr)), 0n)) : Nat};
          %(Equal.sym(Nat, Nat.max(Nat.add(1n, model.dim_lg(wr)), 0n), Nat.add(1n, model.dim_lg(wr)), max_zero_r(Nat.add(1n, model.dim_lg(wr))))) : {Nat.add(1n, Nat.add(1n, model.dim_lg(wr))) == Nat.add(1n, _) : Nat};
          {==}
        case model.DExt{bit2, +hr}:
          %(Equal.sym(Nat, model.mip_len(wr, hr), Nat.add(1n, Nat.max(model.dim_lg(wr), model.dim_lg(hr))), mip_len_formula(wr, hr))) : {Nat.add(1n, _) == Nat.add(1n, Nat.max(model.dim_lg(model.DExt{bit, wr}), model.dim_lg(model.DExt{bit2, hr}))) : Nat};
          {==}

def LAWS.mip_chain_length(w, h):
  mip_len_formula(w, h)

def nat_add_succ(a: Nat, b: Nat) -> {Nat.add(a, Nat.add(1n, b)) == Nat.add(1n, Nat.add(a, b)) : Nat}:
  match a:
    case 0n:
      {==}
    case 1n+ap:
      %(Equal.sym(Nat, Nat.add(ap, Nat.add(1n, b)), Nat.add(1n, Nat.add(ap, b)), nat_add_succ(ap, b))) : {Nat.add(1n, _) == Nat.add(1n, Nat.add(1n, Nat.add(ap, b))) : Nat};
      {==}

def add_shift(+p: Nat) -> {Nat.add(p, Nat.add(1n, p)) == Nat.add(1n, Nat.add(p, p)) : Nat}:
  nat_add_succ(p, p)

def add_self_double(+n: Nat) -> {Nat.add(n, n) == model.double(n) : Nat}:
  match n:
    case 0n:
      {==}
    case 1n+np:
      %(Equal.sym(Nat, Nat.add(np, Nat.add(1n, np)), Nat.add(1n, Nat.add(np, np)), add_shift(np))) : {Nat.add(1n, _) == Nat.add(1n, Nat.add(1n, model.double(np))) : Nat};
      %(Equal.sym(Nat, Nat.add(np, np), model.double(np), add_self_double(np))) : {Nat.add(1n, Nat.add(1n, _)) == Nat.add(1n, Nat.add(1n, model.double(np))) : Nat};
      {==}

def avg2_self(+c: Nat) -> {model.avg2(c, c) == c : Nat}:
  %(Equal.sym(Nat, Nat.add(c, c), model.double(c), add_self_double(c))) : {model.half(_) == c : Nat};
  half_double(c)

def avg4_self(+c: Nat) -> {model.avg4(c, c, c, c) == c : Nat}:
  %(Equal.sym(Nat, model.avg2(c, c), c, avg2_self(c))) : {model.avg2(_, model.avg2(c, c)) == c : Nat};
  %(Equal.sym(Nat, model.avg2(c, c), c, avg2_self(c))) : {model.avg2(c, _) == c : Nat};
  avg2_self(c)

def mip_constant_proof(+c: Nat, levels: Nat) -> {model.const_levels(levels, c) == c : Nat}:
  match levels:
    case 0n:
      {==}
    case 1n+np:
      %(Equal.sym(Nat, model.avg4(c, c, c, c), c, avg4_self(c))) : {model.const_levels(np, _) == c : Nat};
      mip_constant_proof(c, np)

def LAWS.mip_constant_image_stays_constant(c, levels):
  mip_constant_proof(c, levels)

def LAWS.mip_final_level_is_one_by_one(w, h):
  match w:
    case model.DEnd{}:
      match h:
        case model.DEnd{}:
          {==}
        case model.DExt{bit, +hr}:
          LAWS.mip_final_level_is_one_by_one(model.DEnd{}, hr)
    case model.DExt{bit, +wr}:
      match h:
        case model.DEnd{}:
          LAWS.mip_final_level_is_one_by_one(wr, model.DEnd{})
        case model.DExt{bit2, +hr}:
          LAWS.mip_final_level_is_one_by_one(wr, hr)
