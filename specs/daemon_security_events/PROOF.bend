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

def Laws.grant_monotone(g, w, c):
  match w c:
    case M.W1{} M.GRead{}:
      {==}
    case M.W1{} M.GNet{}:
      {==}
    case M.W1{} M.GExec{}:
      {==}
    case M.W2{} M.GRead{}:
      {==}
    case M.W2{} M.GNet{}:
      {==}
    case M.W2{} M.GExec{}:
      {==}

def Laws.grant_idempotent(g, w, c):
  match w c:
    case M.W1{} M.GRead{}:
      {==}
    case M.W1{} M.GNet{}:
      {==}
    case M.W1{} M.GExec{}:
      {==}
    case M.W2{} M.GRead{}:
      {==}
    case M.W2{} M.GNet{}:
      {==}
    case M.W2{} M.GExec{}:
      {==}

def Laws.grant_isolated(g, c):
  {==}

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

def Laws.bundle_import_atomic_bad():
  {==}

def Laws.bundle_import_atomic_bad_drive():
  {==}

def Laws.bundle_import_commits_good():
  {==}


# ===== 4. Coalescing =======================================================

def Laws.scan_or(xs, h1, p1, r1, h2, p2, r2):
  match xs:
    case Nil{}:
      {==}
    case M.EWheel{d} <> t:
      %Laws.scan_or(t, h1, p1, r1, h2, p2, r2) : {M.EWheel{d} <> M.scan(t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2)) == M.EWheel{d} <> _ : List<M.Ev>}
      {==}
    case M.EClick{n} <> t:
      %Laws.scan_or(t, h1, p1, r1, h2, p2, r2) : {M.EClick{n} <> M.scan(t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2)) == M.EClick{n} <> _ : List<M.Ev>}
      {==}
    case M.EOther{n} <> t:
      %Laws.scan_or(t, h1, p1, r1, h2, p2, r2) : {M.EOther{n} <> M.scan(t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2)) == M.EOther{n} <> _ : List<M.Ev>}
      {==}
    case M.EDrop{} <> t:
      %Laws.scan_or(t, h1, p1, r1, h2, p2, r2) : {M.EDrop{} <> M.scan(t, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2)) == M.EDrop{} <> _ : List<M.Ev>}
      {==}
    case M.EHover{n} <> t:
      match h1 h2:
        case True{} True{}:
          %Laws.scan_or(t, True{}, p1, r1, True{}, p2, r2) : {M.EDrop{} <> M.scan(t, True{}, Bool.or(p1, p2), Bool.or(r1, r2)) == M.EDrop{} <> _ : List<M.Ev>}
          {==}
        case True{} False{}:
          %Laws.scan_or(t, True{}, p1, r1, False{}, p2, r2) : {M.EDrop{} <> M.scan(t, True{}, Bool.or(p1, p2), Bool.or(r1, r2)) == M.EDrop{} <> _ : List<M.Ev>}
          {==}
        case False{} True{}:
          %Laws.scan_or(t, True{}, p1, r1, True{}, p2, r2) : {M.EDrop{} <> M.scan(t, True{}, Bool.or(p1, p2), Bool.or(r1, r2)) == M.EDrop{} <> _ : List<M.Ev>}
          {==}
        case False{} False{}:
          %Laws.scan_or(t, True{}, p1, r1, True{}, p2, r2) : {M.EHover{n} <> M.scan(t, True{}, Bool.or(p1, p2), Bool.or(r1, r2)) == M.EHover{n} <> _ : List<M.Ev>}
          {==}
    case M.EPointer{n} <> t:
      match p1 p2:
        case True{} True{}:
          %Laws.scan_or(t, h1, True{}, r1, h2, True{}, r2) : {M.EDrop{} <> M.scan(t, Bool.or(h1, h2), True{}, Bool.or(r1, r2)) == M.EDrop{} <> _ : List<M.Ev>}
          {==}
        case True{} False{}:
          %Laws.scan_or(t, h1, True{}, r1, h2, False{}, r2) : {M.EDrop{} <> M.scan(t, Bool.or(h1, h2), True{}, Bool.or(r1, r2)) == M.EDrop{} <> _ : List<M.Ev>}
          {==}
        case False{} True{}:
          %Laws.scan_or(t, h1, True{}, r1, h2, True{}, r2) : {M.EDrop{} <> M.scan(t, Bool.or(h1, h2), True{}, Bool.or(r1, r2)) == M.EDrop{} <> _ : List<M.Ev>}
          {==}
        case False{} False{}:
          %Laws.scan_or(t, h1, True{}, r1, h2, True{}, r2) : {M.EPointer{n} <> M.scan(t, Bool.or(h1, h2), True{}, Bool.or(r1, r2)) == M.EPointer{n} <> _ : List<M.Ev>}
          {==}
    case M.EResize{w, f} <> t:
      match r1 r2:
        case True{} True{}:
          %Laws.scan_or(t, h1, p1, True{}, h2, p2, True{}) : {M.EDrop{} <> M.scan(t, Bool.or(h1, h2), Bool.or(p1, p2), True{}) == M.EDrop{} <> _ : List<M.Ev>}
          {==}
        case True{} False{}:
          %Laws.scan_or(t, h1, p1, True{}, h2, p2, False{}) : {M.EDrop{} <> M.scan(t, Bool.or(h1, h2), Bool.or(p1, p2), True{}) == M.EDrop{} <> _ : List<M.Ev>}
          {==}
        case False{} True{}:
          %Laws.scan_or(t, h1, p1, True{}, h2, p2, True{}) : {M.EDrop{} <> M.scan(t, Bool.or(h1, h2), Bool.or(p1, p2), True{}) == M.EDrop{} <> _ : List<M.Ev>}
          {==}
        case False{} False{}:
          %Laws.scan_or(t, h1, p1, True{}, h2, p2, True{}) : {M.EResize{w, f} <> M.scan(t, Bool.or(h1, h2), Bool.or(p1, p2), True{}) == M.EResize{w, f} <> _ : List<M.Ev>}
          {==}

def Laws.coalesce_idempotent(xs):
  %Laws.scan_or(xs, False{}, False{}, False{}, False{}, False{}, False{}) : {_ == M.scan(xs, False{}, False{}, False{}) : List<M.Ev>}
  {==}

def Laws.le_succ(a, n, ih):
  match a n:
    case 0n _:
      Unit{}
    case 1n+ap 0n:
      match ih:
    case 1n+ap 1n+np:
      Laws.le_succ(ap, np, ih)

def Laws.scan_len_le(xs, hb, pb, rb):
  match xs:
    case Nil{}:
      Unit{}
    case M.EHover{n} <> t:
      match hb:
        case True{}:
          Laws.scan_len_le(t, True{}, pb, rb)
        case False{}:
          Laws.scan_len_le(t, True{}, pb, rb)
    case M.EPointer{n} <> t:
      match pb:
        case True{}:
          Laws.scan_len_le(t, hb, True{}, rb)
        case False{}:
          Laws.scan_len_le(t, hb, True{}, rb)
    case M.EResize{w, f} <> t:
      match rb:
        case True{}:
          Laws.scan_len_le(t, hb, pb, True{})
        case False{}:
          Laws.scan_len_le(t, hb, pb, True{})
    case M.EWheel{d} <> t:
      Laws.scan_len_le(t, hb, pb, rb)
    case M.EClick{n} <> t:
      Laws.scan_len_le(t, hb, pb, rb)
    case M.EOther{n} <> t:
      Laws.scan_len_le(t, hb, pb, rb)
    case M.EDrop{} <> t:
      Laws.scan_len_le(t, hb, pb, rb)

def Laws.le_refl(n):
  match n:
    case 0n:
      Unit{}
    case 1n+p:
      Laws.le_refl(p)

def Laws.coalesce_len_le(xs):
  Laws.scan_len_le(xs, False{}, False{}, False{})

def Laws.scan_wheel_total(xs, hb, pb, rb):
  match xs:
    case Nil{}:
      {==}
    case M.EWheel{d} <> t:
      %Laws.scan_wheel_total(t, hb, pb, rb) : {Nat.add(d, M.wheel_total(t)) == Nat.add(d, _) : Nat}
      {==}
    case M.EClick{n} <> t:
      Laws.scan_wheel_total(t, hb, pb, rb)
    case M.EHover{n} <> t:
      match hb:
        case True{}:
          Laws.scan_wheel_total(t, True{}, pb, rb)
        case False{}:
          Laws.scan_wheel_total(t, True{}, pb, rb)
    case M.EPointer{n} <> t:
      match pb:
        case True{}:
          Laws.scan_wheel_total(t, hb, True{}, rb)
        case False{}:
          Laws.scan_wheel_total(t, hb, True{}, rb)
    case M.EResize{w, f} <> t:
      match rb:
        case True{}:
          Laws.scan_wheel_total(t, hb, pb, True{})
        case False{}:
          Laws.scan_wheel_total(t, hb, pb, True{})
    case M.EOther{n} <> t:
      Laws.scan_wheel_total(t, hb, pb, rb)
    case M.EDrop{} <> t:
      Laws.scan_wheel_total(t, hb, pb, rb)

def Laws.coalesce_wheel_total(xs):
  Laws.scan_wheel_total(xs, False{}, False{}, False{})

def Laws.scan_clicks(xs, hb, pb, rb):
  match xs:
    case Nil{}:
      {==}
    case M.EClick{n} <> t:
      %Laws.scan_clicks(t, hb, pb, rb) : {n <> M.clicks(t) == n <> _ : List<Nat>}
      {==}
    case M.EWheel{d} <> t:
      Laws.scan_clicks(t, hb, pb, rb)
    case M.EHover{n} <> t:
      match hb:
        case True{}:
          Laws.scan_clicks(t, True{}, pb, rb)
        case False{}:
          Laws.scan_clicks(t, True{}, pb, rb)
    case M.EPointer{n} <> t:
      match pb:
        case True{}:
          Laws.scan_clicks(t, hb, True{}, rb)
        case False{}:
          Laws.scan_clicks(t, hb, True{}, rb)
    case M.EResize{w, f} <> t:
      match rb:
        case True{}:
          Laws.scan_clicks(t, hb, pb, True{})
        case False{}:
          Laws.scan_clicks(t, hb, pb, True{})
    case M.EOther{n} <> t:
      Laws.scan_clicks(t, hb, pb, rb)
    case M.EDrop{} <> t:
      Laws.scan_clicks(t, hb, pb, rb)

def Laws.coalesce_click_subsequence(xs):
  Laws.scan_clicks(xs, False{}, False{}, False{})

def Laws.scan_no_hover_when_seen(xs, pb, rb):
  match xs:
    case Nil{}:
      {==}
    case M.EHover{n} <> t:
      Laws.scan_no_hover_when_seen(t, pb, rb)
    case M.EPointer{n} <> t:
      match pb:
        case True{}:
          Laws.scan_no_hover_when_seen(t, True{}, rb)
        case False{}:
          Laws.scan_no_hover_when_seen(t, True{}, rb)
    case M.EResize{w, f} <> t:
      match rb:
        case True{}:
          Laws.scan_no_hover_when_seen(t, pb, True{})
        case False{}:
          Laws.scan_no_hover_when_seen(t, pb, True{})
    case M.EWheel{d} <> t:
      Laws.scan_no_hover_when_seen(t, pb, rb)
    case M.EClick{n} <> t:
      Laws.scan_no_hover_when_seen(t, pb, rb)
    case M.EOther{n} <> t:
      Laws.scan_no_hover_when_seen(t, pb, rb)
    case M.EDrop{} <> t:
      Laws.scan_no_hover_when_seen(t, pb, rb)

def Laws.scan_hover_le_one(xs, pb, rb):
  match xs:
    case Nil{}:
      Unit{}
    case M.EHover{n} <> t:
      %Laws.scan_no_hover_when_seen(t, pb, rb) : M.le_rel(Nat.add(1n, _), 1n)
      Unit{}
    case M.EPointer{n} <> t:
      match pb:
        case True{}:
          Laws.scan_hover_le_one(t, True{}, rb)
        case False{}:
          Laws.scan_hover_le_one(t, True{}, rb)
    case M.EResize{w, f} <> t:
      match rb:
        case True{}:
          Laws.scan_hover_le_one(t, pb, True{})
        case False{}:
          Laws.scan_hover_le_one(t, pb, True{})
    case M.EWheel{d} <> t:
      Laws.scan_hover_le_one(t, pb, rb)
    case M.EClick{n} <> t:
      Laws.scan_hover_le_one(t, pb, rb)
    case M.EOther{n} <> t:
      Laws.scan_hover_le_one(t, pb, rb)
    case M.EDrop{} <> t:
      Laws.scan_hover_le_one(t, pb, rb)

def Laws.coalesce_at_most_one_hover(xs):
  Laws.scan_hover_le_one(xs, False{}, False{})

def Laws.scan_no_pointer_when_seen(xs, hb, rb):
  match xs:
    case Nil{}:
      {==}
    case M.EPointer{n} <> t:
      Laws.scan_no_pointer_when_seen(t, hb, rb)
    case M.EHover{n} <> t:
      match hb:
        case True{}:
          Laws.scan_no_pointer_when_seen(t, True{}, rb)
        case False{}:
          Laws.scan_no_pointer_when_seen(t, True{}, rb)
    case M.EResize{w, f} <> t:
      match rb:
        case True{}:
          Laws.scan_no_pointer_when_seen(t, hb, True{})
        case False{}:
          Laws.scan_no_pointer_when_seen(t, hb, True{})
    case M.EWheel{d} <> t:
      Laws.scan_no_pointer_when_seen(t, hb, rb)
    case M.EClick{n} <> t:
      Laws.scan_no_pointer_when_seen(t, hb, rb)
    case M.EOther{n} <> t:
      Laws.scan_no_pointer_when_seen(t, hb, rb)
    case M.EDrop{} <> t:
      Laws.scan_no_pointer_when_seen(t, hb, rb)

def Laws.scan_pointer_le_one(xs, hb, rb):
  match xs:
    case Nil{}:
      Unit{}
    case M.EPointer{n} <> t:
      %Laws.scan_no_pointer_when_seen(t, hb, rb) : M.le_rel(Nat.add(1n, _), 1n)
      Unit{}
    case M.EHover{n} <> t:
      match hb:
        case True{}:
          Laws.scan_pointer_le_one(t, True{}, rb)
        case False{}:
          Laws.scan_pointer_le_one(t, True{}, rb)
    case M.EResize{w, f} <> t:
      match rb:
        case True{}:
          Laws.scan_pointer_le_one(t, hb, True{})
        case False{}:
          Laws.scan_pointer_le_one(t, hb, True{})
    case M.EWheel{d} <> t:
      Laws.scan_pointer_le_one(t, hb, rb)
    case M.EClick{n} <> t:
      Laws.scan_pointer_le_one(t, hb, rb)
    case M.EOther{n} <> t:
      Laws.scan_pointer_le_one(t, hb, rb)
    case M.EDrop{} <> t:
      Laws.scan_pointer_le_one(t, hb, rb)

def Laws.coalesce_at_most_one_pointer(xs):
  Laws.scan_pointer_le_one(xs, False{}, False{})

def Laws.scan_no_inprogress_when_seen(xs, hb, pb):
  match xs:
    case Nil{}:
      {==}
    case M.EResize{w, f} <> t:
      Laws.scan_no_inprogress_when_seen(t, hb, pb)
    case M.EHover{n} <> t:
      match hb:
        case True{}:
          Laws.scan_no_inprogress_when_seen(t, True{}, pb)
        case False{}:
          Laws.scan_no_inprogress_when_seen(t, True{}, pb)
    case M.EPointer{n} <> t:
      match pb:
        case True{}:
          Laws.scan_no_inprogress_when_seen(t, hb, True{})
        case False{}:
          Laws.scan_no_inprogress_when_seen(t, hb, True{})
    case M.EWheel{d} <> t:
      Laws.scan_no_inprogress_when_seen(t, hb, pb)
    case M.EClick{n} <> t:
      Laws.scan_no_inprogress_when_seen(t, hb, pb)
    case M.EOther{n} <> t:
      Laws.scan_no_inprogress_when_seen(t, hb, pb)
    case M.EDrop{} <> t:
      Laws.scan_no_inprogress_when_seen(t, hb, pb)

def Laws.scan_inprogress_le_one(xs, hb, pb):
  match xs:
    case Nil{}:
      Unit{}
    case M.EResize{w, f} <> t:
      match f:
        case False{}:
          %Laws.scan_no_inprogress_when_seen(t, hb, pb) : M.le_rel(Nat.add(1n, _), 1n)
          Unit{}
        case True{}:
          %Laws.scan_no_inprogress_when_seen(t, hb, pb) : M.le_rel(_, 1n)
          Unit{}
    case M.EHover{n} <> t:
      match hb:
        case True{}:
          Laws.scan_inprogress_le_one(t, True{}, pb)
        case False{}:
          Laws.scan_inprogress_le_one(t, True{}, pb)
    case M.EPointer{n} <> t:
      match pb:
        case True{}:
          Laws.scan_inprogress_le_one(t, hb, True{})
        case False{}:
          Laws.scan_inprogress_le_one(t, hb, True{})
    case M.EWheel{d} <> t:
      Laws.scan_inprogress_le_one(t, hb, pb)
    case M.EClick{n} <> t:
      Laws.scan_inprogress_le_one(t, hb, pb)
    case M.EOther{n} <> t:
      Laws.scan_inprogress_le_one(t, hb, pb)
    case M.EDrop{} <> t:
      Laws.scan_inprogress_le_one(t, hb, pb)

def Laws.coalesce_at_most_one_inprogress(xs):
  Laws.scan_inprogress_le_one(xs, False{}, False{})

# ===== end
