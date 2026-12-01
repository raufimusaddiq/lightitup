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

def Laws.go_combine(xs, h1, p1, r1, h2, p2, r2):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          %Laws.go_combine(t, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EClick{i, n}, M.go(t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EClick{i, n}, _} : M.EvList}
          {==}
        case M.EOther{n}:
          %Laws.go_combine(t, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EOther{n}, M.go(t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EOther{n}, _} : M.EvList}
          {==}
        case M.EWheel{i, d}:
          %Laws.go_combine(t, h1, p1, r1, h2, p2, r2) : {M.VCons{M.EWheel{i, d}, M.go(t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EWheel{i, d}, _} : M.EvList}
          {==}
        case M.EHover{i, n}:
          match h1 h2:
            case True{} True{}:
              %Laws.go_combine(t, True{}, p1, r1, True{}, p2, r2) : {M.go(t, True{}, Bool.or(p1, p2), Bool.or(r1, r2)) == _ : M.EvList}
              {==}
            case True{} False{}:
              %Laws.go_combine(t, True{}, p1, r1, False{}, p2, r2) : {M.go(t, True{}, Bool.or(p1, p2), Bool.or(r1, r2)) == _ : M.EvList}
              {==}
            case False{} True{}:
              %Laws.go_combine(t, True{}, p1, r1, True{}, p2, r2) : {M.go(t, True{}, Bool.or(p1, p2), Bool.or(r1, r2)) == _ : M.EvList}
              {==}
            case False{} False{}:
              %Laws.go_combine(t, True{}, p1, r1, True{}, p2, r2) : {M.VCons{M.EHover{i, n}, M.go(t, True{}, Bool.or(p1, p2), Bool.or(r1, r2))} == M.VCons{M.EHover{i, n}, _} : M.EvList}
              {==}
        case M.EPointer{i, n}:
          match p1 p2:
            case True{} True{}:
              %Laws.go_combine(t, h1, True{}, r1, h2, True{}, r2) : {M.go(t, Bool.or(h1, h2), True{}, Bool.or(r1, r2)) == _ : M.EvList}
              {==}
            case True{} False{}:
              %Laws.go_combine(t, h1, True{}, r1, h2, False{}, r2) : {M.go(t, Bool.or(h1, h2), True{}, Bool.or(r1, r2)) == _ : M.EvList}
              {==}
            case False{} True{}:
              %Laws.go_combine(t, h1, True{}, r1, h2, True{}, r2) : {M.go(t, Bool.or(h1, h2), True{}, Bool.or(r1, r2)) == _ : M.EvList}
              {==}
            case False{} False{}:
              %Laws.go_combine(t, h1, True{}, r1, h2, True{}, r2) : {M.VCons{M.EPointer{i, n}, M.go(t, Bool.or(h1, h2), True{}, Bool.or(r1, r2))} == M.VCons{M.EPointer{i, n}, _} : M.EvList}
              {==}
        case M.EResize{i, w, finished}:
          match finished:
            case True{}:
              %Laws.go_combine(t, h1, p1, True{}, h2, p2, True{}) : {M.VCons{M.EResize{i, w, True{}}, M.go(t, Bool.or(h1, h2), Bool.or(p1, p2), True{})} == M.VCons{M.EResize{i, w, True{}}, _} : M.EvList}
              {==}
            case False{}:
              match r1 r2:
                case True{} True{}:
                  %Laws.go_combine(t, h1, p1, True{}, h2, p2, True{}) : {M.go(t, Bool.or(h1, h2), Bool.or(p1, p2), True{}) == _ : M.EvList}
                  {==}
                case True{} False{}:
                  %Laws.go_combine(t, h1, p1, True{}, h2, p2, False{}) : {M.go(t, Bool.or(h1, h2), Bool.or(p1, p2), True{}) == _ : M.EvList}
                  {==}
                case False{} True{}:
                  %Laws.go_combine(t, h1, p1, True{}, h2, p2, True{}) : {M.go(t, Bool.or(h1, h2), Bool.or(p1, p2), True{}) == _ : M.EvList}
                  {==}
                case False{} False{}:
                  %Laws.go_combine(t, h1, p1, True{}, h2, p2, True{}) : {M.VCons{M.EResize{i, w, False{}}, M.go(t, Bool.or(h1, h2), Bool.or(p1, p2), True{})} == M.VCons{M.EResize{i, w, False{}}, _} : M.EvList}
                  {==}

def Laws.coalesce_idempotent(xs):
  %Laws.go_combine(xs, False{}, False{}, False{}, False{}, False{}, False{}) : {_ == M.go(xs, False{}, False{}, False{}) : M.EvList}
  {==}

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

def Laws.go_len_le(xs, sh, sp, sr):
  match xs:
    case M.VNil{}:
      Unit{}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.go_len_le(t, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.go_len_le(t, sh, sp, sr)
        case M.EOther{n}:
          Laws.go_len_le(t, sh, sp, sr)
        case M.EHover{i, n}:
          match sh:
            case True{}:
              Laws.le_succ(M.ev_len(M.go(t, True{}, sp, sr)), M.ev_len(t), Laws.go_len_le(t, True{}, sp, sr))
            case False{}:
              Laws.go_len_le(t, True{}, sp, sr)
        case M.EPointer{i, n}:
          match sp:
            case True{}:
              Laws.le_succ(M.ev_len(M.go(t, sh, True{}, sr)), M.ev_len(t), Laws.go_len_le(t, sh, True{}, sr))
            case False{}:
              Laws.go_len_le(t, sh, True{}, sr)
        case M.EResize{i, w, finished}:
          match finished:
            case True{}:
              Laws.go_len_le(t, sh, sp, True{})
            case False{}:
              match sr:
                case True{}:
                  Laws.le_succ(M.ev_len(M.go(t, sh, sp, True{})), M.ev_len(t), Laws.go_len_le(t, sh, sp, True{}))
                case False{}:
                  Laws.go_len_le(t, sh, sp, True{})

def Laws.coalesce_len_le(xs):
  Laws.go_len_le(xs, False{}, False{}, False{})

def Laws.go_clicks(xs, sh, sp, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          %Laws.go_clicks(t, sh, sp, sr) : {n <> M.clicks(t) == n <> _ : List<Nat>}
          {==}
        case M.EWheel{i, d}:
          Laws.go_clicks(t, sh, sp, sr)
        case M.EOther{n}:
          Laws.go_clicks(t, sh, sp, sr)
        case M.EHover{i, n}:
          match sh:
            case True{}:
              Laws.go_clicks(t, True{}, sp, sr)
            case False{}:
              Laws.go_clicks(t, True{}, sp, sr)
        case M.EPointer{i, n}:
          match sp:
            case True{}:
              Laws.go_clicks(t, sh, True{}, sr)
            case False{}:
              Laws.go_clicks(t, sh, True{}, sr)
        case M.EResize{i, w, finished}:
          match finished:
            case True{}:
              Laws.go_clicks(t, sh, sp, True{})
            case False{}:
              match sr:
                case True{}:
                  Laws.go_clicks(t, sh, sp, True{})
                case False{}:
                  Laws.go_clicks(t, sh, sp, True{})

def Laws.coalesce_click_subsequence(xs):
  Laws.go_clicks(xs, False{}, False{}, False{})

def Laws.go_no_hover(xs, sp, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.go_no_hover(t, sp, sr)
        case M.EWheel{i, d}:
          Laws.go_no_hover(t, sp, sr)
        case M.EOther{n}:
          Laws.go_no_hover(t, sp, sr)
        case M.EHover{i, n}:
          Laws.go_no_hover(t, sp, sr)
        case M.EPointer{i, n}:
          match sp:
            case True{}:
              Laws.go_no_hover(t, True{}, sr)
            case False{}:
              Laws.go_no_hover(t, True{}, sr)
        case M.EResize{i, w, finished}:
          match finished:
            case True{}:
              Laws.go_no_hover(t, sp, True{})
            case False{}:
              match sr:
                case True{}:
                  Laws.go_no_hover(t, sp, True{})
                case False{}:
                  Laws.go_no_hover(t, sp, True{})

def Laws.go_hover_le(xs, sh, sp, sr):
  match xs:
    case M.VNil{}:
      Unit{}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.go_hover_le(t, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.go_hover_le(t, sh, sp, sr)
        case M.EOther{n}:
          Laws.go_hover_le(t, sh, sp, sr)
        case M.EHover{i, n}:
          match sh:
            case True{}:
              %Laws.go_no_hover(t, sp, sr) : M.le_rel(_, 1n)
              Unit{}
            case False{}:
              %Laws.go_no_hover(t, sp, sr) : M.le_rel(Nat.add(1n, _), 1n)
              Unit{}
        case M.EPointer{i, n}:
          match sp:
            case True{}:
              Laws.go_hover_le(t, sh, True{}, sr)
            case False{}:
              Laws.go_hover_le(t, sh, True{}, sr)
        case M.EResize{i, w, finished}:
          match finished:
            case True{}:
              Laws.go_hover_le(t, sh, sp, True{})
            case False{}:
              match sr:
                case True{}:
                  Laws.go_hover_le(t, sh, sp, True{})
                case False{}:
                  Laws.go_hover_le(t, sh, sp, True{})

def Laws.coalesce_at_most_one_hover(xs):
  Laws.go_hover_le(xs, False{}, False{}, False{})

def Laws.go_no_pointer(xs, sh, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.go_no_pointer(t, sh, sr)
        case M.EWheel{i, d}:
          Laws.go_no_pointer(t, sh, sr)
        case M.EOther{n}:
          Laws.go_no_pointer(t, sh, sr)
        case M.EPointer{i, n}:
          Laws.go_no_pointer(t, sh, sr)
        case M.EHover{i, n}:
          match sh:
            case True{}:
              Laws.go_no_pointer(t, True{}, sr)
            case False{}:
              Laws.go_no_pointer(t, True{}, sr)
        case M.EResize{i, w, finished}:
          match finished:
            case True{}:
              Laws.go_no_pointer(t, sh, True{})
            case False{}:
              match sr:
                case True{}:
                  Laws.go_no_pointer(t, sh, True{})
                case False{}:
                  Laws.go_no_pointer(t, sh, True{})

def Laws.go_pointer_le(xs, sh, sp, sr):
  match xs:
    case M.VNil{}:
      Unit{}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.go_pointer_le(t, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.go_pointer_le(t, sh, sp, sr)
        case M.EOther{n}:
          Laws.go_pointer_le(t, sh, sp, sr)
        case M.EPointer{i, n}:
          match sp:
            case True{}:
              %Laws.go_no_pointer(t, sh, sr) : M.le_rel(_, 1n)
              Unit{}
            case False{}:
              %Laws.go_no_pointer(t, sh, sr) : M.le_rel(Nat.add(1n, _), 1n)
              Unit{}
        case M.EHover{i, n}:
          match sh:
            case True{}:
              Laws.go_pointer_le(t, True{}, sp, sr)
            case False{}:
              Laws.go_pointer_le(t, True{}, sp, sr)
        case M.EResize{i, w, finished}:
          match finished:
            case True{}:
              Laws.go_pointer_le(t, sh, sp, True{})
            case False{}:
              match sr:
                case True{}:
                  Laws.go_pointer_le(t, sh, sp, True{})
                case False{}:
                  Laws.go_pointer_le(t, sh, sp, True{})

def Laws.coalesce_at_most_one_pointer(xs):
  Laws.go_pointer_le(xs, False{}, False{}, False{})

def Laws.go_no_inprogress(xs, sh, sp):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.go_no_inprogress(t, sh, sp)
        case M.EWheel{i, d}:
          Laws.go_no_inprogress(t, sh, sp)
        case M.EOther{n}:
          Laws.go_no_inprogress(t, sh, sp)
        case M.EHover{i, n}:
          match sh:
            case True{}:
              Laws.go_no_inprogress(t, True{}, sp)
            case False{}:
              Laws.go_no_inprogress(t, True{}, sp)
        case M.EPointer{i, n}:
          match sp:
            case True{}:
              Laws.go_no_inprogress(t, sh, True{})
            case False{}:
              Laws.go_no_inprogress(t, sh, True{})
        case M.EResize{i, w, finished}:
          match finished:
            case True{}:
              Laws.go_no_inprogress(t, sh, sp)
            case False{}:
              Laws.go_no_inprogress(t, sh, sp)

def Laws.go_inprogress_le(xs, sh, sp, sr):
  match xs:
    case M.VNil{}:
      Unit{}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.go_inprogress_le(t, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.go_inprogress_le(t, sh, sp, sr)
        case M.EOther{n}:
          Laws.go_inprogress_le(t, sh, sp, sr)
        case M.EHover{i, n}:
          match sh:
            case True{}:
              Laws.go_inprogress_le(t, True{}, sp, sr)
            case False{}:
              Laws.go_inprogress_le(t, True{}, sp, sr)
        case M.EPointer{i, n}:
          match sp:
            case True{}:
              Laws.go_inprogress_le(t, sh, True{}, sr)
            case False{}:
              Laws.go_inprogress_le(t, sh, True{}, sr)
        case M.EResize{i, w, finished}:
          match finished:
            case True{}:
              %Laws.go_no_inprogress(t, sh, sp) : M.le_rel(_, 1n)
              Unit{}
            case False{}:
              match sr:
                case True{}:
                  %Laws.go_no_inprogress(t, sh, sp) : M.le_rel(_, 1n)
                  Unit{}
                case False{}:
                  %Laws.go_no_inprogress(t, sh, sp) : M.le_rel(Nat.add(1n, _), 1n)
                  Unit{}

def Laws.coalesce_at_most_one_inprogress(xs):
  Laws.go_inprogress_le(xs, False{}, False{}, False{})

def Laws.go_finished(xs, sh, sp, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          Laws.go_finished(t, sh, sp, sr)
        case M.EWheel{i, d}:
          Laws.go_finished(t, sh, sp, sr)
        case M.EOther{n}:
          Laws.go_finished(t, sh, sp, sr)
        case M.EHover{i, n}:
          match sh:
            case True{}:
              Laws.go_finished(t, True{}, sp, sr)
            case False{}:
              Laws.go_finished(t, True{}, sp, sr)
        case M.EPointer{i, n}:
          match sp:
            case True{}:
              Laws.go_finished(t, sh, True{}, sr)
            case False{}:
              Laws.go_finished(t, sh, True{}, sr)
        case M.EResize{i, w, finished}:
          match finished:
            case True{}:
              %Laws.go_finished(t, sh, sp, True{}) : {Nat.add(1n, M.count_finished(M.go(t, sh, sp, True{}))) == Nat.add(1n, _) : Nat}
              {==}
            case False{}:
              match sr:
                case True{}:
                  Laws.go_finished(t, sh, sp, True{})
                case False{}:
                  Laws.go_finished(t, sh, sp, True{})

def Laws.coalesce_preserves_finished(xs):
  Laws.go_finished(xs, False{}, False{}, False{})

def Laws.go_segment_sum(xs, sh, sp, sr):
  match xs:
    case M.VNil{}:
      {==}
    case M.VCons{h, +t}:
      match h:
        case M.EClick{i, n}:
          {==}
        case M.EWheel{i, d}:
          %Laws.go_segment_sum(t, sh, sp, sr) : {M.sum_add(d, M.segment_sum(M.go(t, sh, sp, sr))) == M.sum_add(d, _) : Nat}
          {==}
        case M.EOther{n}:
          Laws.go_segment_sum(t, sh, sp, sr)
        case M.EHover{i, n}:
          match sh:
            case True{}:
              Laws.go_segment_sum(t, True{}, sp, sr)
            case False{}:
              Laws.go_segment_sum(t, True{}, sp, sr)
        case M.EPointer{i, n}:
          match sp:
            case True{}:
              Laws.go_segment_sum(t, sh, True{}, sr)
            case False{}:
              Laws.go_segment_sum(t, sh, True{}, sr)
        case M.EResize{i, w, finished}:
          match finished:
            case True{}:
              Laws.go_segment_sum(t, sh, sp, True{})
            case False{}:
              match sr:
                case True{}:
                  Laws.go_segment_sum(t, sh, sp, True{})
                case False{}:
                  Laws.go_segment_sum(t, sh, sp, True{})

def Laws.coalesce_segment_sum(xs):
  Laws.go_segment_sum(xs, False{}, False{}, False{})
