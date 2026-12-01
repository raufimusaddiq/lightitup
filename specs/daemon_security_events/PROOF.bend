import Base
import ./LAWS.bend as Laws
import ./model.bend as M

# ----- 1. Policy lattice ---------------------------------------------------

def Laws.policy_strict_le_balanced(c, g):
  match c g:
    case M.BundleRead{} False{}:
      {==}
    case M.BundleRead{} True{}:
      {==}
    case M.ExternalRead{} False{}:
      {==}
    case M.ExternalRead{} True{}:
      {==}
    case M.LocalNet{} False{}:
      {==}
    case M.LocalNet{} True{}:
      {==}
    case M.RemoteNet{} False{}:
      {==}
    case M.RemoteNet{} True{}:
      {==}
    case M.ShmRead{} False{}:
      {==}
    case M.ShmRead{} True{}:
      {==}
    case M.CommandRun{} False{}:
      {==}
    case M.CommandRun{} True{}:
      {==}
    case M.ElevatedBuiltin{} False{}:
      {==}
    case M.ElevatedBuiltin{} True{}:
      {==}
    case M.UndeclaredAction{} False{}:
      {==}
    case M.UndeclaredAction{} True{}:
      {==}

def Laws.policy_balanced_le_dev(c, g):
  match c g:
    case M.BundleRead{} False{}:
      {==}
    case M.BundleRead{} True{}:
      {==}
    case M.ExternalRead{} False{}:
      {==}
    case M.ExternalRead{} True{}:
      {==}
    case M.LocalNet{} False{}:
      {==}
    case M.LocalNet{} True{}:
      {==}
    case M.RemoteNet{} False{}:
      {==}
    case M.RemoteNet{} True{}:
      {==}
    case M.ShmRead{} False{}:
      {==}
    case M.ShmRead{} True{}:
      {==}
    case M.CommandRun{} False{}:
      {==}
    case M.CommandRun{} True{}:
      {==}
    case M.ElevatedBuiltin{} False{}:
      {==}
    case M.ElevatedBuiltin{} True{}:
      {==}
    case M.UndeclaredAction{} False{}:
      {==}
    case M.UndeclaredAction{} True{}:
      {==}

def Laws.policy_dev_permissive():
  {==}

def Laws.bool_or_idem(a, b):
  match a b:
    case True{} True{}:
      {==}
    case True{} False{}:
      {==}
    case False{} True{}:
      {==}
    case False{} False{}:
      {==}

def Laws.bool_or_true(a):
  match a:
    case True{}:
      {==}
    case False{}:
      {==}

def Laws.bool_or_false(a):
  match a:
    case True{}:
      {==}
    case False{}:
      {==}

def Laws.wid_eq_refl(w):
  match w:
    case M.W1{}:
      {==}
    case M.W2{}:
      {==}

def Laws.cap_eq_refl(c):
  match c:
    case M.GRead{}:
      {==}
    case M.GNet{}:
      {==}
    case M.GExec{}:
      {==}

def Laws.grant_preserves(g, w, c, w2, c2):
  {==}

def Laws.grant_monotone(g, w, c):
  match w c:
    case M.W1{} M.GRead{}:
      Laws.bool_or_true(M.has(g, w, c))
    case M.W1{} M.GNet{}:
      Laws.bool_or_true(M.has(g, w, c))
    case M.W1{} M.GExec{}:
      Laws.bool_or_true(M.has(g, w, c))
    case M.W2{} M.GRead{}:
      Laws.bool_or_true(M.has(g, w, c))
    case M.W2{} M.GNet{}:
      Laws.bool_or_true(M.has(g, w, c))
    case M.W2{} M.GExec{}:
      Laws.bool_or_true(M.has(g, w, c))

def Laws.grant_idempotent(g, w, c, w2, c2):
  Laws.bool_or_idem(M.has(g, w2, c2), Bool.and(M.wid_eq(w, w2), M.cap_eq(c, c2)))

def Laws.grant_isolated_w1(g, c1, c2):
  Laws.bool_or_false(M.has(g, M.W2{}, c2))

def Laws.grant_isolated_w2(g, c1, c2):
  Laws.bool_or_false(M.has(g, M.W1{}, c2))

# ----- 2. Loopback origin & webhook ---------------------------------------

def Laws.origin_accepts_local4():
  {==}

def Laws.origin_accepts_local6():
  {==}

def Laws.origin_accepts_localname():
  {==}

def Laws.origin_rejects_lookalike4():
  {==}

def Laws.origin_rejects_lookalikename():
  {==}

def Laws.origin_rejects_foreign():
  {==}

def Laws.origin_rejects_malformed():
  {==}

def Laws.webhook_malformed_first(o, a, p, pa, j):
  {==}

def Laws.webhook_origin_before_auth(a, p, pa, j):
  {==}

def Laws.webhook_auth_before_method(p, pa, j):
  {==}

def Laws.webhook_method_before_path(pa, j):
  {==}

def Laws.webhook_path_before_json(j):
  {==}

def Laws.webhook_bad_json():
  {==}

def Laws.webhook_ok():
  {==}

def Laws.webhook_push_iff_ok(v):
  match v:
    case M.VMalformed{}:
      {==}
    case M.VBadOrigin{}:
      {==}
    case M.VUnauth{}:
      {==}
    case M.VMethod{}:
      {==}
    case M.VPath{}:
      {==}
    case M.VJson{}:
      {==}
    case M.VOk{}:
      {==}

# ----- 3. Bundle paths -----------------------------------------------------

def Laws.bundle_accepts_safe():
  {==}

def Laws.bundle_accepts_nested():
  {==}

def Laws.bundle_rejects_parent():
  {==}

def Laws.bundle_rejects_inner_parent():
  {==}

def Laws.bundle_rejects_leading_slash():
  {==}

def Laws.bundle_rejects_leading_backslash():
  {==}

def Laws.bundle_rejects_drive():
  {==}

def Laws.bundle_rejects_empty():
  {==}

def Laws.bundle_rejects_dot():
  {==}

def Laws.bundle_import_export_agree(p, s, l):
  {==}

def Laws.nat_succ_not_le(n):
  match n:
    case 0n:
      {==}
    case 1n+p:
      %Laws.nat_succ_not_le(p) : {Nat.is_le((1n + (1n + p) : Nat), (1n + p : Nat)) == _ : Bool}
      {==}

def Laws.bundle_size_over_limit(l):
  %Laws.nat_succ_not_le(l) : {Nat.is_le((1n + (1n + l) : Nat), (1n + l : Nat)) == _ : Bool}
  {==}

def Laws.size_validity_succ(l):
  match l:
    case 0n:
      {==}
    case 1n+p:
      Laws.size_validity_succ(p)

def Laws.combine_validity_invalid(v):
  match v:
    case M.Valid{}:
      {==}
    case M.Invalid{}:
      {==}

def Laws.all_validity_tail_invalid(p, s, tail, limit, h):
  %Equal.sym(M.Validity, M.all_validity(tail, limit), M.Invalid{}, h) : {M.combine_validity(M.entry_validity(p, s, limit), _) == M.Invalid{} : M.Validity}
  Laws.combine_validity_invalid(M.entry_validity(p, s, limit))

def Laws.import_atomic(xs, limit, h):
  %Equal.sym(M.Validity, M.all_validity(xs, limit), M.Invalid{}, h) : {M.writes_if(xs, _) == 0n : Nat}
  {==}

def Laws.import_commits_valid(xs, limit, h):
  %Equal.sym(M.Validity, M.all_validity(xs, limit), M.Valid{}, h) : {M.writes_if(xs, _) == M.entries_len(xs) : Nat}
  {==}

def Laws.import_atomic_bad_parent(s, tail, limit):
  {==}

def Laws.import_atomic_bad_inner_parent(s, tail, limit):
  {==}

def Laws.import_atomic_bad_leading_slash(s, tail, limit):
  {==}

def Laws.import_atomic_bad_leading_backslash(s, tail, limit):
  {==}

def Laws.import_atomic_bad_drive(s, tail, limit):
  {==}

def Laws.import_atomic_bad_empty(s, tail, limit):
  {==}

def Laws.import_atomic_bad_dot(s, tail, limit):
  {==}

def Laws.all_validity_oversized_head(l, tail):
  %Equal.sym(M.Validity, M.size_validity((1n + l : Nat), l), M.Invalid{}, Laws.size_validity_succ(l)) : {M.combine_validity(_, M.all_validity(tail, l)) == M.Invalid{} : M.Validity}
  {==}

def Laws.import_atomic_oversized(l, tail):
  %Equal.sym(M.Validity, M.all_validity(M.ECons{M.Entry{M.PSafe{}, (1n + l : Nat)}, tail}, l), M.Invalid{}, Laws.all_validity_oversized_head(l, tail)) : {M.writes_if(M.ECons{M.Entry{M.PSafe{}, (1n + l : Nat)}, tail}, _) == 0n : Nat}
  {==}


# ===== 4. Coalescing =======================================================

def Laws.le_refl(n):
  match n:
    case 0n:
      Unit{}
    case 1n+p:
      Laws.le_refl(p)

def Laws.le_succ(a, n, ih):
  match a n:
    case 0n _:
      Unit{}
    case 1n+ap 0n:
      match ih:
    case 1n+ap 1n+np:
      Laws.le_succ(ap, np, ih)

def Laws.le_trans(a, b, c, h1, h2):
  match a b c:
    case 0n _ _:
      Unit{}
    case 1n+ap 0n _:
      match h1:
    case 1n+ap 1n+bp 0n:
      match h2:
    case 1n+ap 1n+bp 1n+cp:
      Laws.le_trans(ap, bp, cp, h1, h2)

def Laws.sum_add_assoc(a, b, c):
  match c:
    case 0n:
      {==}
    case 1n+cp:
      %Laws.sum_add_assoc(a, b, cp) : {Nat.add(1n, M.sum_add(a, M.sum_add(b, cp))) == Nat.add(1n, _) : Nat}
      {==}

def Laws.acc_combine_none(b):
  match b:
    case M.ANone{}:
      {==}
    case M.ASome{bd}:
      {==}

def Laws.acc_combine_add(b, a, d):
  match b a:
    case M.ANone{} M.ANone{}:
      {==}
    case M.ANone{} M.ASome{ad}:
      {==}
    case M.ASome{bd} M.ANone{}:
      {==}
    case M.ASome{bd} M.ASome{ad}:
      %Laws.sum_add_assoc(bd, ad, d) : {M.ASome{M.sum_add(bd, M.sum_add(ad, d))} == M.ASome{_} : M.WAcc}
      {==}

# ----- Pass 1: dedup_for / dedup_state -------------------------------------

def Laws.dedup_for_combine(xs, w, h1, p1, r1, h2, p2, r2):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          %Laws.dedup_for_combine(t, w, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EClick{i, n}, M.dedup_for(w, t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EClick{i, n}, _} : M.EvList}
          {==}
        case M.EOther{n}:
          %Laws.dedup_for_combine(t, w, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EOther{n}, M.dedup_for(w, t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EOther{n}, _} : M.EvList}
          {==}
        case M.EWheel{i, d}:
          %Laws.dedup_for_combine(t, w, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EWheel{i, d}, M.dedup_for(w, t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EWheel{i, d}, _} : M.EvList}
          {==}
        case M.EHover{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match h1 h2:
                case True{} True{}:
                  Laws.dedup_for_combine(t, M.W1{}, True{}, p1, r1, True{}, p2, r2)
                case True{} False{}:
                  Laws.dedup_for_combine(t, M.W1{}, True{}, p1, r1, False{}, p2, r2)
                case False{} True{}:
                  Laws.dedup_for_combine(t, M.W1{}, True{}, p1, r1, True{}, p2, r2)
                case False{} False{}:
                  %Laws.dedup_for_combine(t, M.W1{}, True{}, p1, r1, True{}, p2, r2) : {M.VCons{M.EHover{M.W1{}, n}, M.dedup_for(M.W1{}, t, True{}, Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EHover{M.W1{}, n}, _} : M.EvList}
                  {==}
            case M.W1{} M.W2{}:
              %Laws.dedup_for_combine(t, M.W2{}, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EHover{M.W1{}, n}, M.dedup_for(M.W2{}, t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EHover{M.W1{}, n}, _} : M.EvList}
              {==}
            case M.W2{} M.W1{}:
              %Laws.dedup_for_combine(t, M.W1{}, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EHover{M.W2{}, n}, M.dedup_for(M.W1{}, t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EHover{M.W2{}, n}, _} : M.EvList}
              {==}
            case M.W2{} M.W2{}:
              match h1 h2:
                case True{} True{}:
                  Laws.dedup_for_combine(t, M.W2{}, True{}, p1, r1, True{}, p2, r2)
                case True{} False{}:
                  Laws.dedup_for_combine(t, M.W2{}, True{}, p1, r1, False{}, p2, r2)
                case False{} True{}:
                  Laws.dedup_for_combine(t, M.W2{}, True{}, p1, r1, True{}, p2, r2)
                case False{} False{}:
                  %Laws.dedup_for_combine(t, M.W2{}, True{}, p1, r1, True{}, p2, r2) : {M.VCons{M.EHover{M.W2{}, n}, M.dedup_for(M.W2{}, t, True{}, Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EHover{M.W2{}, n}, _} : M.EvList}
                  {==}
        case M.EPointer{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match p1 p2:
                case True{} True{}:
                  Laws.dedup_for_combine(t, M.W1{}, h1, True{}, r1, h2, True{}, r2)
                case True{} False{}:
                  Laws.dedup_for_combine(t, M.W1{}, h1, True{}, r1, h2, False{}, r2)
                case False{} True{}:
                  Laws.dedup_for_combine(t, M.W1{}, h1, True{}, r1, h2, True{}, r2)
                case False{} False{}:
                  %Laws.dedup_for_combine(t, M.W1{}, h1, True{}, r1, h2, True{}, r2) : {M.VCons{M.EPointer{M.W1{}, n}, M.dedup_for(M.W1{}, t, Bool.or(h1, h2), True{}, Bool.or(r1, r2))} == M.VCons{M.EPointer{M.W1{}, n}, _} : M.EvList}
                  {==}
            case M.W1{} M.W2{}:
              %Laws.dedup_for_combine(t, M.W2{}, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EPointer{M.W1{}, n}, M.dedup_for(M.W2{}, t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EPointer{M.W1{}, n}, _} : M.EvList}
              {==}
            case M.W2{} M.W1{}:
              %Laws.dedup_for_combine(t, M.W1{}, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EPointer{M.W2{}, n}, M.dedup_for(M.W1{}, t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EPointer{M.W2{}, n}, _} : M.EvList}
              {==}
            case M.W2{} M.W2{}:
              match p1 p2:
                case True{} True{}:
                  Laws.dedup_for_combine(t, M.W2{}, h1, True{}, r1, h2, True{}, r2)
                case True{} False{}:
                  Laws.dedup_for_combine(t, M.W2{}, h1, True{}, r1, h2, False{}, r2)
                case False{} True{}:
                  Laws.dedup_for_combine(t, M.W2{}, h1, True{}, r1, h2, True{}, r2)
                case False{} False{}:
                  %Laws.dedup_for_combine(t, M.W2{}, h1, True{}, r1, h2, True{}, r2) : {M.VCons{M.EPointer{M.W2{}, n}, M.dedup_for(M.W2{}, t, Bool.or(h1, h2), True{}, Bool.or(r1, r2))} == M.VCons{M.EPointer{M.W2{}, n}, _} : M.EvList}
                  {==}
        case M.EResize{i, rw, finished}:
          match i finished w:
            case M.W1{} True{} M.W1{}:
              %Laws.dedup_for_combine(t, M.W1{}, h1, p1, True{}, h2, p2, True{}) : {M.VCons{M.EResize{M.W1{}, rw, True{}}, M.dedup_for(M.W1{}, t, Bool.or(h1, h2), Bool.or(p1, p2), True{})} == M.VCons{M.EResize{M.W1{}, rw, True{}}, _} : M.EvList}
              {==}
            case M.W1{} True{} M.W2{}:
              %Laws.dedup_for_combine(t, M.W2{}, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EResize{M.W1{}, rw, True{}}, M.dedup_for(M.W2{}, t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EResize{M.W1{}, rw, True{}}, _} : M.EvList}
              {==}
            case M.W2{} True{} M.W1{}:
              %Laws.dedup_for_combine(t, M.W1{}, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EResize{M.W2{}, rw, True{}}, M.dedup_for(M.W1{}, t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EResize{M.W2{}, rw, True{}}, _} : M.EvList}
              {==}
            case M.W2{} True{} M.W2{}:
              %Laws.dedup_for_combine(t, M.W2{}, h1, p1, True{}, h2, p2, True{}) : {M.VCons{M.EResize{M.W2{}, rw, True{}}, M.dedup_for(M.W2{}, t, Bool.or(h1, h2), Bool.or(p1, p2), True{})} == M.VCons{M.EResize{M.W2{}, rw, True{}}, _} : M.EvList}
              {==}
            case M.W1{} False{} M.W1{}:
              match r1 r2:
                case True{} True{}:
                  Laws.dedup_for_combine(t, M.W1{}, h1, p1, True{}, h2, p2, True{})
                case True{} False{}:
                  Laws.dedup_for_combine(t, M.W1{}, h1, p1, True{}, h2, p2, False{})
                case False{} True{}:
                  Laws.dedup_for_combine(t, M.W1{}, h1, p1, True{}, h2, p2, True{})
                case False{} False{}:
                  %Laws.dedup_for_combine(t, M.W1{}, h1, p1, True{}, h2, p2, True{}) : {M.VCons{M.EResize{M.W1{}, rw, False{}}, M.dedup_for(M.W1{}, t, Bool.or(h1, h2), Bool.or(p1, p2), True{})} == M.VCons{M.EResize{M.W1{}, rw, False{}}, _} : M.EvList}
                  {==}
            case M.W1{} False{} M.W2{}:
              %Laws.dedup_for_combine(t, M.W2{}, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EResize{M.W1{}, rw, False{}}, M.dedup_for(M.W2{}, t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EResize{M.W1{}, rw, False{}}, _} : M.EvList}
              {==}
            case M.W2{} False{} M.W1{}:
              %Laws.dedup_for_combine(t, M.W1{}, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EResize{M.W2{}, rw, False{}}, M.dedup_for(M.W1{}, t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EResize{M.W2{}, rw, False{}}, _} : M.EvList}
              {==}
            case M.W2{} False{} M.W2{}:
              match r1 r2:
                case True{} True{}:
                  Laws.dedup_for_combine(t, M.W2{}, h1, p1, True{}, h2, p2, True{})
                case True{} False{}:
                  Laws.dedup_for_combine(t, M.W2{}, h1, p1, True{}, h2, p2, False{})
                case False{} True{}:
                  Laws.dedup_for_combine(t, M.W2{}, h1, p1, True{}, h2, p2, True{})
                case False{} False{}:
                  %Laws.dedup_for_combine(t, M.W2{}, h1, p1, True{}, h2, p2, True{}) : {M.VCons{M.EResize{M.W2{}, rw, False{}}, M.dedup_for(M.W2{}, t, Bool.or(h1, h2), Bool.or(p1, p2), True{})} == M.VCons{M.EResize{M.W2{}, rw, False{}}, _} : M.EvList}
                  {==}

def Laws.dedup_for_commute(xs, h1, p1, r1, h2, p2, r2):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          %Laws.dedup_for_commute(t, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EClick{i, n}, M.dedup_for(M.W1{}, M.dedup_for(M.W2{}, t, h2, p2, r2), h1, p1, r1)} == M.VCons{M.EClick{i, n}, _} : M.EvList}
          {==}
        case M.EOther{n}:
          %Laws.dedup_for_commute(t, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EOther{n}, M.dedup_for(M.W1{}, M.dedup_for(M.W2{}, t, h2, p2, r2), h1, p1, r1)} == M.VCons{M.EOther{n}, _} : M.EvList}
          {==}
        case M.EWheel{i, d}:
          %Laws.dedup_for_commute(t, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EWheel{i, d}, M.dedup_for(M.W1{}, M.dedup_for(M.W2{}, t, h2, p2, r2), h1, p1, r1)} == M.VCons{M.EWheel{i, d}, _} : M.EvList}
          {==}
        case M.EHover{i, n}:
          match i:
            case M.W1{}:
              match h1:
                case True{}:
                  Laws.dedup_for_commute(t, True{}, p1, r1, h2, p2, r2)
                case False{}:
                  %Laws.dedup_for_commute(t, True{}, p1, r1, h2, p2, r2) : {M.VCons{M.EHover{M.W1{}, n}, M.dedup_for(M.W1{}, M.dedup_for(M.W2{}, t, h2, p2, r2), True{}, p1, r1)} == M.VCons{M.EHover{M.W1{}, n}, _} : M.EvList}
                  {==}
            case M.W2{}:
              match h2:
                case True{}:
                  Laws.dedup_for_commute(t, h1, p1, r1, True{}, p2, r2)
                case False{}:
                  %Laws.dedup_for_commute(t, h1, p1, r1, True{}, p2, r2) : {M.VCons{M.EHover{M.W2{}, n}, M.dedup_for(M.W1{}, M.dedup_for(M.W2{}, t, True{}, p2, r2), h1, p1, r1)} == M.VCons{M.EHover{M.W2{}, n}, _} : M.EvList}
                  {==}
        case M.EPointer{i, n}:
          match i:
            case M.W1{}:
              match p1:
                case True{}:
                  Laws.dedup_for_commute(t, h1, True{}, r1, h2, p2, r2)
                case False{}:
                  %Laws.dedup_for_commute(t, h1, True{}, r1, h2, p2, r2) : {M.VCons{M.EPointer{M.W1{}, n}, M.dedup_for(M.W1{}, M.dedup_for(M.W2{}, t, h2, p2, r2), h1, True{}, r1)} == M.VCons{M.EPointer{M.W1{}, n}, _} : M.EvList}
                  {==}
            case M.W2{}:
              match p2:
                case True{}:
                  Laws.dedup_for_commute(t, h1, p1, r1, h2, True{}, r2)
                case False{}:
                  %Laws.dedup_for_commute(t, h1, p1, r1, h2, True{}, r2) : {M.VCons{M.EPointer{M.W2{}, n}, M.dedup_for(M.W1{}, M.dedup_for(M.W2{}, t, h2, True{}, r2), h1, p1, r1)} == M.VCons{M.EPointer{M.W2{}, n}, _} : M.EvList}
                  {==}
        case M.EResize{i, rw, finished}:
          match i finished:
            case M.W1{} True{}:
              %Laws.dedup_for_commute(t, h1, p1, True{}, h2, p2, r2) : {M.VCons{M.EResize{M.W1{}, rw, True{}}, M.dedup_for(M.W1{}, M.dedup_for(M.W2{}, t, h2, p2, r2), h1, p1, True{})} == M.VCons{M.EResize{M.W1{}, rw, True{}}, _} : M.EvList}
              {==}
            case M.W2{} True{}:
              %Laws.dedup_for_commute(t, h1, p1, r1, h2, p2, True{}) : {M.VCons{M.EResize{M.W2{}, rw, True{}}, M.dedup_for(M.W1{}, M.dedup_for(M.W2{}, t, h2, p2, True{}), h1, p1, r1)} == M.VCons{M.EResize{M.W2{}, rw, True{}}, _} : M.EvList}
              {==}
            case M.W1{} False{}:
              match r1:
                case True{}:
                  Laws.dedup_for_commute(t, h1, p1, True{}, h2, p2, r2)
                case False{}:
                  %Laws.dedup_for_commute(t, h1, p1, True{}, h2, p2, r2) : {M.VCons{M.EResize{M.W1{}, rw, False{}}, M.dedup_for(M.W1{}, M.dedup_for(M.W2{}, t, h2, p2, r2), h1, p1, True{})} == M.VCons{M.EResize{M.W1{}, rw, False{}}, _} : M.EvList}
                  {==}
            case M.W2{} False{}:
              match r2:
                case True{}:
                  Laws.dedup_for_commute(t, h1, p1, r1, h2, p2, True{})
                case False{}:
                  %Laws.dedup_for_commute(t, h1, p1, r1, h2, p2, True{}) : {M.VCons{M.EResize{M.W2{}, rw, False{}}, M.dedup_for(M.W1{}, M.dedup_for(M.W2{}, t, h2, p2, True{}), h1, p1, r1)} == M.VCons{M.EResize{M.W2{}, rw, False{}}, _} : M.EvList}
                  {==}

def Laws.dedup_state_idem(xs):
  +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
  %Equal.sym(M.EvList, M.dedup_for(M.W1{}, M.dedup_for(M.W2{}, d1, False{}, False{}, False{}), False{}, False{}, False{}), M.dedup_for(M.W2{}, M.dedup_for(M.W1{}, d1, False{}, False{}, False{}), False{}, False{}, False{}), Laws.dedup_for_commute(d1, False{}, False{}, False{}, False{}, False{}, False{})) : {M.dedup_for(M.W2{}, _, False{}, False{}, False{}) == M.dedup_for(M.W2{}, d1, False{}, False{}, False{}) : M.EvList}
  %Laws.dedup_for_combine(xs, M.W1{}, False{}, False{}, False{}, False{}, False{}, False{}) : {M.dedup_for(M.W2{}, M.dedup_for(M.W2{}, _, False{}, False{}, False{}), False{}, False{}, False{}) == M.dedup_for(M.W2{}, d1, False{}, False{}, False{}) : M.EvList}
  %Laws.dedup_for_combine(d1, M.W2{}, False{}, False{}, False{}, False{}, False{}, False{}) : {_ == M.dedup_for(M.W2{}, d1, False{}, False{}, False{}) : M.EvList}
  {==}

def Laws.dedup_for_len_le(xs, w, sh, sp, sr):
  match xs:
    case M.VNil{}:
      Unit{}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_len_le(t, w, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.dedup_for_len_le(t, w, sh, sp, sr)
        case M.EOther{n}:
          Laws.dedup_for_len_le(t, w, sh, sp, sr)
        case M.EHover{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sh:
                case True{}:
                  Laws.le_succ(M.ev_len(M.dedup_for(M.W1{}, t, True{}, sp, sr)), M.ev_len(t), Laws.dedup_for_len_le(t, M.W1{}, True{}, sp, sr))
                case False{}:
                  Laws.dedup_for_len_le(t, M.W1{}, True{}, sp, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_len_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_len_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} M.W2{}:
              match sh:
                case True{}:
                  Laws.le_succ(M.ev_len(M.dedup_for(M.W2{}, t, True{}, sp, sr)), M.ev_len(t), Laws.dedup_for_len_le(t, M.W2{}, True{}, sp, sr))
                case False{}:
                  Laws.dedup_for_len_le(t, M.W2{}, True{}, sp, sr)
        case M.EPointer{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sp:
                case True{}:
                  Laws.le_succ(M.ev_len(M.dedup_for(M.W1{}, t, sh, True{}, sr)), M.ev_len(t), Laws.dedup_for_len_le(t, M.W1{}, sh, True{}, sr))
                case False{}:
                  Laws.dedup_for_len_le(t, M.W1{}, sh, True{}, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_len_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_len_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} M.W2{}:
              match sp:
                case True{}:
                  Laws.le_succ(M.ev_len(M.dedup_for(M.W2{}, t, sh, True{}, sr)), M.ev_len(t), Laws.dedup_for_len_le(t, M.W2{}, sh, True{}, sr))
                case False{}:
                  Laws.dedup_for_len_le(t, M.W2{}, sh, True{}, sr)
        case M.EResize{i, rw, finished}:
          match i finished w:
            case M.W1{} True{} M.W1{}:
              Laws.dedup_for_len_le(t, M.W1{}, sh, sp, True{})
            case M.W1{} True{} M.W2{}:
              Laws.dedup_for_len_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} True{} M.W1{}:
              Laws.dedup_for_len_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} True{} M.W2{}:
              Laws.dedup_for_len_le(t, M.W2{}, sh, sp, True{})
            case M.W1{} False{} M.W1{}:
              match sr:
                case True{}:
                  Laws.le_succ(M.ev_len(M.dedup_for(M.W1{}, t, sh, sp, True{})), M.ev_len(t), Laws.dedup_for_len_le(t, M.W1{}, sh, sp, True{}))
                case False{}:
                  Laws.dedup_for_len_le(t, M.W1{}, sh, sp, True{})
            case M.W1{} False{} M.W2{}:
              Laws.dedup_for_len_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} False{} M.W1{}:
              Laws.dedup_for_len_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} False{} M.W2{}:
              match sr:
                case True{}:
                  Laws.le_succ(M.ev_len(M.dedup_for(M.W2{}, t, sh, sp, True{})), M.ev_len(t), Laws.dedup_for_len_le(t, M.W2{}, sh, sp, True{}))
                case False{}:
                  Laws.dedup_for_len_le(t, M.W2{}, sh, sp, True{})

def Laws.dedup_for_clicks(xs, w, sh, sp, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          %Laws.dedup_for_clicks(t, w, sh, sp, sr) : {M.ClickEv{i, n} <> M.clicks(M.dedup_for(w, t, sh, sp, sr)) == M.ClickEv{i, n} <> _ : List<M.ClickEv>}
          {==}
        case M.EWheel{i, d}:
          Laws.dedup_for_clicks(t, w, sh, sp, sr)
        case M.EOther{n}:
          Laws.dedup_for_clicks(t, w, sh, sp, sr)
        case M.EHover{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sh:
                case True{}:
                  Laws.dedup_for_clicks(t, M.W1{}, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_clicks(t, M.W1{}, True{}, sp, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_clicks(t, M.W2{}, sh, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_clicks(t, M.W1{}, sh, sp, sr)
            case M.W2{} M.W2{}:
              match sh:
                case True{}:
                  Laws.dedup_for_clicks(t, M.W2{}, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_clicks(t, M.W2{}, True{}, sp, sr)
        case M.EPointer{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sp:
                case True{}:
                  Laws.dedup_for_clicks(t, M.W1{}, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_clicks(t, M.W1{}, sh, True{}, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_clicks(t, M.W2{}, sh, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_clicks(t, M.W1{}, sh, sp, sr)
            case M.W2{} M.W2{}:
              match sp:
                case True{}:
                  Laws.dedup_for_clicks(t, M.W2{}, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_clicks(t, M.W2{}, sh, True{}, sr)
        case M.EResize{i, rw, finished}:
          match i finished w:
            case M.W1{} True{} M.W1{}:
              Laws.dedup_for_clicks(t, M.W1{}, sh, sp, True{})
            case M.W1{} True{} M.W2{}:
              Laws.dedup_for_clicks(t, M.W2{}, sh, sp, sr)
            case M.W2{} True{} M.W1{}:
              Laws.dedup_for_clicks(t, M.W1{}, sh, sp, sr)
            case M.W2{} True{} M.W2{}:
              Laws.dedup_for_clicks(t, M.W2{}, sh, sp, True{})
            case M.W1{} False{} M.W1{}:
              match sr:
                case True{}:
                  Laws.dedup_for_clicks(t, M.W1{}, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_clicks(t, M.W1{}, sh, sp, True{})
            case M.W1{} False{} M.W2{}:
              Laws.dedup_for_clicks(t, M.W2{}, sh, sp, sr)
            case M.W2{} False{} M.W1{}:
              Laws.dedup_for_clicks(t, M.W1{}, sh, sp, sr)
            case M.W2{} False{} M.W2{}:
              match sr:
                case True{}:
                  Laws.dedup_for_clicks(t, M.W2{}, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_clicks(t, M.W2{}, sh, sp, True{})

def Laws.dedup_for_no_hover(xs, w, sp, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_no_hover(t, w, sp, sr)
        case M.EWheel{i, d}:
          Laws.dedup_for_no_hover(t, w, sp, sr)
        case M.EOther{n}:
          Laws.dedup_for_no_hover(t, w, sp, sr)
        case M.EHover{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              Laws.dedup_for_no_hover(t, M.W1{}, sp, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_no_hover(t, M.W2{}, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_no_hover(t, M.W1{}, sp, sr)
            case M.W2{} M.W2{}:
              Laws.dedup_for_no_hover(t, M.W2{}, sp, sr)
        case M.EPointer{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sp:
                case True{}:
                  Laws.dedup_for_no_hover(t, M.W1{}, True{}, sr)
                case False{}:
                  Laws.dedup_for_no_hover(t, M.W1{}, True{}, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_no_hover(t, M.W2{}, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_no_hover(t, M.W1{}, sp, sr)
            case M.W2{} M.W2{}:
              match sp:
                case True{}:
                  Laws.dedup_for_no_hover(t, M.W2{}, True{}, sr)
                case False{}:
                  Laws.dedup_for_no_hover(t, M.W2{}, True{}, sr)
        case M.EResize{i, rw, finished}:
          match i finished w:
            case M.W1{} True{} M.W1{}:
              Laws.dedup_for_no_hover(t, M.W1{}, sp, True{})
            case M.W1{} True{} M.W2{}:
              Laws.dedup_for_no_hover(t, M.W2{}, sp, sr)
            case M.W2{} True{} M.W1{}:
              Laws.dedup_for_no_hover(t, M.W1{}, sp, sr)
            case M.W2{} True{} M.W2{}:
              Laws.dedup_for_no_hover(t, M.W2{}, sp, True{})
            case M.W1{} False{} M.W1{}:
              match sr:
                case True{}:
                  Laws.dedup_for_no_hover(t, M.W1{}, sp, True{})
                case False{}:
                  Laws.dedup_for_no_hover(t, M.W1{}, sp, True{})
            case M.W1{} False{} M.W2{}:
              Laws.dedup_for_no_hover(t, M.W2{}, sp, sr)
            case M.W2{} False{} M.W1{}:
              Laws.dedup_for_no_hover(t, M.W1{}, sp, sr)
            case M.W2{} False{} M.W2{}:
              match sr:
                case True{}:
                  Laws.dedup_for_no_hover(t, M.W2{}, sp, True{})
                case False{}:
                  Laws.dedup_for_no_hover(t, M.W2{}, sp, True{})

def Laws.dedup_for_hover_le(xs, w, sh, sp, sr):
  match xs:
    case M.VNil{}:
      Unit{}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_hover_le(t, w, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.dedup_for_hover_le(t, w, sh, sp, sr)
        case M.EOther{n}:
          Laws.dedup_for_hover_le(t, w, sh, sp, sr)
        case M.EHover{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sh:
                case True{}:
                  %Laws.dedup_for_no_hover(t, M.W1{}, sp, sr) : M.le_rel(_, 1n)
                  Unit{}
                case False{}:
                  %Laws.dedup_for_no_hover(t, M.W1{}, sp, sr) : M.le_rel(Nat.add(1n, _), 1n)
                  Unit{}
            case M.W1{} M.W2{}:
              Laws.dedup_for_hover_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_hover_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} M.W2{}:
              match sh:
                case True{}:
                  %Laws.dedup_for_no_hover(t, M.W2{}, sp, sr) : M.le_rel(_, 1n)
                  Unit{}
                case False{}:
                  %Laws.dedup_for_no_hover(t, M.W2{}, sp, sr) : M.le_rel(Nat.add(1n, _), 1n)
                  Unit{}
        case M.EPointer{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sp:
                case True{}:
                  Laws.dedup_for_hover_le(t, M.W1{}, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_hover_le(t, M.W1{}, sh, True{}, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_hover_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_hover_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} M.W2{}:
              match sp:
                case True{}:
                  Laws.dedup_for_hover_le(t, M.W2{}, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_hover_le(t, M.W2{}, sh, True{}, sr)
        case M.EResize{i, rw, finished}:
          match i finished w:
            case M.W1{} True{} M.W1{}:
              Laws.dedup_for_hover_le(t, M.W1{}, sh, sp, True{})
            case M.W1{} True{} M.W2{}:
              Laws.dedup_for_hover_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} True{} M.W1{}:
              Laws.dedup_for_hover_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} True{} M.W2{}:
              Laws.dedup_for_hover_le(t, M.W2{}, sh, sp, True{})
            case M.W1{} False{} M.W1{}:
              match sr:
                case True{}:
                  Laws.dedup_for_hover_le(t, M.W1{}, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_hover_le(t, M.W1{}, sh, sp, True{})
            case M.W1{} False{} M.W2{}:
              Laws.dedup_for_hover_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} False{} M.W1{}:
              Laws.dedup_for_hover_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} False{} M.W2{}:
              match sr:
                case True{}:
                  Laws.dedup_for_hover_le(t, M.W2{}, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_hover_le(t, M.W2{}, sh, sp, True{})

def Laws.dedup_for_hover_other_w1(xs, sh, sp, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_hover_other_w1(t, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.dedup_for_hover_other_w1(t, sh, sp, sr)
        case M.EOther{n}:
          Laws.dedup_for_hover_other_w1(t, sh, sp, sr)
        case M.EHover{i, n}:
          match i:
            case M.W1{}:
              match sh:
                case True{}:
                  Laws.dedup_for_hover_other_w1(t, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_hover_other_w1(t, True{}, sp, sr)
            case M.W2{}:
              %Laws.dedup_for_hover_other_w1(t, sh, sp, sr) : {Nat.add(1n, M.count_hover(M.W2{}, M.dedup_for(M.W1{}, t, sh, sp, sr))) == Nat.add(1n, _) : Nat}
              {==}
        case M.EPointer{i, n}:
          match i:
            case M.W1{}:
              match sp:
                case True{}:
                  Laws.dedup_for_hover_other_w1(t, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_hover_other_w1(t, sh, True{}, sr)
            case M.W2{}:
              Laws.dedup_for_hover_other_w1(t, sh, sp, sr)
        case M.EResize{i, rw, finished}:
          match i finished:
            case M.W1{} True{}:
              Laws.dedup_for_hover_other_w1(t, sh, sp, True{})
            case M.W2{} True{}:
              Laws.dedup_for_hover_other_w1(t, sh, sp, sr)
            case M.W1{} False{}:
              match sr:
                case True{}:
                  Laws.dedup_for_hover_other_w1(t, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_hover_other_w1(t, sh, sp, True{})
            case M.W2{} False{}:
              Laws.dedup_for_hover_other_w1(t, sh, sp, sr)

def Laws.dedup_for_hover_other_w2(xs, sh, sp, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_hover_other_w2(t, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.dedup_for_hover_other_w2(t, sh, sp, sr)
        case M.EOther{n}:
          Laws.dedup_for_hover_other_w2(t, sh, sp, sr)
        case M.EHover{i, n}:
          match i:
            case M.W1{}:
              %Laws.dedup_for_hover_other_w2(t, sh, sp, sr) : {Nat.add(1n, M.count_hover(M.W1{}, M.dedup_for(M.W2{}, t, sh, sp, sr))) == Nat.add(1n, _) : Nat}
              {==}
            case M.W2{}:
              match sh:
                case True{}:
                  Laws.dedup_for_hover_other_w2(t, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_hover_other_w2(t, True{}, sp, sr)
        case M.EPointer{i, n}:
          match i:
            case M.W1{}:
              Laws.dedup_for_hover_other_w2(t, sh, sp, sr)
            case M.W2{}:
              match sp:
                case True{}:
                  Laws.dedup_for_hover_other_w2(t, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_hover_other_w2(t, sh, True{}, sr)
        case M.EResize{i, rw, finished}:
          match i finished:
            case M.W1{} True{}:
              Laws.dedup_for_hover_other_w2(t, sh, sp, sr)
            case M.W2{} True{}:
              Laws.dedup_for_hover_other_w2(t, sh, sp, True{})
            case M.W1{} False{}:
              Laws.dedup_for_hover_other_w2(t, sh, sp, sr)
            case M.W2{} False{}:
              match sr:
                case True{}:
                  Laws.dedup_for_hover_other_w2(t, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_hover_other_w2(t, sh, sp, True{})

def Laws.dedup_for_no_pointer(xs, w, sh, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_no_pointer(t, w, sh, sr)
        case M.EWheel{i, d}:
          Laws.dedup_for_no_pointer(t, w, sh, sr)
        case M.EOther{n}:
          Laws.dedup_for_no_pointer(t, w, sh, sr)
        case M.EPointer{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              Laws.dedup_for_no_pointer(t, M.W1{}, sh, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_no_pointer(t, M.W2{}, sh, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_no_pointer(t, M.W1{}, sh, sr)
            case M.W2{} M.W2{}:
              Laws.dedup_for_no_pointer(t, M.W2{}, sh, sr)
        case M.EHover{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sh:
                case True{}:
                  Laws.dedup_for_no_pointer(t, M.W1{}, True{}, sr)
                case False{}:
                  Laws.dedup_for_no_pointer(t, M.W1{}, True{}, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_no_pointer(t, M.W2{}, sh, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_no_pointer(t, M.W1{}, sh, sr)
            case M.W2{} M.W2{}:
              match sh:
                case True{}:
                  Laws.dedup_for_no_pointer(t, M.W2{}, True{}, sr)
                case False{}:
                  Laws.dedup_for_no_pointer(t, M.W2{}, True{}, sr)
        case M.EResize{i, rw, finished}:
          match i finished w:
            case M.W1{} True{} M.W1{}:
              Laws.dedup_for_no_pointer(t, M.W1{}, sh, True{})
            case M.W1{} True{} M.W2{}:
              Laws.dedup_for_no_pointer(t, M.W2{}, sh, sr)
            case M.W2{} True{} M.W1{}:
              Laws.dedup_for_no_pointer(t, M.W1{}, sh, sr)
            case M.W2{} True{} M.W2{}:
              Laws.dedup_for_no_pointer(t, M.W2{}, sh, True{})
            case M.W1{} False{} M.W1{}:
              match sr:
                case True{}:
                  Laws.dedup_for_no_pointer(t, M.W1{}, sh, True{})
                case False{}:
                  Laws.dedup_for_no_pointer(t, M.W1{}, sh, True{})
            case M.W1{} False{} M.W2{}:
              Laws.dedup_for_no_pointer(t, M.W2{}, sh, sr)
            case M.W2{} False{} M.W1{}:
              Laws.dedup_for_no_pointer(t, M.W1{}, sh, sr)
            case M.W2{} False{} M.W2{}:
              match sr:
                case True{}:
                  Laws.dedup_for_no_pointer(t, M.W2{}, sh, True{})
                case False{}:
                  Laws.dedup_for_no_pointer(t, M.W2{}, sh, True{})

def Laws.dedup_for_pointer_le(xs, w, sh, sp, sr):
  match xs:
    case M.VNil{}:
      Unit{}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_pointer_le(t, w, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.dedup_for_pointer_le(t, w, sh, sp, sr)
        case M.EOther{n}:
          Laws.dedup_for_pointer_le(t, w, sh, sp, sr)
        case M.EPointer{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sp:
                case True{}:
                  %Laws.dedup_for_no_pointer(t, M.W1{}, sh, sr) : M.le_rel(_, 1n)
                  Unit{}
                case False{}:
                  %Laws.dedup_for_no_pointer(t, M.W1{}, sh, sr) : M.le_rel(Nat.add(1n, _), 1n)
                  Unit{}
            case M.W1{} M.W2{}:
              Laws.dedup_for_pointer_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_pointer_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} M.W2{}:
              match sp:
                case True{}:
                  %Laws.dedup_for_no_pointer(t, M.W2{}, sh, sr) : M.le_rel(_, 1n)
                  Unit{}
                case False{}:
                  %Laws.dedup_for_no_pointer(t, M.W2{}, sh, sr) : M.le_rel(Nat.add(1n, _), 1n)
                  Unit{}
        case M.EHover{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sh:
                case True{}:
                  Laws.dedup_for_pointer_le(t, M.W1{}, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_pointer_le(t, M.W1{}, True{}, sp, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_pointer_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_pointer_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} M.W2{}:
              match sh:
                case True{}:
                  Laws.dedup_for_pointer_le(t, M.W2{}, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_pointer_le(t, M.W2{}, True{}, sp, sr)
        case M.EResize{i, rw, finished}:
          match i finished w:
            case M.W1{} True{} M.W1{}:
              Laws.dedup_for_pointer_le(t, M.W1{}, sh, sp, True{})
            case M.W1{} True{} M.W2{}:
              Laws.dedup_for_pointer_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} True{} M.W1{}:
              Laws.dedup_for_pointer_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} True{} M.W2{}:
              Laws.dedup_for_pointer_le(t, M.W2{}, sh, sp, True{})
            case M.W1{} False{} M.W1{}:
              match sr:
                case True{}:
                  Laws.dedup_for_pointer_le(t, M.W1{}, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_pointer_le(t, M.W1{}, sh, sp, True{})
            case M.W1{} False{} M.W2{}:
              Laws.dedup_for_pointer_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} False{} M.W1{}:
              Laws.dedup_for_pointer_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} False{} M.W2{}:
              match sr:
                case True{}:
                  Laws.dedup_for_pointer_le(t, M.W2{}, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_pointer_le(t, M.W2{}, sh, sp, True{})

def Laws.dedup_for_pointer_other_w1(xs, sh, sp, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_pointer_other_w1(t, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.dedup_for_pointer_other_w1(t, sh, sp, sr)
        case M.EOther{n}:
          Laws.dedup_for_pointer_other_w1(t, sh, sp, sr)
        case M.EHover{i, n}:
          match i:
            case M.W1{}:
              match sh:
                case True{}:
                  Laws.dedup_for_pointer_other_w1(t, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_pointer_other_w1(t, True{}, sp, sr)
            case M.W2{}:
              Laws.dedup_for_pointer_other_w1(t, sh, sp, sr)
        case M.EPointer{i, n}:
          match i:
            case M.W1{}:
              match sp:
                case True{}:
                  Laws.dedup_for_pointer_other_w1(t, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_pointer_other_w1(t, sh, True{}, sr)
            case M.W2{}:
              %Laws.dedup_for_pointer_other_w1(t, sh, sp, sr) : {Nat.add(1n, M.count_pointer(M.W2{}, M.dedup_for(M.W1{}, t, sh, sp, sr))) == Nat.add(1n, _) : Nat}
              {==}
        case M.EResize{i, rw, finished}:
          match i finished:
            case M.W1{} True{}:
              Laws.dedup_for_pointer_other_w1(t, sh, sp, True{})
            case M.W2{} True{}:
              Laws.dedup_for_pointer_other_w1(t, sh, sp, sr)
            case M.W1{} False{}:
              match sr:
                case True{}:
                  Laws.dedup_for_pointer_other_w1(t, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_pointer_other_w1(t, sh, sp, True{})
            case M.W2{} False{}:
              Laws.dedup_for_pointer_other_w1(t, sh, sp, sr)

def Laws.dedup_for_pointer_other_w2(xs, sh, sp, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_pointer_other_w2(t, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.dedup_for_pointer_other_w2(t, sh, sp, sr)
        case M.EOther{n}:
          Laws.dedup_for_pointer_other_w2(t, sh, sp, sr)
        case M.EHover{i, n}:
          match i:
            case M.W1{}:
              Laws.dedup_for_pointer_other_w2(t, sh, sp, sr)
            case M.W2{}:
              match sh:
                case True{}:
                  Laws.dedup_for_pointer_other_w2(t, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_pointer_other_w2(t, True{}, sp, sr)
        case M.EPointer{i, n}:
          match i:
            case M.W1{}:
              %Laws.dedup_for_pointer_other_w2(t, sh, sp, sr) : {Nat.add(1n, M.count_pointer(M.W1{}, M.dedup_for(M.W2{}, t, sh, sp, sr))) == Nat.add(1n, _) : Nat}
              {==}
            case M.W2{}:
              match sp:
                case True{}:
                  Laws.dedup_for_pointer_other_w2(t, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_pointer_other_w2(t, sh, True{}, sr)
        case M.EResize{i, rw, finished}:
          match i finished:
            case M.W1{} True{}:
              Laws.dedup_for_pointer_other_w2(t, sh, sp, sr)
            case M.W2{} True{}:
              Laws.dedup_for_pointer_other_w2(t, sh, sp, True{})
            case M.W1{} False{}:
              Laws.dedup_for_pointer_other_w2(t, sh, sp, sr)
            case M.W2{} False{}:
              match sr:
                case True{}:
                  Laws.dedup_for_pointer_other_w2(t, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_pointer_other_w2(t, sh, sp, True{})

def Laws.dedup_for_no_inprogress(xs, w, sh, sp):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_no_inprogress(t, w, sh, sp)
        case M.EWheel{i, d}:
          Laws.dedup_for_no_inprogress(t, w, sh, sp)
        case M.EOther{n}:
          Laws.dedup_for_no_inprogress(t, w, sh, sp)
        case M.EHover{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sh:
                case True{}:
                  Laws.dedup_for_no_inprogress(t, M.W1{}, True{}, sp)
                case False{}:
                  Laws.dedup_for_no_inprogress(t, M.W1{}, True{}, sp)
            case M.W1{} M.W2{}:
              Laws.dedup_for_no_inprogress(t, M.W2{}, sh, sp)
            case M.W2{} M.W1{}:
              Laws.dedup_for_no_inprogress(t, M.W1{}, sh, sp)
            case M.W2{} M.W2{}:
              match sh:
                case True{}:
                  Laws.dedup_for_no_inprogress(t, M.W2{}, True{}, sp)
                case False{}:
                  Laws.dedup_for_no_inprogress(t, M.W2{}, True{}, sp)
        case M.EPointer{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sp:
                case True{}:
                  Laws.dedup_for_no_inprogress(t, M.W1{}, sh, True{})
                case False{}:
                  Laws.dedup_for_no_inprogress(t, M.W1{}, sh, True{})
            case M.W1{} M.W2{}:
              Laws.dedup_for_no_inprogress(t, M.W2{}, sh, sp)
            case M.W2{} M.W1{}:
              Laws.dedup_for_no_inprogress(t, M.W1{}, sh, sp)
            case M.W2{} M.W2{}:
              match sp:
                case True{}:
                  Laws.dedup_for_no_inprogress(t, M.W2{}, sh, True{})
                case False{}:
                  Laws.dedup_for_no_inprogress(t, M.W2{}, sh, True{})
        case M.EResize{i, rw, finished}:
          match i finished w:
            case M.W1{} True{} M.W1{}:
              Laws.dedup_for_no_inprogress(t, M.W1{}, sh, sp)
            case M.W1{} True{} M.W2{}:
              Laws.dedup_for_no_inprogress(t, M.W2{}, sh, sp)
            case M.W2{} True{} M.W1{}:
              Laws.dedup_for_no_inprogress(t, M.W1{}, sh, sp)
            case M.W2{} True{} M.W2{}:
              Laws.dedup_for_no_inprogress(t, M.W2{}, sh, sp)
            case M.W1{} False{} M.W1{}:
              Laws.dedup_for_no_inprogress(t, M.W1{}, sh, sp)
            case M.W1{} False{} M.W2{}:
              Laws.dedup_for_no_inprogress(t, M.W2{}, sh, sp)
            case M.W2{} False{} M.W1{}:
              Laws.dedup_for_no_inprogress(t, M.W1{}, sh, sp)
            case M.W2{} False{} M.W2{}:
              Laws.dedup_for_no_inprogress(t, M.W2{}, sh, sp)

def Laws.dedup_for_inprogress_le(xs, w, sh, sp, sr):
  match xs:
    case M.VNil{}:
      Unit{}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_inprogress_le(t, w, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.dedup_for_inprogress_le(t, w, sh, sp, sr)
        case M.EOther{n}:
          Laws.dedup_for_inprogress_le(t, w, sh, sp, sr)
        case M.EHover{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sh:
                case True{}:
                  Laws.dedup_for_inprogress_le(t, M.W1{}, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_inprogress_le(t, M.W1{}, True{}, sp, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_inprogress_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_inprogress_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} M.W2{}:
              match sh:
                case True{}:
                  Laws.dedup_for_inprogress_le(t, M.W2{}, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_inprogress_le(t, M.W2{}, True{}, sp, sr)
        case M.EPointer{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sp:
                case True{}:
                  Laws.dedup_for_inprogress_le(t, M.W1{}, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_inprogress_le(t, M.W1{}, sh, True{}, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_inprogress_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_inprogress_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} M.W2{}:
              match sp:
                case True{}:
                  Laws.dedup_for_inprogress_le(t, M.W2{}, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_inprogress_le(t, M.W2{}, sh, True{}, sr)
        case M.EResize{i, rw, finished}:
          match i finished w:
            case M.W1{} True{} M.W1{}:
              %Laws.dedup_for_no_inprogress(t, M.W1{}, sh, sp) : M.le_rel(_, 1n)
              Unit{}
            case M.W1{} True{} M.W2{}:
              Laws.dedup_for_inprogress_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} True{} M.W1{}:
              Laws.dedup_for_inprogress_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} True{} M.W2{}:
              %Laws.dedup_for_no_inprogress(t, M.W2{}, sh, sp) : M.le_rel(_, 1n)
              Unit{}
            case M.W1{} False{} M.W1{}:
              match sr:
                case True{}:
                  %Laws.dedup_for_no_inprogress(t, M.W1{}, sh, sp) : M.le_rel(_, 1n)
                  Unit{}
                case False{}:
                  %Laws.dedup_for_no_inprogress(t, M.W1{}, sh, sp) : M.le_rel(Nat.add(1n, _), 1n)
                  Unit{}
            case M.W1{} False{} M.W2{}:
              Laws.dedup_for_inprogress_le(t, M.W2{}, sh, sp, sr)
            case M.W2{} False{} M.W1{}:
              Laws.dedup_for_inprogress_le(t, M.W1{}, sh, sp, sr)
            case M.W2{} False{} M.W2{}:
              match sr:
                case True{}:
                  %Laws.dedup_for_no_inprogress(t, M.W2{}, sh, sp) : M.le_rel(_, 1n)
                  Unit{}
                case False{}:
                  %Laws.dedup_for_no_inprogress(t, M.W2{}, sh, sp) : M.le_rel(Nat.add(1n, _), 1n)
                  Unit{}

def Laws.dedup_for_inprogress_other_w1(xs, sh, sp, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_inprogress_other_w1(t, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.dedup_for_inprogress_other_w1(t, sh, sp, sr)
        case M.EOther{n}:
          Laws.dedup_for_inprogress_other_w1(t, sh, sp, sr)
        case M.EHover{i, n}:
          match i:
            case M.W1{}:
              match sh:
                case True{}:
                  Laws.dedup_for_inprogress_other_w1(t, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_inprogress_other_w1(t, True{}, sp, sr)
            case M.W2{}:
              Laws.dedup_for_inprogress_other_w1(t, sh, sp, sr)
        case M.EPointer{i, n}:
          match i:
            case M.W1{}:
              match sp:
                case True{}:
                  Laws.dedup_for_inprogress_other_w1(t, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_inprogress_other_w1(t, sh, True{}, sr)
            case M.W2{}:
              Laws.dedup_for_inprogress_other_w1(t, sh, sp, sr)
        case M.EResize{i, rw, finished}:
          match i finished:
            case M.W1{} True{}:
              Laws.dedup_for_inprogress_other_w1(t, sh, sp, True{})
            case M.W2{} True{}:
              Laws.dedup_for_inprogress_other_w1(t, sh, sp, sr)
            case M.W1{} False{}:
              match sr:
                case True{}:
                  Laws.dedup_for_inprogress_other_w1(t, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_inprogress_other_w1(t, sh, sp, True{})
            case M.W2{} False{}:
              %Laws.dedup_for_inprogress_other_w1(t, sh, sp, sr) : {Nat.add(1n, M.count_inprogress(M.W2{}, M.dedup_for(M.W1{}, t, sh, sp, sr))) == Nat.add(1n, _) : Nat}
              {==}

def Laws.dedup_for_inprogress_other_w2(xs, sh, sp, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_inprogress_other_w2(t, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.dedup_for_inprogress_other_w2(t, sh, sp, sr)
        case M.EOther{n}:
          Laws.dedup_for_inprogress_other_w2(t, sh, sp, sr)
        case M.EHover{i, n}:
          match i:
            case M.W1{}:
              Laws.dedup_for_inprogress_other_w2(t, sh, sp, sr)
            case M.W2{}:
              match sh:
                case True{}:
                  Laws.dedup_for_inprogress_other_w2(t, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_inprogress_other_w2(t, True{}, sp, sr)
        case M.EPointer{i, n}:
          match i:
            case M.W1{}:
              Laws.dedup_for_inprogress_other_w2(t, sh, sp, sr)
            case M.W2{}:
              match sp:
                case True{}:
                  Laws.dedup_for_inprogress_other_w2(t, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_inprogress_other_w2(t, sh, True{}, sr)
        case M.EResize{i, rw, finished}:
          match i finished:
            case M.W1{} True{}:
              Laws.dedup_for_inprogress_other_w2(t, sh, sp, sr)
            case M.W2{} True{}:
              Laws.dedup_for_inprogress_other_w2(t, sh, sp, True{})
            case M.W1{} False{}:
              %Laws.dedup_for_inprogress_other_w2(t, sh, sp, sr) : {Nat.add(1n, M.count_inprogress(M.W1{}, M.dedup_for(M.W2{}, t, sh, sp, sr))) == Nat.add(1n, _) : Nat}
              {==}
            case M.W2{} False{}:
              match sr:
                case True{}:
                  Laws.dedup_for_inprogress_other_w2(t, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_inprogress_other_w2(t, sh, sp, True{})

def Laws.dedup_for_finished(xs, wd, wo, sh, sp, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.dedup_for_finished(t, wd, wo, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.dedup_for_finished(t, wd, wo, sh, sp, sr)
        case M.EOther{n}:
          Laws.dedup_for_finished(t, wd, wo, sh, sp, sr)
        case M.EHover{i, n}:
          match i wd:
            case M.W1{} M.W1{}:
              match sh:
                case True{}:
                  Laws.dedup_for_finished(t, M.W1{}, wo, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_finished(t, M.W1{}, wo, True{}, sp, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_finished(t, M.W2{}, wo, sh, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_finished(t, M.W1{}, wo, sh, sp, sr)
            case M.W2{} M.W2{}:
              match sh:
                case True{}:
                  Laws.dedup_for_finished(t, M.W2{}, wo, True{}, sp, sr)
                case False{}:
                  Laws.dedup_for_finished(t, M.W2{}, wo, True{}, sp, sr)
        case M.EPointer{i, n}:
          match i wd:
            case M.W1{} M.W1{}:
              match sp:
                case True{}:
                  Laws.dedup_for_finished(t, M.W1{}, wo, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_finished(t, M.W1{}, wo, sh, True{}, sr)
            case M.W1{} M.W2{}:
              Laws.dedup_for_finished(t, M.W2{}, wo, sh, sp, sr)
            case M.W2{} M.W1{}:
              Laws.dedup_for_finished(t, M.W1{}, wo, sh, sp, sr)
            case M.W2{} M.W2{}:
              match sp:
                case True{}:
                  Laws.dedup_for_finished(t, M.W2{}, wo, sh, True{}, sr)
                case False{}:
                  Laws.dedup_for_finished(t, M.W2{}, wo, sh, True{}, sr)
        case M.EResize{i, rw, finished}:
          match i finished wd:
            case M.W1{} True{} M.W1{}:
              match wo:
                case M.W1{}:
                  %Laws.dedup_for_finished(t, M.W1{}, M.W1{}, sh, sp, True{}) : {Nat.add(1n, M.count_finished(M.W1{}, M.dedup_for(M.W1{}, t, sh, sp, True{}))) == Nat.add(1n, _) : Nat}
                  {==}
                case M.W2{}:
                  Laws.dedup_for_finished(t, M.W1{}, M.W2{}, sh, sp, True{})
            case M.W1{} True{} M.W2{}:
              match wo:
                case M.W1{}:
                  %Laws.dedup_for_finished(t, M.W2{}, M.W1{}, sh, sp, sr) : {Nat.add(1n, M.count_finished(M.W1{}, M.dedup_for(M.W2{}, t, sh, sp, sr))) == Nat.add(1n, _) : Nat}
                  {==}
                case M.W2{}:
                  Laws.dedup_for_finished(t, M.W2{}, M.W2{}, sh, sp, sr)
            case M.W2{} True{} M.W1{}:
              match wo:
                case M.W1{}:
                  Laws.dedup_for_finished(t, M.W1{}, M.W1{}, sh, sp, sr)
                case M.W2{}:
                  %Laws.dedup_for_finished(t, M.W1{}, M.W2{}, sh, sp, sr) : {Nat.add(1n, M.count_finished(M.W2{}, M.dedup_for(M.W1{}, t, sh, sp, sr))) == Nat.add(1n, _) : Nat}
                  {==}
            case M.W2{} True{} M.W2{}:
              match wo:
                case M.W1{}:
                  Laws.dedup_for_finished(t, M.W2{}, M.W1{}, sh, sp, True{})
                case M.W2{}:
                  %Laws.dedup_for_finished(t, M.W2{}, M.W2{}, sh, sp, True{}) : {Nat.add(1n, M.count_finished(M.W2{}, M.dedup_for(M.W2{}, t, sh, sp, True{}))) == Nat.add(1n, _) : Nat}
                  {==}
            case M.W1{} False{} M.W1{}:
              match sr:
                case True{}:
                  Laws.dedup_for_finished(t, M.W1{}, wo, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_finished(t, M.W1{}, wo, sh, sp, True{})
            case M.W1{} False{} M.W2{}:
              Laws.dedup_for_finished(t, M.W2{}, wo, sh, sp, sr)
            case M.W2{} False{} M.W1{}:
              Laws.dedup_for_finished(t, M.W1{}, wo, sh, sp, sr)
            case M.W2{} False{} M.W2{}:
              match sr:
                case True{}:
                  Laws.dedup_for_finished(t, M.W2{}, wo, sh, sp, True{})
                case False{}:
                  Laws.dedup_for_finished(t, M.W2{}, wo, sh, sp, True{})

def Laws.dedup_for_wheel_segments(xs, wd, wo, sh, sp, sr, acc):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          match i wo:
            case M.W1{} M.W1{}:
              %Laws.dedup_for_wheel_segments(t, wd, M.W1{}, sh, sp, sr, 0n) : {acc <> M.wheel_segments_acc(M.dedup_for(wd, t, sh, sp, sr), M.W1{}, 0n) == acc <> _ : List<Nat>}
              {==}
            case M.W1{} M.W2{}:
              Laws.dedup_for_wheel_segments(t, wd, M.W2{}, sh, sp, sr, acc)
            case M.W2{} M.W1{}:
              Laws.dedup_for_wheel_segments(t, wd, M.W1{}, sh, sp, sr, acc)
            case M.W2{} M.W2{}:
              %Laws.dedup_for_wheel_segments(t, wd, M.W2{}, sh, sp, sr, 0n) : {acc <> M.wheel_segments_acc(M.dedup_for(wd, t, sh, sp, sr), M.W2{}, 0n) == acc <> _ : List<Nat>}
              {==}
        case M.EWheel{i, d}:
          Laws.dedup_for_wheel_segments(t, wd, wo, sh, sp, sr, M.add_if(M.wid_eq(i, wo), acc, d))
        case M.EOther{n}:
          Laws.dedup_for_wheel_segments(t, wd, wo, sh, sp, sr, acc)
        case M.EHover{i, n}:
          match i wd:
            case M.W1{} M.W1{}:
              match sh:
                case True{}:
                  Laws.dedup_for_wheel_segments(t, M.W1{}, wo, True{}, sp, sr, acc)
                case False{}:
                  Laws.dedup_for_wheel_segments(t, M.W1{}, wo, True{}, sp, sr, acc)
            case M.W1{} M.W2{}:
              Laws.dedup_for_wheel_segments(t, M.W2{}, wo, sh, sp, sr, acc)
            case M.W2{} M.W1{}:
              Laws.dedup_for_wheel_segments(t, M.W1{}, wo, sh, sp, sr, acc)
            case M.W2{} M.W2{}:
              match sh:
                case True{}:
                  Laws.dedup_for_wheel_segments(t, M.W2{}, wo, True{}, sp, sr, acc)
                case False{}:
                  Laws.dedup_for_wheel_segments(t, M.W2{}, wo, True{}, sp, sr, acc)
        case M.EPointer{i, n}:
          match i wd:
            case M.W1{} M.W1{}:
              match sp:
                case True{}:
                  Laws.dedup_for_wheel_segments(t, M.W1{}, wo, sh, True{}, sr, acc)
                case False{}:
                  Laws.dedup_for_wheel_segments(t, M.W1{}, wo, sh, True{}, sr, acc)
            case M.W1{} M.W2{}:
              Laws.dedup_for_wheel_segments(t, M.W2{}, wo, sh, sp, sr, acc)
            case M.W2{} M.W1{}:
              Laws.dedup_for_wheel_segments(t, M.W1{}, wo, sh, sp, sr, acc)
            case M.W2{} M.W2{}:
              match sp:
                case True{}:
                  Laws.dedup_for_wheel_segments(t, M.W2{}, wo, sh, True{}, sr, acc)
                case False{}:
                  Laws.dedup_for_wheel_segments(t, M.W2{}, wo, sh, True{}, sr, acc)
        case M.EResize{i, rw, finished}:
          match i finished wd:
            case M.W1{} True{} M.W1{}:
              Laws.dedup_for_wheel_segments(t, M.W1{}, wo, sh, sp, True{}, acc)
            case M.W1{} True{} M.W2{}:
              Laws.dedup_for_wheel_segments(t, M.W2{}, wo, sh, sp, sr, acc)
            case M.W2{} True{} M.W1{}:
              Laws.dedup_for_wheel_segments(t, M.W1{}, wo, sh, sp, sr, acc)
            case M.W2{} True{} M.W2{}:
              Laws.dedup_for_wheel_segments(t, M.W2{}, wo, sh, sp, True{}, acc)
            case M.W1{} False{} M.W1{}:
              match sr:
                case True{}:
                  Laws.dedup_for_wheel_segments(t, M.W1{}, wo, sh, sp, True{}, acc)
                case False{}:
                  Laws.dedup_for_wheel_segments(t, M.W1{}, wo, sh, sp, True{}, acc)
            case M.W1{} False{} M.W2{}:
              Laws.dedup_for_wheel_segments(t, M.W2{}, wo, sh, sp, sr, acc)
            case M.W2{} False{} M.W1{}:
              Laws.dedup_for_wheel_segments(t, M.W1{}, wo, sh, sp, sr, acc)
            case M.W2{} False{} M.W2{}:
              match sr:
                case True{}:
                  Laws.dedup_for_wheel_segments(t, M.W2{}, wo, sh, sp, True{}, acc)
                case False{}:
                  Laws.dedup_for_wheel_segments(t, M.W2{}, wo, sh, sp, True{}, acc)

# ----- Pass 2: mw2 / merge_wheels & commutation ----------------------------

def Laws.dedup_for_mw2_commute(xs, w, sh, sp, sr, a1, a2):
  match xs:
    case M.VNil{}:
      match a1 a2:
        case M.ANone{} M.ANone{}:
          {==}
        case M.ANone{} M.ASome{d2}:
          {==}
        case M.ASome{d1} M.ANone{}:
          {==}
        case M.ASome{d1} M.ASome{d2}:
          {==}
    case M.VCons{h, +t}:
      match h:
        case M.EWheel{i, d}:
          match i:
            case M.W1{}:
              Laws.dedup_for_mw2_commute(t, w, sh, sp, sr, M.acc_add(a1, d), a2)
            case M.W2{}:
              Laws.dedup_for_mw2_commute(t, w, sh, sp, sr, a1, M.acc_add(a2, d))
        case M.EClick{i, n}:
          match i:
            case M.W1{}:
              match a1:
                case M.ANone{}:
                  %Laws.dedup_for_mw2_commute(t, w, sh, sp, sr, M.ANone{}, a2) : {M.VCons{M.EClick{M.W1{}, n}, M.dedup_for(w, M.mw2(t, M.ANone{}, a2), sh, sp, sr)} == M.VCons{M.EClick{M.W1{}, n}, _} : M.EvList}
                  {==}
                case M.ASome{d1}:
                  %Laws.dedup_for_mw2_commute(t, w, sh, sp, sr, M.ANone{}, a2) : {M.VCons{M.EWheel{M.W1{}, d1}, M.VCons{M.EClick{M.W1{}, n}, M.dedup_for(w, M.mw2(t, M.ANone{}, a2), sh, sp, sr)}} == M.VCons{M.EWheel{M.W1{}, d1}, M.VCons{M.EClick{M.W1{}, n}, _}} : M.EvList}
                  {==}
            case M.W2{}:
              match a2:
                case M.ANone{}:
                  %Laws.dedup_for_mw2_commute(t, w, sh, sp, sr, a1, M.ANone{}) : {M.VCons{M.EClick{M.W2{}, n}, M.dedup_for(w, M.mw2(t, a1, M.ANone{}), sh, sp, sr)} == M.VCons{M.EClick{M.W2{}, n}, _} : M.EvList}
                  {==}
                case M.ASome{d2}:
                  %Laws.dedup_for_mw2_commute(t, w, sh, sp, sr, a1, M.ANone{}) : {M.VCons{M.EWheel{M.W2{}, d2}, M.VCons{M.EClick{M.W2{}, n}, M.dedup_for(w, M.mw2(t, a1, M.ANone{}), sh, sp, sr)}} == M.VCons{M.EWheel{M.W2{}, d2}, M.VCons{M.EClick{M.W2{}, n}, _}} : M.EvList}
                  {==}
        case M.EOther{n}:
          %Laws.dedup_for_mw2_commute(t, w, sh, sp, sr, a1, a2) : {M.VCons{M.EOther{n}, M.dedup_for(w, M.mw2(t, a1, a2), sh, sp, sr)} == M.VCons{M.EOther{n}, _} : M.EvList}
          {==}
        case M.EHover{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sh:
                case True{}:
                  Laws.dedup_for_mw2_commute(t, M.W1{}, True{}, sp, sr, a1, a2)
                case False{}:
                  %Laws.dedup_for_mw2_commute(t, M.W1{}, True{}, sp, sr, a1, a2) : {M.VCons{M.EHover{M.W1{}, n}, M.dedup_for(M.W1{}, M.mw2(t, a1, a2), True{}, sp, sr)} == M.VCons{M.EHover{M.W1{}, n}, _} : M.EvList}
                  {==}
            case M.W1{} M.W2{}:
              %Laws.dedup_for_mw2_commute(t, M.W2{}, sh, sp, sr, a1, a2) : {M.VCons{M.EHover{M.W1{}, n}, M.dedup_for(M.W2{}, M.mw2(t, a1, a2), sh, sp, sr)} == M.VCons{M.EHover{M.W1{}, n}, _} : M.EvList}
              {==}
            case M.W2{} M.W1{}:
              %Laws.dedup_for_mw2_commute(t, M.W1{}, sh, sp, sr, a1, a2) : {M.VCons{M.EHover{M.W2{}, n}, M.dedup_for(M.W1{}, M.mw2(t, a1, a2), sh, sp, sr)} == M.VCons{M.EHover{M.W2{}, n}, _} : M.EvList}
              {==}
            case M.W2{} M.W2{}:
              match sh:
                case True{}:
                  Laws.dedup_for_mw2_commute(t, M.W2{}, True{}, sp, sr, a1, a2)
                case False{}:
                  %Laws.dedup_for_mw2_commute(t, M.W2{}, True{}, sp, sr, a1, a2) : {M.VCons{M.EHover{M.W2{}, n}, M.dedup_for(M.W2{}, M.mw2(t, a1, a2), True{}, sp, sr)} == M.VCons{M.EHover{M.W2{}, n}, _} : M.EvList}
                  {==}
        case M.EPointer{i, n}:
          match i w:
            case M.W1{} M.W1{}:
              match sp:
                case True{}:
                  Laws.dedup_for_mw2_commute(t, M.W1{}, sh, True{}, sr, a1, a2)
                case False{}:
                  %Laws.dedup_for_mw2_commute(t, M.W1{}, sh, True{}, sr, a1, a2) : {M.VCons{M.EPointer{M.W1{}, n}, M.dedup_for(M.W1{}, M.mw2(t, a1, a2), sh, True{}, sr)} == M.VCons{M.EPointer{M.W1{}, n}, _} : M.EvList}
                  {==}
            case M.W1{} M.W2{}:
              %Laws.dedup_for_mw2_commute(t, M.W2{}, sh, sp, sr, a1, a2) : {M.VCons{M.EPointer{M.W1{}, n}, M.dedup_for(M.W2{}, M.mw2(t, a1, a2), sh, sp, sr)} == M.VCons{M.EPointer{M.W1{}, n}, _} : M.EvList}
              {==}
            case M.W2{} M.W1{}:
              %Laws.dedup_for_mw2_commute(t, M.W1{}, sh, sp, sr, a1, a2) : {M.VCons{M.EPointer{M.W2{}, n}, M.dedup_for(M.W1{}, M.mw2(t, a1, a2), sh, sp, sr)} == M.VCons{M.EPointer{M.W2{}, n}, _} : M.EvList}
              {==}
            case M.W2{} M.W2{}:
              match sp:
                case True{}:
                  Laws.dedup_for_mw2_commute(t, M.W2{}, sh, True{}, sr, a1, a2)
                case False{}:
                  %Laws.dedup_for_mw2_commute(t, M.W2{}, sh, True{}, sr, a1, a2) : {M.VCons{M.EPointer{M.W2{}, n}, M.dedup_for(M.W2{}, M.mw2(t, a1, a2), sh, True{}, sr)} == M.VCons{M.EPointer{M.W2{}, n}, _} : M.EvList}
                  {==}
        case M.EResize{i, rw, finished}:
          match i finished w:
            case M.W1{} True{} M.W1{}:
              %Laws.dedup_for_mw2_commute(t, M.W1{}, sh, sp, True{}, a1, a2) : {M.VCons{M.EResize{M.W1{}, rw, True{}}, M.dedup_for(M.W1{}, M.mw2(t, a1, a2), sh, sp, True{})} == M.VCons{M.EResize{M.W1{}, rw, True{}}, _} : M.EvList}
              {==}
            case M.W1{} True{} M.W2{}:
              %Laws.dedup_for_mw2_commute(t, M.W2{}, sh, sp, sr, a1, a2) : {M.VCons{M.EResize{M.W1{}, rw, True{}}, M.dedup_for(M.W2{}, M.mw2(t, a1, a2), sh, sp, sr)} == M.VCons{M.EResize{M.W1{}, rw, True{}}, _} : M.EvList}
              {==}
            case M.W2{} True{} M.W1{}:
              %Laws.dedup_for_mw2_commute(t, M.W1{}, sh, sp, sr, a1, a2) : {M.VCons{M.EResize{M.W2{}, rw, True{}}, M.dedup_for(M.W1{}, M.mw2(t, a1, a2), sh, sp, sr)} == M.VCons{M.EResize{M.W2{}, rw, True{}}, _} : M.EvList}
              {==}
            case M.W2{} True{} M.W2{}:
              %Laws.dedup_for_mw2_commute(t, M.W2{}, sh, sp, True{}, a1, a2) : {M.VCons{M.EResize{M.W2{}, rw, True{}}, M.dedup_for(M.W2{}, M.mw2(t, a1, a2), sh, sp, True{})} == M.VCons{M.EResize{M.W2{}, rw, True{}}, _} : M.EvList}
              {==}
            case M.W1{} False{} M.W1{}:
              match sr:
                case True{}:
                  Laws.dedup_for_mw2_commute(t, M.W1{}, sh, sp, True{}, a1, a2)
                case False{}:
                  %Laws.dedup_for_mw2_commute(t, M.W1{}, sh, sp, True{}, a1, a2) : {M.VCons{M.EResize{M.W1{}, rw, False{}}, M.dedup_for(M.W1{}, M.mw2(t, a1, a2), sh, sp, True{})} == M.VCons{M.EResize{M.W1{}, rw, False{}}, _} : M.EvList}
                  {==}
            case M.W1{} False{} M.W2{}:
              %Laws.dedup_for_mw2_commute(t, M.W2{}, sh, sp, sr, a1, a2) : {M.VCons{M.EResize{M.W1{}, rw, False{}}, M.dedup_for(M.W2{}, M.mw2(t, a1, a2), sh, sp, sr)} == M.VCons{M.EResize{M.W1{}, rw, False{}}, _} : M.EvList}
              {==}
            case M.W2{} False{} M.W1{}:
              %Laws.dedup_for_mw2_commute(t, M.W1{}, sh, sp, sr, a1, a2) : {M.VCons{M.EResize{M.W2{}, rw, False{}}, M.dedup_for(M.W1{}, M.mw2(t, a1, a2), sh, sp, sr)} == M.VCons{M.EResize{M.W2{}, rw, False{}}, _} : M.EvList}
              {==}
            case M.W2{} False{} M.W2{}:
              match sr:
                case True{}:
                  Laws.dedup_for_mw2_commute(t, M.W2{}, sh, sp, True{}, a1, a2)
                case False{}:
                  %Laws.dedup_for_mw2_commute(t, M.W2{}, sh, sp, True{}, a1, a2) : {M.VCons{M.EResize{M.W2{}, rw, False{}}, M.dedup_for(M.W2{}, M.mw2(t, a1, a2), sh, sp, True{})} == M.VCons{M.EResize{M.W2{}, rw, False{}}, _} : M.EvList}
                  {==}

def Laws.mw2_compose(xs, a1, a2, b1, b2):
  match xs:
    case M.VNil{}:
      match a1 a2:
        case M.ANone{} M.ANone{}:
          %Equal.sym(M.WAcc, M.acc_combine(b1, M.ANone{}), b1, Laws.acc_combine_none(b1)) : {M.flush_end(b1, b2) == M.flush_end(_, M.acc_combine(b2, M.ANone{})) : M.EvList}
          %Equal.sym(M.WAcc, M.acc_combine(b2, M.ANone{}), b2, Laws.acc_combine_none(b2)) : {M.flush_end(b1, b2) == M.flush_end(b1, _) : M.EvList}
          {==}
        case M.ANone{} M.ASome{d2}:
          match b1 b2:
            case M.ANone{} M.ANone{}:
              {==}
            case M.ANone{} M.ASome{bd2}:
              {==}
            case M.ASome{bd1} M.ANone{}:
              {==}
            case M.ASome{bd1} M.ASome{bd2}:
              {==}
        case M.ASome{d1} M.ANone{}:
          match b1 b2:
            case M.ANone{} M.ANone{}:
              {==}
            case M.ANone{} M.ASome{bd2}:
              {==}
            case M.ASome{bd1} M.ANone{}:
              {==}
            case M.ASome{bd1} M.ASome{bd2}:
              {==}
        case M.ASome{d1} M.ASome{d2}:
          match b1 b2:
            case M.ANone{} M.ANone{}:
              {==}
            case M.ANone{} M.ASome{bd2}:
              {==}
            case M.ASome{bd1} M.ANone{}:
              {==}
            case M.ASome{bd1} M.ASome{bd2}:
              {==}
    case M.VCons{h, +t}:
      match h:
        case M.EWheel{i, +d}:
          match i:
            case M.W1{}:
              %Laws.acc_combine_add(b1, a1, d) : {M.mw2(M.mw2(t, M.acc_add(a1, d), a2), b1, b2) == M.mw2(t, _, M.acc_combine(b2, a2)) : M.EvList}
              Laws.mw2_compose(t, M.acc_add(a1, d), a2, b1, b2)
            case M.W2{}:
              %Laws.acc_combine_add(b2, a2, d) : {M.mw2(M.mw2(t, a1, M.acc_add(a2, d)), b1, b2) == M.mw2(t, M.acc_combine(b1, a1), _) : M.EvList}
              Laws.mw2_compose(t, a1, M.acc_add(a2, d), b1, b2)
        case M.EClick{i, +n}:
          match i:
            case M.W1{}:
              match a1:
                case M.ANone{}:
                  %Equal.sym(M.WAcc, M.acc_combine(b1, M.ANone{}), b1, Laws.acc_combine_none(b1)) : {M.emit_wheel(M.W1{}, b1, M.VCons{M.EClick{M.W1{}, n}, M.mw2(M.mw2(t, M.ANone{}, a2), M.ANone{}, b2)}) == M.emit_wheel(M.W1{}, _, M.VCons{M.EClick{M.W1{}, n}, M.mw2(t, M.ANone{}, M.acc_combine(b2, a2))}) : M.EvList}
                  %Laws.mw2_compose(t, M.ANone{}, a2, M.ANone{}, b2) : {M.emit_wheel(M.W1{}, b1, M.VCons{M.EClick{M.W1{}, n}, M.mw2(M.mw2(t, M.ANone{}, a2), M.ANone{}, b2)}) == M.emit_wheel(M.W1{}, b1, M.VCons{M.EClick{M.W1{}, n}, _}) : M.EvList}
                  {==}
                case M.ASome{+d1}:
                  match b1:
                    case M.ANone{}:
                      %Laws.mw2_compose(t, M.ANone{}, a2, M.ANone{}, b2) : {M.VCons{M.EWheel{M.W1{}, d1}, M.VCons{M.EClick{M.W1{}, n}, M.mw2(M.mw2(t, M.ANone{}, a2), M.ANone{}, b2)}} == M.VCons{M.EWheel{M.W1{}, d1}, M.VCons{M.EClick{M.W1{}, n}, _}} : M.EvList}
                      {==}
                    case M.ASome{+bd1}:
                      %Laws.mw2_compose(t, M.ANone{}, a2, M.ANone{}, b2) : {M.VCons{M.EWheel{M.W1{}, M.sum_add(bd1, d1)}, M.VCons{M.EClick{M.W1{}, n}, M.mw2(M.mw2(t, M.ANone{}, a2), M.ANone{}, b2)}} == M.VCons{M.EWheel{M.W1{}, M.sum_add(bd1, d1)}, M.VCons{M.EClick{M.W1{}, n}, _}} : M.EvList}
                      {==}
            case M.W2{}:
              match a2:
                case M.ANone{}:
                  %Equal.sym(M.WAcc, M.acc_combine(b2, M.ANone{}), b2, Laws.acc_combine_none(b2)) : {M.emit_wheel(M.W2{}, b2, M.VCons{M.EClick{M.W2{}, n}, M.mw2(M.mw2(t, a1, M.ANone{}), b1, M.ANone{})}) == M.emit_wheel(M.W2{}, _, M.VCons{M.EClick{M.W2{}, n}, M.mw2(t, M.acc_combine(b1, a1), M.ANone{})}) : M.EvList}
                  %Laws.mw2_compose(t, a1, M.ANone{}, b1, M.ANone{}) : {M.emit_wheel(M.W2{}, b2, M.VCons{M.EClick{M.W2{}, n}, M.mw2(M.mw2(t, a1, M.ANone{}), b1, M.ANone{})}) == M.emit_wheel(M.W2{}, b2, M.VCons{M.EClick{M.W2{}, n}, _}) : M.EvList}
                  {==}
                case M.ASome{+d2}:
                  match b2:
                    case M.ANone{}:
                      %Laws.mw2_compose(t, a1, M.ANone{}, b1, M.ANone{}) : {M.VCons{M.EWheel{M.W2{}, d2}, M.VCons{M.EClick{M.W2{}, n}, M.mw2(M.mw2(t, a1, M.ANone{}), b1, M.ANone{})}} == M.VCons{M.EWheel{M.W2{}, d2}, M.VCons{M.EClick{M.W2{}, n}, _}} : M.EvList}
                      {==}
                    case M.ASome{+bd2}:
                      %Laws.mw2_compose(t, a1, M.ANone{}, b1, M.ANone{}) : {M.VCons{M.EWheel{M.W2{}, M.sum_add(bd2, d2)}, M.VCons{M.EClick{M.W2{}, n}, M.mw2(M.mw2(t, a1, M.ANone{}), b1, M.ANone{})}} == M.VCons{M.EWheel{M.W2{}, M.sum_add(bd2, d2)}, M.VCons{M.EClick{M.W2{}, n}, _}} : M.EvList}
                      {==}
        case M.EHover{i, n}:
          %Laws.mw2_compose(t, a1, a2, b1, b2) : {M.VCons{M.EHover{i, n}, M.mw2(M.mw2(t, a1, a2), b1, b2)} == M.VCons{M.EHover{i, n}, _} : M.EvList}
          {==}
        case M.EPointer{i, n}:
          %Laws.mw2_compose(t, a1, a2, b1, b2) : {M.VCons{M.EPointer{i, n}, M.mw2(M.mw2(t, a1, a2), b1, b2)} == M.VCons{M.EPointer{i, n}, _} : M.EvList}
          {==}
        case M.EResize{i, rw, finished}:
          %Laws.mw2_compose(t, a1, a2, b1, b2) : {M.VCons{M.EResize{i, rw, finished}, M.mw2(M.mw2(t, a1, a2), b1, b2)} == M.VCons{M.EResize{i, rw, finished}, _} : M.EvList}
          {==}
        case M.EOther{n}:
          %Laws.mw2_compose(t, a1, a2, b1, b2) : {M.VCons{M.EOther{n}, M.mw2(M.mw2(t, a1, a2), b1, b2)} == M.VCons{M.EOther{n}, _} : M.EvList}
          {==}

def Laws.mw2_len_le(xs, a1, a2):
  match xs:
    case M.VNil{}:
      match a1 a2:
        case M.ANone{} M.ANone{}:
          Unit{}
        case M.ANone{} M.ASome{d2}:
          Unit{}
        case M.ASome{d1} M.ANone{}:
          Unit{}
        case M.ASome{d1} M.ASome{d2}:
          Unit{}
    case M.VCons{h, +t}:
      match h:
        case M.EWheel{i, +d}:
          match i:
            case M.W1{}:
              match a1 a2:
                case M.ANone{} M.ANone{}:
                  Laws.mw2_len_le(t, M.ASome{d}, M.ANone{})
                case M.ANone{} M.ASome{d2}:
                  Laws.mw2_len_le(t, M.ASome{d}, M.ASome{d2})
                case M.ASome{+d1} M.ANone{}:
                  Laws.le_succ(M.ev_len(M.mw2(t, M.ASome{M.sum_add(d1, d)}, M.ANone{})), Nat.add(1n, M.ev_len(t)), Laws.mw2_len_le(t, M.ASome{M.sum_add(d1, d)}, M.ANone{}))
                case M.ASome{+d1} M.ASome{+d2}:
                  Laws.le_succ(M.ev_len(M.mw2(t, M.ASome{M.sum_add(d1, d)}, M.ASome{d2})), Nat.add(1n, Nat.add(1n, M.ev_len(t))), Laws.mw2_len_le(t, M.ASome{M.sum_add(d1, d)}, M.ASome{d2}))
            case M.W2{}:
              match a1 a2:
                case M.ANone{} M.ANone{}:
                  Laws.mw2_len_le(t, M.ANone{}, M.ASome{d})
                case M.ANone{} M.ASome{+d2}:
                  Laws.le_succ(M.ev_len(M.mw2(t, M.ANone{}, M.ASome{M.sum_add(d2, d)})), Nat.add(1n, M.ev_len(t)), Laws.mw2_len_le(t, M.ANone{}, M.ASome{M.sum_add(d2, d)}))
                case M.ASome{d1} M.ANone{}:
                  Laws.mw2_len_le(t, M.ASome{d1}, M.ASome{d})
                case M.ASome{+d1} M.ASome{+d2}:
                  Laws.le_succ(M.ev_len(M.mw2(t, M.ASome{d1}, M.ASome{M.sum_add(d2, d)})), Nat.add(1n, Nat.add(1n, M.ev_len(t))), Laws.mw2_len_le(t, M.ASome{d1}, M.ASome{M.sum_add(d2, d)}))
        case M.EClick{i, n}:
          match i:
            case M.W1{}:
              match a1 a2:
                case M.ANone{} M.ANone{}:
                  Laws.mw2_len_le(t, M.ANone{}, M.ANone{})
                case M.ANone{} M.ASome{d2}:
                  Laws.mw2_len_le(t, M.ANone{}, M.ASome{d2})
                case M.ASome{d1} M.ANone{}:
                  Laws.mw2_len_le(t, M.ANone{}, M.ANone{})
                case M.ASome{d1} M.ASome{d2}:
                  Laws.mw2_len_le(t, M.ANone{}, M.ASome{d2})
            case M.W2{}:
              match a1 a2:
                case M.ANone{} M.ANone{}:
                  Laws.mw2_len_le(t, M.ANone{}, M.ANone{})
                case M.ANone{} M.ASome{d2}:
                  Laws.mw2_len_le(t, M.ANone{}, M.ANone{})
                case M.ASome{d1} M.ANone{}:
                  Laws.mw2_len_le(t, M.ASome{d1}, M.ANone{})
                case M.ASome{d1} M.ASome{d2}:
                  Laws.mw2_len_le(t, M.ASome{d1}, M.ANone{})
        case M.EHover{i, n}:
          match a1 a2:
            case M.ANone{} M.ANone{}:
              Laws.mw2_len_le(t, M.ANone{}, M.ANone{})
            case M.ANone{} M.ASome{d2}:
              Laws.mw2_len_le(t, M.ANone{}, M.ASome{d2})
            case M.ASome{d1} M.ANone{}:
              Laws.mw2_len_le(t, M.ASome{d1}, M.ANone{})
            case M.ASome{d1} M.ASome{d2}:
              Laws.mw2_len_le(t, M.ASome{d1}, M.ASome{d2})
        case M.EPointer{i, n}:
          match a1 a2:
            case M.ANone{} M.ANone{}:
              Laws.mw2_len_le(t, M.ANone{}, M.ANone{})
            case M.ANone{} M.ASome{d2}:
              Laws.mw2_len_le(t, M.ANone{}, M.ASome{d2})
            case M.ASome{d1} M.ANone{}:
              Laws.mw2_len_le(t, M.ASome{d1}, M.ANone{})
            case M.ASome{d1} M.ASome{d2}:
              Laws.mw2_len_le(t, M.ASome{d1}, M.ASome{d2})
        case M.EResize{i, rw, finished}:
          match a1 a2:
            case M.ANone{} M.ANone{}:
              Laws.mw2_len_le(t, M.ANone{}, M.ANone{})
            case M.ANone{} M.ASome{d2}:
              Laws.mw2_len_le(t, M.ANone{}, M.ASome{d2})
            case M.ASome{d1} M.ANone{}:
              Laws.mw2_len_le(t, M.ASome{d1}, M.ANone{})
            case M.ASome{d1} M.ASome{d2}:
              Laws.mw2_len_le(t, M.ASome{d1}, M.ASome{d2})
        case M.EOther{n}:
          match a1 a2:
            case M.ANone{} M.ANone{}:
              Laws.mw2_len_le(t, M.ANone{}, M.ANone{})
            case M.ANone{} M.ASome{d2}:
              Laws.mw2_len_le(t, M.ANone{}, M.ASome{d2})
            case M.ASome{d1} M.ANone{}:
              Laws.mw2_len_le(t, M.ASome{d1}, M.ANone{})
            case M.ASome{d1} M.ASome{d2}:
              Laws.mw2_len_le(t, M.ASome{d1}, M.ASome{d2})

def Laws.mw2_clicks(xs, a1, a2):
  match xs:
    case M.VNil{}:
      match a1 a2:
        case M.ANone{} M.ANone{}:
          {==}
        case M.ANone{} M.ASome{d2}:
          {==}
        case M.ASome{d1} M.ANone{}:
          {==}
        case M.ASome{d1} M.ASome{d2}:
          {==}
    case M.VCons{h, +t}:
      match h:
        case M.EWheel{i, d}:
          match i:
            case M.W1{}:
              Laws.mw2_clicks(t, M.acc_add(a1, d), a2)
            case M.W2{}:
              Laws.mw2_clicks(t, a1, M.acc_add(a2, d))
        case M.EClick{i, n}:
          match i:
            case M.W1{}:
              match a1:
                case M.ANone{}:
                  %Laws.mw2_clicks(t, M.ANone{}, a2) : {M.ClickEv{M.W1{}, n} <> M.clicks(M.mw2(t, M.ANone{}, a2)) == M.ClickEv{M.W1{}, n} <> _ : List<M.ClickEv>}
                  {==}
                case M.ASome{d1}:
                  %Laws.mw2_clicks(t, M.ANone{}, a2) : {M.ClickEv{M.W1{}, n} <> M.clicks(M.mw2(t, M.ANone{}, a2)) == M.ClickEv{M.W1{}, n} <> _ : List<M.ClickEv>}
                  {==}
            case M.W2{}:
              match a2:
                case M.ANone{}:
                  %Laws.mw2_clicks(t, a1, M.ANone{}) : {M.ClickEv{M.W2{}, n} <> M.clicks(M.mw2(t, a1, M.ANone{})) == M.ClickEv{M.W2{}, n} <> _ : List<M.ClickEv>}
                  {==}
                case M.ASome{d2}:
                  %Laws.mw2_clicks(t, a1, M.ANone{}) : {M.ClickEv{M.W2{}, n} <> M.clicks(M.mw2(t, a1, M.ANone{})) == M.ClickEv{M.W2{}, n} <> _ : List<M.ClickEv>}
                  {==}
        case M.EHover{i, n}:
          Laws.mw2_clicks(t, a1, a2)
        case M.EPointer{i, n}:
          Laws.mw2_clicks(t, a1, a2)
        case M.EResize{i, rw, finished}:
          Laws.mw2_clicks(t, a1, a2)
        case M.EOther{n}:
          Laws.mw2_clicks(t, a1, a2)

def Laws.mw2_count_hover(xs, w, a1, a2):
  match xs:
    case M.VNil{}:
      match a1 a2:
        case M.ANone{} M.ANone{}:
          {==}
        case M.ANone{} M.ASome{d2}:
          {==}
        case M.ASome{d1} M.ANone{}:
          {==}
        case M.ASome{d1} M.ASome{d2}:
          {==}
    case M.VCons{h, +t}:
      match h:
        case M.EWheel{i, d}:
          match i:
            case M.W1{}:
              Laws.mw2_count_hover(t, w, M.acc_add(a1, d), a2)
            case M.W2{}:
              Laws.mw2_count_hover(t, w, a1, M.acc_add(a2, d))
        case M.EClick{i, n}:
          match i:
            case M.W1{}:
              match a1:
                case M.ANone{}:
                  Laws.mw2_count_hover(t, w, M.ANone{}, a2)
                case M.ASome{d1}:
                  Laws.mw2_count_hover(t, w, M.ANone{}, a2)
            case M.W2{}:
              match a2:
                case M.ANone{}:
                  Laws.mw2_count_hover(t, w, a1, M.ANone{})
                case M.ASome{d2}:
                  Laws.mw2_count_hover(t, w, a1, M.ANone{})
        case M.EHover{i, n}:
          %Laws.mw2_count_hover(t, w, a1, a2) : {M.count_if(M.wid_eq(i, w), M.count_hover(w, M.mw2(t, a1, a2))) == M.count_if(M.wid_eq(i, w), _) : Nat}
          {==}
        case M.EPointer{i, n}:
          Laws.mw2_count_hover(t, w, a1, a2)
        case M.EResize{i, rw, finished}:
          Laws.mw2_count_hover(t, w, a1, a2)
        case M.EOther{n}:
          Laws.mw2_count_hover(t, w, a1, a2)

def Laws.mw2_count_pointer(xs, w, a1, a2):
  match xs:
    case M.VNil{}:
      match a1 a2:
        case M.ANone{} M.ANone{}:
          {==}
        case M.ANone{} M.ASome{d2}:
          {==}
        case M.ASome{d1} M.ANone{}:
          {==}
        case M.ASome{d1} M.ASome{d2}:
          {==}
    case M.VCons{h, +t}:
      match h:
        case M.EWheel{i, d}:
          match i:
            case M.W1{}:
              Laws.mw2_count_pointer(t, w, M.acc_add(a1, d), a2)
            case M.W2{}:
              Laws.mw2_count_pointer(t, w, a1, M.acc_add(a2, d))
        case M.EClick{i, n}:
          match i:
            case M.W1{}:
              match a1:
                case M.ANone{}:
                  Laws.mw2_count_pointer(t, w, M.ANone{}, a2)
                case M.ASome{d1}:
                  Laws.mw2_count_pointer(t, w, M.ANone{}, a2)
            case M.W2{}:
              match a2:
                case M.ANone{}:
                  Laws.mw2_count_pointer(t, w, a1, M.ANone{})
                case M.ASome{d2}:
                  Laws.mw2_count_pointer(t, w, a1, M.ANone{})
        case M.EHover{i, n}:
          Laws.mw2_count_pointer(t, w, a1, a2)
        case M.EPointer{i, n}:
          %Laws.mw2_count_pointer(t, w, a1, a2) : {M.count_if(M.wid_eq(i, w), M.count_pointer(w, M.mw2(t, a1, a2))) == M.count_if(M.wid_eq(i, w), _) : Nat}
          {==}
        case M.EResize{i, rw, finished}:
          Laws.mw2_count_pointer(t, w, a1, a2)
        case M.EOther{n}:
          Laws.mw2_count_pointer(t, w, a1, a2)

def Laws.mw2_count_inprogress(xs, w, a1, a2):
  match xs:
    case M.VNil{}:
      match a1 a2:
        case M.ANone{} M.ANone{}:
          {==}
        case M.ANone{} M.ASome{d2}:
          {==}
        case M.ASome{d1} M.ANone{}:
          {==}
        case M.ASome{d1} M.ASome{d2}:
          {==}
    case M.VCons{h, +t}:
      match h:
        case M.EWheel{i, d}:
          match i:
            case M.W1{}:
              Laws.mw2_count_inprogress(t, w, M.acc_add(a1, d), a2)
            case M.W2{}:
              Laws.mw2_count_inprogress(t, w, a1, M.acc_add(a2, d))
        case M.EClick{i, n}:
          match i:
            case M.W1{}:
              match a1:
                case M.ANone{}:
                  Laws.mw2_count_inprogress(t, w, M.ANone{}, a2)
                case M.ASome{d1}:
                  Laws.mw2_count_inprogress(t, w, M.ANone{}, a2)
            case M.W2{}:
              match a2:
                case M.ANone{}:
                  Laws.mw2_count_inprogress(t, w, a1, M.ANone{})
                case M.ASome{d2}:
                  Laws.mw2_count_inprogress(t, w, a1, M.ANone{})
        case M.EHover{i, n}:
          Laws.mw2_count_inprogress(t, w, a1, a2)
        case M.EPointer{i, n}:
          Laws.mw2_count_inprogress(t, w, a1, a2)
        case M.EResize{i, rw, finished}:
          match finished:
            case True{}:
              Laws.mw2_count_inprogress(t, w, a1, a2)
            case False{}:
              %Laws.mw2_count_inprogress(t, w, a1, a2) : {M.count_if(M.wid_eq(i, w), M.count_inprogress(w, M.mw2(t, a1, a2))) == M.count_if(M.wid_eq(i, w), _) : Nat}
              {==}
        case M.EOther{n}:
          Laws.mw2_count_inprogress(t, w, a1, a2)

def Laws.mw2_count_finished(xs, w, a1, a2):
  match xs:
    case M.VNil{}:
      match a1 a2:
        case M.ANone{} M.ANone{}:
          {==}
        case M.ANone{} M.ASome{d2}:
          {==}
        case M.ASome{d1} M.ANone{}:
          {==}
        case M.ASome{d1} M.ASome{d2}:
          {==}
    case M.VCons{h, +t}:
      match h:
        case M.EWheel{i, d}:
          match i:
            case M.W1{}:
              Laws.mw2_count_finished(t, w, M.acc_add(a1, d), a2)
            case M.W2{}:
              Laws.mw2_count_finished(t, w, a1, M.acc_add(a2, d))
        case M.EClick{i, n}:
          match i:
            case M.W1{}:
              match a1:
                case M.ANone{}:
                  Laws.mw2_count_finished(t, w, M.ANone{}, a2)
                case M.ASome{d1}:
                  Laws.mw2_count_finished(t, w, M.ANone{}, a2)
            case M.W2{}:
              match a2:
                case M.ANone{}:
                  Laws.mw2_count_finished(t, w, a1, M.ANone{})
                case M.ASome{d2}:
                  Laws.mw2_count_finished(t, w, a1, M.ANone{})
        case M.EHover{i, n}:
          Laws.mw2_count_finished(t, w, a1, a2)
        case M.EPointer{i, n}:
          Laws.mw2_count_finished(t, w, a1, a2)
        case M.EResize{i, rw, finished}:
          match finished:
            case True{}:
              %Laws.mw2_count_finished(t, w, a1, a2) : {M.count_if(M.wid_eq(i, w), M.count_finished(w, M.mw2(t, a1, a2))) == M.count_if(M.wid_eq(i, w), _) : Nat}
              {==}
            case False{}:
              Laws.mw2_count_finished(t, w, a1, a2)
        case M.EOther{n}:
          Laws.mw2_count_finished(t, w, a1, a2)

def Laws.mw2_wheel_segments_w1(xs, a1, a2, acc):
  match xs:
    case M.VNil{}:
      match a1 a2:
        case M.ANone{} M.ANone{}:
          {==}
        case M.ANone{} M.ASome{d2}:
          {==}
        case M.ASome{d1} M.ANone{}:
          {==}
        case M.ASome{d1} M.ASome{d2}:
          {==}
    case M.VCons{h, +t}:
      match h:
        case M.EWheel{i, +d}:
          match i:
            case M.W1{}:
              match a1:
                case M.ANone{}:
                  Laws.mw2_wheel_segments_w1(t, M.ASome{d}, a2, acc)
                case M.ASome{+d1}:
                  %Laws.sum_add_assoc(acc, d1, d) : {M.wheel_segments_acc(M.mw2(t, M.ASome{M.sum_add(d1, d)}, a2), M.W1{}, acc) == M.wheel_segments_acc(t, M.W1{}, _) : List<Nat>}
                  Laws.mw2_wheel_segments_w1(t, M.ASome{M.sum_add(d1, d)}, a2, acc)
            case M.W2{}:
              Laws.mw2_wheel_segments_w1(t, a1, M.acc_add(a2, d), acc)
        case M.EClick{i, n}:
          match i:
            case M.W1{}:
              match a1:
                case M.ANone{}:
                  %Laws.mw2_wheel_segments_w1(t, M.ANone{}, a2, 0n) : {acc <> M.wheel_segments_acc(M.mw2(t, M.ANone{}, a2), M.W1{}, 0n) == acc <> _ : List<Nat>}
                  {==}
                case M.ASome{d1}:
                  %Laws.mw2_wheel_segments_w1(t, M.ANone{}, a2, 0n) : {M.sum_add(acc, d1) <> M.wheel_segments_acc(M.mw2(t, M.ANone{}, a2), M.W1{}, 0n) == M.sum_add(acc, d1) <> _ : List<Nat>}
                  {==}
            case M.W2{}:
              match a2:
                case M.ANone{}:
                  Laws.mw2_wheel_segments_w1(t, a1, M.ANone{}, acc)
                case M.ASome{d2}:
                  Laws.mw2_wheel_segments_w1(t, a1, M.ANone{}, acc)
        case M.EHover{i, n}:
          Laws.mw2_wheel_segments_w1(t, a1, a2, acc)
        case M.EPointer{i, n}:
          Laws.mw2_wheel_segments_w1(t, a1, a2, acc)
        case M.EResize{i, rw, finished}:
          Laws.mw2_wheel_segments_w1(t, a1, a2, acc)
        case M.EOther{n}:
          Laws.mw2_wheel_segments_w1(t, a1, a2, acc)

def Laws.mw2_wheel_segments_w2(xs, a1, a2, acc):
  match xs:
    case M.VNil{}:
      match a1 a2:
        case M.ANone{} M.ANone{}:
          {==}
        case M.ANone{} M.ASome{d2}:
          {==}
        case M.ASome{d1} M.ANone{}:
          {==}
        case M.ASome{d1} M.ASome{d2}:
          {==}
    case M.VCons{h, +t}:
      match h:
        case M.EWheel{i, +d}:
          match i:
            case M.W1{}:
              Laws.mw2_wheel_segments_w2(t, M.acc_add(a1, d), a2, acc)
            case M.W2{}:
              match a2:
                case M.ANone{}:
                  Laws.mw2_wheel_segments_w2(t, a1, M.ASome{d}, acc)
                case M.ASome{+d2}:
                  %Laws.sum_add_assoc(acc, d2, d) : {M.wheel_segments_acc(M.mw2(t, a1, M.ASome{M.sum_add(d2, d)}), M.W2{}, acc) == M.wheel_segments_acc(t, M.W2{}, _) : List<Nat>}
                  Laws.mw2_wheel_segments_w2(t, a1, M.ASome{M.sum_add(d2, d)}, acc)
        case M.EClick{i, n}:
          match i:
            case M.W1{}:
              match a1:
                case M.ANone{}:
                  Laws.mw2_wheel_segments_w2(t, M.ANone{}, a2, acc)
                case M.ASome{d1}:
                  Laws.mw2_wheel_segments_w2(t, M.ANone{}, a2, acc)
            case M.W2{}:
              match a2:
                case M.ANone{}:
                  %Laws.mw2_wheel_segments_w2(t, a1, M.ANone{}, 0n) : {acc <> M.wheel_segments_acc(M.mw2(t, a1, M.ANone{}), M.W2{}, 0n) == acc <> _ : List<Nat>}
                  {==}
                case M.ASome{d2}:
                  %Laws.mw2_wheel_segments_w2(t, a1, M.ANone{}, 0n) : {M.sum_add(acc, d2) <> M.wheel_segments_acc(M.mw2(t, a1, M.ANone{}), M.W2{}, 0n) == M.sum_add(acc, d2) <> _ : List<Nat>}
                  {==}
        case M.EHover{i, n}:
          Laws.mw2_wheel_segments_w2(t, a1, a2, acc)
        case M.EPointer{i, n}:
          Laws.mw2_wheel_segments_w2(t, a1, a2, acc)
        case M.EResize{i, rw, finished}:
          Laws.mw2_wheel_segments_w2(t, a1, a2, acc)
        case M.EOther{n}:
          Laws.mw2_wheel_segments_w2(t, a1, a2, acc)

def Laws.mw2_wheel_counts_le_one_w1(xs, a1, a2):
  match xs:
    case M.VNil{}:
      match a1 a2:
        case M.ANone{} M.ANone{}:
          {==}
        case M.ANone{} M.ASome{d2}:
          {==}
        case M.ASome{d1} M.ANone{}:
          {==}
        case M.ASome{d1} M.ASome{d2}:
          {==}
    case M.VCons{h, +t}:
      match h:
        case M.EWheel{i, d}:
          match i:
            case M.W1{}:
              Laws.mw2_wheel_counts_le_one_w1(t, M.acc_add(a1, d), a2)
            case M.W2{}:
              Laws.mw2_wheel_counts_le_one_w1(t, a1, M.acc_add(a2, d))
        case M.EClick{i, n}:
          match i:
            case M.W1{}:
              match a1:
                case M.ANone{}:
                  Laws.mw2_wheel_counts_le_one_w1(t, M.ANone{}, a2)
                case M.ASome{d1}:
                  Laws.mw2_wheel_counts_le_one_w1(t, M.ANone{}, a2)
            case M.W2{}:
              match a2:
                case M.ANone{}:
                  Laws.mw2_wheel_counts_le_one_w1(t, a1, M.ANone{})
                case M.ASome{d2}:
                  Laws.mw2_wheel_counts_le_one_w1(t, a1, M.ANone{})
        case M.EHover{i, n}:
          Laws.mw2_wheel_counts_le_one_w1(t, a1, a2)
        case M.EPointer{i, n}:
          Laws.mw2_wheel_counts_le_one_w1(t, a1, a2)
        case M.EResize{i, rw, finished}:
          Laws.mw2_wheel_counts_le_one_w1(t, a1, a2)
        case M.EOther{n}:
          Laws.mw2_wheel_counts_le_one_w1(t, a1, a2)

def Laws.mw2_wheel_counts_le_one_w2(xs, a1, a2):
  match xs:
    case M.VNil{}:
      match a1 a2:
        case M.ANone{} M.ANone{}:
          {==}
        case M.ANone{} M.ASome{d2}:
          {==}
        case M.ASome{d1} M.ANone{}:
          {==}
        case M.ASome{d1} M.ASome{d2}:
          {==}
    case M.VCons{h, +t}:
      match h:
        case M.EWheel{i, d}:
          match i:
            case M.W1{}:
              Laws.mw2_wheel_counts_le_one_w2(t, M.acc_add(a1, d), a2)
            case M.W2{}:
              Laws.mw2_wheel_counts_le_one_w2(t, a1, M.acc_add(a2, d))
        case M.EClick{i, n}:
          match i:
            case M.W1{}:
              match a1:
                case M.ANone{}:
                  Laws.mw2_wheel_counts_le_one_w2(t, M.ANone{}, a2)
                case M.ASome{d1}:
                  Laws.mw2_wheel_counts_le_one_w2(t, M.ANone{}, a2)
            case M.W2{}:
              match a2:
                case M.ANone{}:
                  Laws.mw2_wheel_counts_le_one_w2(t, a1, M.ANone{})
                case M.ASome{d2}:
                  Laws.mw2_wheel_counts_le_one_w2(t, a1, M.ANone{})
        case M.EHover{i, n}:
          Laws.mw2_wheel_counts_le_one_w2(t, a1, a2)
        case M.EPointer{i, n}:
          Laws.mw2_wheel_counts_le_one_w2(t, a1, a2)
        case M.EResize{i, rw, finished}:
          Laws.mw2_wheel_counts_le_one_w2(t, a1, a2)
        case M.EOther{n}:
          Laws.mw2_wheel_counts_le_one_w2(t, a1, a2)

# ----- Top-level coalescing theorems ---------------------------------------

def Laws.coalesce_idempotent(xs):
  +ds = M.dedup_state(xs)
  +d1 = M.dedup_for(M.W1{}, ds, False{}, False{}, False{})
  %Equal.sym(M.EvList, M.dedup_for(M.W1{}, M.mw2(ds, M.ANone{}, M.ANone{}), False{}, False{}, False{}), M.mw2(d1, M.ANone{}, M.ANone{}), Laws.dedup_for_mw2_commute(ds, M.W1{}, False{}, False{}, False{}, M.ANone{}, M.ANone{})) : {M.mw2(M.dedup_for(M.W2{}, _, False{}, False{}, False{}), M.ANone{}, M.ANone{}) == M.mw2(ds, M.ANone{}, M.ANone{}) : M.EvList}
  %Equal.sym(M.EvList, M.dedup_for(M.W2{}, M.mw2(d1, M.ANone{}, M.ANone{}), False{}, False{}, False{}), M.mw2(M.dedup_state(ds), M.ANone{}, M.ANone{}), Laws.dedup_for_mw2_commute(d1, M.W2{}, False{}, False{}, False{}, M.ANone{}, M.ANone{})) : {M.mw2(_, M.ANone{}, M.ANone{}) == M.mw2(ds, M.ANone{}, M.ANone{}) : M.EvList}
  %Equal.sym(M.EvList, M.mw2(M.mw2(M.dedup_state(ds), M.ANone{}, M.ANone{}), M.ANone{}, M.ANone{}), M.mw2(M.dedup_state(ds), M.ANone{}, M.ANone{}), Laws.mw2_compose(M.dedup_state(ds), M.ANone{}, M.ANone{}, M.ANone{}, M.ANone{})) : {_ == M.mw2(ds, M.ANone{}, M.ANone{}) : M.EvList}
  %Equal.sym(M.EvList, M.dedup_state(ds), ds, Laws.dedup_state_idem(xs)) : {M.mw2(_, M.ANone{}, M.ANone{}) == M.mw2(ds, M.ANone{}, M.ANone{}) : M.EvList}
  {==}

def Laws.coalesce_len_le(xs):
  +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
  +ds = M.dedup_for(M.W2{}, d1, False{}, False{}, False{})
  Laws.le_trans(
    M.ev_len(M.mw2(ds, M.ANone{}, M.ANone{})),
    M.ev_len(ds),
    M.ev_len(xs),
    Laws.mw2_len_le(ds, M.ANone{}, M.ANone{}),
    Laws.le_trans(
      M.ev_len(ds),
      M.ev_len(d1),
      M.ev_len(xs),
      Laws.dedup_for_len_le(d1, M.W2{}, False{}, False{}, False{}),
      Laws.dedup_for_len_le(xs, M.W1{}, False{}, False{}, False{})
    )
  )

def Laws.coalesce_click_subsequence(xs):
  +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
  +ds = M.dedup_for(M.W2{}, d1, False{}, False{}, False{})
  %Equal.sym(List<M.ClickEv>, M.clicks(M.mw2(ds, M.ANone{}, M.ANone{})), M.clicks(ds), Laws.mw2_clicks(ds, M.ANone{}, M.ANone{})) : {_ == M.clicks(xs) : List<M.ClickEv>}
  %Equal.sym(List<M.ClickEv>, M.clicks(ds), M.clicks(d1), Laws.dedup_for_clicks(d1, M.W2{}, False{}, False{}, False{})) : {_ == M.clicks(xs) : List<M.ClickEv>}
  Laws.dedup_for_clicks(xs, M.W1{}, False{}, False{}, False{})

def Laws.coalesce_at_most_one_hover(w, xs):
  match w:
    case M.W1{}:
      +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
      +ds = M.dedup_for(M.W2{}, d1, False{}, False{}, False{})
      %Equal.sym(Nat, M.count_hover(M.W1{}, M.mw2(ds, M.ANone{}, M.ANone{})), M.count_hover(M.W1{}, ds), Laws.mw2_count_hover(ds, M.W1{}, M.ANone{}, M.ANone{})) : M.le_rel(_, 1n)
      %Equal.sym(Nat, M.count_hover(M.W1{}, ds), M.count_hover(M.W1{}, d1), Laws.dedup_for_hover_other_w2(d1, False{}, False{}, False{})) : M.le_rel(_, 1n)
      Laws.dedup_for_hover_le(xs, M.W1{}, False{}, False{}, False{})
    case M.W2{}:
      +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
      +ds = M.dedup_for(M.W2{}, d1, False{}, False{}, False{})
      %Equal.sym(Nat, M.count_hover(M.W2{}, M.mw2(ds, M.ANone{}, M.ANone{})), M.count_hover(M.W2{}, ds), Laws.mw2_count_hover(ds, M.W2{}, M.ANone{}, M.ANone{})) : M.le_rel(_, 1n)
      Laws.dedup_for_hover_le(d1, M.W2{}, False{}, False{}, False{})

def Laws.coalesce_at_most_one_pointer(w, xs):
  match w:
    case M.W1{}:
      +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
      +ds = M.dedup_for(M.W2{}, d1, False{}, False{}, False{})
      %Equal.sym(Nat, M.count_pointer(M.W1{}, M.mw2(ds, M.ANone{}, M.ANone{})), M.count_pointer(M.W1{}, ds), Laws.mw2_count_pointer(ds, M.W1{}, M.ANone{}, M.ANone{})) : M.le_rel(_, 1n)
      %Equal.sym(Nat, M.count_pointer(M.W1{}, ds), M.count_pointer(M.W1{}, d1), Laws.dedup_for_pointer_other_w2(d1, False{}, False{}, False{})) : M.le_rel(_, 1n)
      Laws.dedup_for_pointer_le(xs, M.W1{}, False{}, False{}, False{})
    case M.W2{}:
      +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
      +ds = M.dedup_for(M.W2{}, d1, False{}, False{}, False{})
      %Equal.sym(Nat, M.count_pointer(M.W2{}, M.mw2(ds, M.ANone{}, M.ANone{})), M.count_pointer(M.W2{}, ds), Laws.mw2_count_pointer(ds, M.W2{}, M.ANone{}, M.ANone{})) : M.le_rel(_, 1n)
      Laws.dedup_for_pointer_le(d1, M.W2{}, False{}, False{}, False{})

def Laws.coalesce_at_most_one_inprogress(w, xs):
  match w:
    case M.W1{}:
      +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
      +ds = M.dedup_for(M.W2{}, d1, False{}, False{}, False{})
      %Equal.sym(Nat, M.count_inprogress(M.W1{}, M.mw2(ds, M.ANone{}, M.ANone{})), M.count_inprogress(M.W1{}, ds), Laws.mw2_count_inprogress(ds, M.W1{}, M.ANone{}, M.ANone{})) : M.le_rel(_, 1n)
      %Equal.sym(Nat, M.count_inprogress(M.W1{}, ds), M.count_inprogress(M.W1{}, d1), Laws.dedup_for_inprogress_other_w2(d1, False{}, False{}, False{})) : M.le_rel(_, 1n)
      Laws.dedup_for_inprogress_le(xs, M.W1{}, False{}, False{}, False{})
    case M.W2{}:
      +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
      +ds = M.dedup_for(M.W2{}, d1, False{}, False{}, False{})
      %Equal.sym(Nat, M.count_inprogress(M.W2{}, M.mw2(ds, M.ANone{}, M.ANone{})), M.count_inprogress(M.W2{}, ds), Laws.mw2_count_inprogress(ds, M.W2{}, M.ANone{}, M.ANone{})) : M.le_rel(_, 1n)
      Laws.dedup_for_inprogress_le(d1, M.W2{}, False{}, False{}, False{})

def Laws.coalesce_preserves_finished(w, xs):
  +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
  +ds = M.dedup_for(M.W2{}, d1, False{}, False{}, False{})
  %Equal.sym(Nat, M.count_finished(w, M.mw2(ds, M.ANone{}, M.ANone{})), M.count_finished(w, ds), Laws.mw2_count_finished(ds, w, M.ANone{}, M.ANone{})) : {_ == M.count_finished(w, xs) : Nat}
  %Equal.sym(Nat, M.count_finished(w, ds), M.count_finished(w, d1), Laws.dedup_for_finished(d1, M.W2{}, w, False{}, False{}, False{})) : {_ == M.count_finished(w, xs) : Nat}
  Laws.dedup_for_finished(xs, M.W1{}, w, False{}, False{}, False{})

def Laws.coalesce_hover_independent_w1_w2(n, xs):
  +lhs_ds = M.dedup_state(M.VCons{M.EHover{M.W1{}, n}, xs})
  +rhs_ds = M.dedup_state(xs)
  +d2 = M.dedup_for(M.W2{}, xs, False{}, False{}, False{})
  %Equal.sym(Nat, M.count_hover(M.W2{}, M.mw2(lhs_ds, M.ANone{}, M.ANone{})), M.count_hover(M.W2{}, lhs_ds), Laws.mw2_count_hover(lhs_ds, M.W2{}, M.ANone{}, M.ANone{})) : {_ == M.count_hover(M.W2{}, M.mw2(rhs_ds, M.ANone{}, M.ANone{})) : Nat}
  %Equal.sym(Nat, M.count_hover(M.W2{}, M.mw2(rhs_ds, M.ANone{}, M.ANone{})), M.count_hover(M.W2{}, rhs_ds), Laws.mw2_count_hover(rhs_ds, M.W2{}, M.ANone{}, M.ANone{})) : {M.count_hover(M.W2{}, lhs_ds) == _ : Nat}
  %Laws.dedup_for_commute(xs, True{}, False{}, False{}, False{}, False{}, False{}) : {M.count_hover(M.W2{}, _) == M.count_hover(M.W2{}, rhs_ds) : Nat}
  %Laws.dedup_for_commute(xs, False{}, False{}, False{}, False{}, False{}, False{}) : {M.count_hover(M.W2{}, M.dedup_for(M.W1{}, d2, True{}, False{}, False{})) == M.count_hover(M.W2{}, _) : Nat}
  %Equal.sym(Nat, M.count_hover(M.W2{}, M.dedup_for(M.W1{}, d2, True{}, False{}, False{})), M.count_hover(M.W2{}, d2), Laws.dedup_for_hover_other_w1(d2, True{}, False{}, False{})) : {_ == M.count_hover(M.W2{}, M.dedup_for(M.W1{}, d2, False{}, False{}, False{})) : Nat}
  %Equal.sym(Nat, M.count_hover(M.W2{}, M.dedup_for(M.W1{}, d2, False{}, False{}, False{})), M.count_hover(M.W2{}, d2), Laws.dedup_for_hover_other_w1(d2, False{}, False{}, False{})) : {M.count_hover(M.W2{}, d2) == _ : Nat}
  {==}

def Laws.coalesce_hover_independent_w2_w1(n, xs):
  +lhs_ds = M.dedup_state(M.VCons{M.EHover{M.W2{}, n}, xs})
  +rhs_ds = M.dedup_state(xs)
  +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
  %Equal.sym(Nat, M.count_hover(M.W1{}, M.mw2(lhs_ds, M.ANone{}, M.ANone{})), M.count_hover(M.W1{}, lhs_ds), Laws.mw2_count_hover(lhs_ds, M.W1{}, M.ANone{}, M.ANone{})) : {_ == M.count_hover(M.W1{}, M.mw2(rhs_ds, M.ANone{}, M.ANone{})) : Nat}
  %Equal.sym(Nat, M.count_hover(M.W1{}, M.mw2(rhs_ds, M.ANone{}, M.ANone{})), M.count_hover(M.W1{}, rhs_ds), Laws.mw2_count_hover(rhs_ds, M.W1{}, M.ANone{}, M.ANone{})) : {M.count_hover(M.W1{}, lhs_ds) == _ : Nat}
  %Equal.sym(Nat, M.count_hover(M.W1{}, M.dedup_for(M.W2{}, d1, True{}, False{}, False{})), M.count_hover(M.W1{}, d1), Laws.dedup_for_hover_other_w2(d1, True{}, False{}, False{})) : {_ == M.count_hover(M.W1{}, rhs_ds) : Nat}
  %Equal.sym(Nat, M.count_hover(M.W1{}, rhs_ds), M.count_hover(M.W1{}, d1), Laws.dedup_for_hover_other_w2(d1, False{}, False{}, False{})) : {M.count_hover(M.W1{}, d1) == _ : Nat}
  {==}

def Laws.coalesce_pointer_independent_w1_w2(n, xs):
  +lhs_ds = M.dedup_state(M.VCons{M.EPointer{M.W1{}, n}, xs})
  +rhs_ds = M.dedup_state(xs)
  +d2 = M.dedup_for(M.W2{}, xs, False{}, False{}, False{})
  %Equal.sym(Nat, M.count_pointer(M.W2{}, M.mw2(lhs_ds, M.ANone{}, M.ANone{})), M.count_pointer(M.W2{}, lhs_ds), Laws.mw2_count_pointer(lhs_ds, M.W2{}, M.ANone{}, M.ANone{})) : {_ == M.count_pointer(M.W2{}, M.mw2(rhs_ds, M.ANone{}, M.ANone{})) : Nat}
  %Equal.sym(Nat, M.count_pointer(M.W2{}, M.mw2(rhs_ds, M.ANone{}, M.ANone{})), M.count_pointer(M.W2{}, rhs_ds), Laws.mw2_count_pointer(rhs_ds, M.W2{}, M.ANone{}, M.ANone{})) : {M.count_pointer(M.W2{}, lhs_ds) == _ : Nat}
  %Laws.dedup_for_commute(xs, False{}, True{}, False{}, False{}, False{}, False{}) : {M.count_pointer(M.W2{}, _) == M.count_pointer(M.W2{}, rhs_ds) : Nat}
  %Laws.dedup_for_commute(xs, False{}, False{}, False{}, False{}, False{}, False{}) : {M.count_pointer(M.W2{}, M.dedup_for(M.W1{}, d2, False{}, True{}, False{})) == M.count_pointer(M.W2{}, _) : Nat}
  %Equal.sym(Nat, M.count_pointer(M.W2{}, M.dedup_for(M.W1{}, d2, False{}, True{}, False{})), M.count_pointer(M.W2{}, d2), Laws.dedup_for_pointer_other_w1(d2, False{}, True{}, False{})) : {_ == M.count_pointer(M.W2{}, M.dedup_for(M.W1{}, d2, False{}, False{}, False{})) : Nat}
  %Equal.sym(Nat, M.count_pointer(M.W2{}, M.dedup_for(M.W1{}, d2, False{}, False{}, False{})), M.count_pointer(M.W2{}, d2), Laws.dedup_for_pointer_other_w1(d2, False{}, False{}, False{})) : {M.count_pointer(M.W2{}, d2) == _ : Nat}
  {==}

def Laws.coalesce_pointer_independent_w2_w1(n, xs):
  +lhs_ds = M.dedup_state(M.VCons{M.EPointer{M.W2{}, n}, xs})
  +rhs_ds = M.dedup_state(xs)
  +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
  %Equal.sym(Nat, M.count_pointer(M.W1{}, M.mw2(lhs_ds, M.ANone{}, M.ANone{})), M.count_pointer(M.W1{}, lhs_ds), Laws.mw2_count_pointer(lhs_ds, M.W1{}, M.ANone{}, M.ANone{})) : {_ == M.count_pointer(M.W1{}, M.mw2(rhs_ds, M.ANone{}, M.ANone{})) : Nat}
  %Equal.sym(Nat, M.count_pointer(M.W1{}, M.mw2(rhs_ds, M.ANone{}, M.ANone{})), M.count_pointer(M.W1{}, rhs_ds), Laws.mw2_count_pointer(rhs_ds, M.W1{}, M.ANone{}, M.ANone{})) : {M.count_pointer(M.W1{}, lhs_ds) == _ : Nat}
  %Equal.sym(Nat, M.count_pointer(M.W1{}, M.dedup_for(M.W2{}, d1, False{}, True{}, False{})), M.count_pointer(M.W1{}, d1), Laws.dedup_for_pointer_other_w2(d1, False{}, True{}, False{})) : {_ == M.count_pointer(M.W1{}, rhs_ds) : Nat}
  %Equal.sym(Nat, M.count_pointer(M.W1{}, rhs_ds), M.count_pointer(M.W1{}, d1), Laws.dedup_for_pointer_other_w2(d1, False{}, False{}, False{})) : {M.count_pointer(M.W1{}, d1) == _ : Nat}
  {==}

def Laws.coalesce_inprogress_independent_w1_w2(rw, xs):
  +lhs_ds = M.dedup_state(M.VCons{M.EResize{M.W1{}, rw, False{}}, xs})
  +rhs_ds = M.dedup_state(xs)
  +d2 = M.dedup_for(M.W2{}, xs, False{}, False{}, False{})
  %Equal.sym(Nat, M.count_inprogress(M.W2{}, M.mw2(lhs_ds, M.ANone{}, M.ANone{})), M.count_inprogress(M.W2{}, lhs_ds), Laws.mw2_count_inprogress(lhs_ds, M.W2{}, M.ANone{}, M.ANone{})) : {_ == M.count_inprogress(M.W2{}, M.mw2(rhs_ds, M.ANone{}, M.ANone{})) : Nat}
  %Equal.sym(Nat, M.count_inprogress(M.W2{}, M.mw2(rhs_ds, M.ANone{}, M.ANone{})), M.count_inprogress(M.W2{}, rhs_ds), Laws.mw2_count_inprogress(rhs_ds, M.W2{}, M.ANone{}, M.ANone{})) : {M.count_inprogress(M.W2{}, lhs_ds) == _ : Nat}
  %Laws.dedup_for_commute(xs, False{}, False{}, True{}, False{}, False{}, False{}) : {M.count_inprogress(M.W2{}, _) == M.count_inprogress(M.W2{}, rhs_ds) : Nat}
  %Laws.dedup_for_commute(xs, False{}, False{}, False{}, False{}, False{}, False{}) : {M.count_inprogress(M.W2{}, M.dedup_for(M.W1{}, d2, False{}, False{}, True{})) == M.count_inprogress(M.W2{}, _) : Nat}
  %Equal.sym(Nat, M.count_inprogress(M.W2{}, M.dedup_for(M.W1{}, d2, False{}, False{}, True{})), M.count_inprogress(M.W2{}, d2), Laws.dedup_for_inprogress_other_w1(d2, False{}, False{}, True{})) : {_ == M.count_inprogress(M.W2{}, M.dedup_for(M.W1{}, d2, False{}, False{}, False{})) : Nat}
  %Equal.sym(Nat, M.count_inprogress(M.W2{}, M.dedup_for(M.W1{}, d2, False{}, False{}, False{})), M.count_inprogress(M.W2{}, d2), Laws.dedup_for_inprogress_other_w1(d2, False{}, False{}, False{})) : {M.count_inprogress(M.W2{}, d2) == _ : Nat}
  {==}

def Laws.coalesce_inprogress_independent_w2_w1(rw, xs):
  +lhs_ds = M.dedup_state(M.VCons{M.EResize{M.W2{}, rw, False{}}, xs})
  +rhs_ds = M.dedup_state(xs)
  +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
  %Equal.sym(Nat, M.count_inprogress(M.W1{}, M.mw2(lhs_ds, M.ANone{}, M.ANone{})), M.count_inprogress(M.W1{}, lhs_ds), Laws.mw2_count_inprogress(lhs_ds, M.W1{}, M.ANone{}, M.ANone{})) : {_ == M.count_inprogress(M.W1{}, M.mw2(rhs_ds, M.ANone{}, M.ANone{})) : Nat}
  %Equal.sym(Nat, M.count_inprogress(M.W1{}, M.mw2(rhs_ds, M.ANone{}, M.ANone{})), M.count_inprogress(M.W1{}, rhs_ds), Laws.mw2_count_inprogress(rhs_ds, M.W1{}, M.ANone{}, M.ANone{})) : {M.count_inprogress(M.W1{}, lhs_ds) == _ : Nat}
  %Equal.sym(Nat, M.count_inprogress(M.W1{}, M.dedup_for(M.W2{}, d1, False{}, False{}, True{})), M.count_inprogress(M.W1{}, d1), Laws.dedup_for_inprogress_other_w2(d1, False{}, False{}, True{})) : {_ == M.count_inprogress(M.W1{}, rhs_ds) : Nat}
  %Equal.sym(Nat, M.count_inprogress(M.W1{}, rhs_ds), M.count_inprogress(M.W1{}, d1), Laws.dedup_for_inprogress_other_w2(d1, False{}, False{}, False{})) : {M.count_inprogress(M.W1{}, d1) == _ : Nat}
  {==}

def Laws.coalesce_keeps_hover(w, n, xs):
  match w:
    case M.W1{}:
      +d1 = M.dedup_for(M.W1{}, xs, True{}, False{}, False{})
      +ds = M.dedup_state(M.VCons{M.EHover{M.W1{}, n}, xs})
      %Equal.sym(Nat, M.count_hover(M.W1{}, M.mw2(ds, M.ANone{}, M.ANone{})), M.count_hover(M.W1{}, ds), Laws.mw2_count_hover(ds, M.W1{}, M.ANone{}, M.ANone{})) : {_ == 1n : Nat}
      %Equal.sym(Nat, M.count_hover(M.W1{}, M.dedup_for(M.W2{}, d1, False{}, False{}, False{})), M.count_hover(M.W1{}, d1), Laws.dedup_for_hover_other_w2(d1, False{}, False{}, False{})) : {Nat.add(1n, _) == 1n : Nat}
      %Laws.dedup_for_no_hover(xs, M.W1{}, False{}, False{}) : {Nat.add(1n, _) == 1n : Nat}
      {==}
    case M.W2{}:
      +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
      +ds = M.dedup_state(M.VCons{M.EHover{M.W2{}, n}, xs})
      %Equal.sym(Nat, M.count_hover(M.W2{}, M.mw2(ds, M.ANone{}, M.ANone{})), M.count_hover(M.W2{}, ds), Laws.mw2_count_hover(ds, M.W2{}, M.ANone{}, M.ANone{})) : {_ == 1n : Nat}
      %Laws.dedup_for_no_hover(d1, M.W2{}, False{}, False{}) : {Nat.add(1n, _) == 1n : Nat}
      {==}

def Laws.coalesce_keeps_pointer(w, n, xs):
  match w:
    case M.W1{}:
      +d1 = M.dedup_for(M.W1{}, xs, False{}, True{}, False{})
      +ds = M.dedup_state(M.VCons{M.EPointer{M.W1{}, n}, xs})
      %Equal.sym(Nat, M.count_pointer(M.W1{}, M.mw2(ds, M.ANone{}, M.ANone{})), M.count_pointer(M.W1{}, ds), Laws.mw2_count_pointer(ds, M.W1{}, M.ANone{}, M.ANone{})) : {_ == 1n : Nat}
      %Equal.sym(Nat, M.count_pointer(M.W1{}, M.dedup_for(M.W2{}, d1, False{}, False{}, False{})), M.count_pointer(M.W1{}, d1), Laws.dedup_for_pointer_other_w2(d1, False{}, False{}, False{})) : {Nat.add(1n, _) == 1n : Nat}
      %Laws.dedup_for_no_pointer(xs, M.W1{}, False{}, False{}) : {Nat.add(1n, _) == 1n : Nat}
      {==}
    case M.W2{}:
      +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
      +ds = M.dedup_state(M.VCons{M.EPointer{M.W2{}, n}, xs})
      %Equal.sym(Nat, M.count_pointer(M.W2{}, M.mw2(ds, M.ANone{}, M.ANone{})), M.count_pointer(M.W2{}, ds), Laws.mw2_count_pointer(ds, M.W2{}, M.ANone{}, M.ANone{})) : {_ == 1n : Nat}
      %Laws.dedup_for_no_pointer(d1, M.W2{}, False{}, False{}) : {Nat.add(1n, _) == 1n : Nat}
      {==}

def Laws.coalesce_keeps_inprogress(w, rw, xs):
  match w:
    case M.W1{}:
      +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, True{})
      +ds = M.dedup_state(M.VCons{M.EResize{M.W1{}, rw, False{}}, xs})
      %Equal.sym(Nat, M.count_inprogress(M.W1{}, M.mw2(ds, M.ANone{}, M.ANone{})), M.count_inprogress(M.W1{}, ds), Laws.mw2_count_inprogress(ds, M.W1{}, M.ANone{}, M.ANone{})) : {_ == 1n : Nat}
      %Equal.sym(Nat, M.count_inprogress(M.W1{}, M.dedup_for(M.W2{}, d1, False{}, False{}, False{})), M.count_inprogress(M.W1{}, d1), Laws.dedup_for_inprogress_other_w2(d1, False{}, False{}, False{})) : {Nat.add(1n, _) == 1n : Nat}
      %Laws.dedup_for_no_inprogress(xs, M.W1{}, False{}, False{}) : {Nat.add(1n, _) == 1n : Nat}
      {==}
    case M.W2{}:
      +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
      +ds = M.dedup_state(M.VCons{M.EResize{M.W2{}, rw, False{}}, xs})
      %Equal.sym(Nat, M.count_inprogress(M.W2{}, M.mw2(ds, M.ANone{}, M.ANone{})), M.count_inprogress(M.W2{}, ds), Laws.mw2_count_inprogress(ds, M.W2{}, M.ANone{}, M.ANone{})) : {_ == 1n : Nat}
      %Laws.dedup_for_no_inprogress(d1, M.W2{}, False{}, False{}) : {Nat.add(1n, _) == 1n : Nat}
      {==}

def Laws.coalesce_wheel_segments(w, xs):
  match w:
    case M.W1{}:
      +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
      +ds = M.dedup_for(M.W2{}, d1, False{}, False{}, False{})
      %Equal.sym(List<Nat>, M.wheel_segments_acc(M.mw2(ds, M.ANone{}, M.ANone{}), M.W1{}, 0n), M.wheel_segments_acc(ds, M.W1{}, 0n), Laws.mw2_wheel_segments_w1(ds, M.ANone{}, M.ANone{}, 0n)) : {_ == M.wheel_segments_acc(xs, M.W1{}, 0n) : List<Nat>}
      %Equal.sym(List<Nat>, M.wheel_segments_acc(ds, M.W1{}, 0n), M.wheel_segments_acc(d1, M.W1{}, 0n), Laws.dedup_for_wheel_segments(d1, M.W2{}, M.W1{}, False{}, False{}, False{}, 0n)) : {_ == M.wheel_segments_acc(xs, M.W1{}, 0n) : List<Nat>}
      Laws.dedup_for_wheel_segments(xs, M.W1{}, M.W1{}, False{}, False{}, False{}, 0n)
    case M.W2{}:
      +d1 = M.dedup_for(M.W1{}, xs, False{}, False{}, False{})
      +ds = M.dedup_for(M.W2{}, d1, False{}, False{}, False{})
      %Equal.sym(List<Nat>, M.wheel_segments_acc(M.mw2(ds, M.ANone{}, M.ANone{}), M.W2{}, 0n), M.wheel_segments_acc(ds, M.W2{}, 0n), Laws.mw2_wheel_segments_w2(ds, M.ANone{}, M.ANone{}, 0n)) : {_ == M.wheel_segments_acc(xs, M.W2{}, 0n) : List<Nat>}
      %Equal.sym(List<Nat>, M.wheel_segments_acc(ds, M.W2{}, 0n), M.wheel_segments_acc(d1, M.W2{}, 0n), Laws.dedup_for_wheel_segments(d1, M.W2{}, M.W2{}, False{}, False{}, False{}, 0n)) : {_ == M.wheel_segments_acc(xs, M.W2{}, 0n) : List<Nat>}
      Laws.dedup_for_wheel_segments(xs, M.W1{}, M.W2{}, False{}, False{}, False{}, 0n)

def Laws.coalesce_at_most_one_wheel_per_segment(w, xs):
  match w:
    case M.W1{}:
      Laws.mw2_wheel_counts_le_one_w1(M.dedup_state(xs), M.ANone{}, M.ANone{})
    case M.W2{}:
      Laws.mw2_wheel_counts_le_one_w2(M.dedup_state(xs), M.ANone{}, M.ANone{})

def Laws.coalesce_merges_multi_segment_wheels():
  {==}
