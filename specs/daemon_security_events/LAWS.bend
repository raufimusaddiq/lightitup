import Base
import ./model.bend as M

# ---------------------------------------------------------------------------
# T-2 laws: stated here, proven in PROOF.bend (def Laws.<name>).
# ---------------------------------------------------------------------------

# ----- 1. Policy capability lattice ----------------------------------------

# Strict permits nothing that Balanced permits (Strict <= Balanced).
law policy_strict_le_balanced:
  for c: M.Cap
  for g: Bool
  {Bool.and(M.permits(M.Strict{}, c, g), Bool.not(M.permits(M.Balanced{}, c, g))) == False{} : Bool}

# Balanced permits nothing that Dev permits (Balanced <= Dev).
law policy_balanced_le_dev:
  for c: M.Cap
  for g: Bool
  {Bool.and(M.permits(M.Balanced{}, c, g), Bool.not(M.permits(M.Dev{}, c, g))) == False{} : Bool}

# Dev is fully permissive, including for actions absent from the manifest.
law policy_dev_permissive:
  {Bool.and(M.permits(M.Dev{}, M.UndeclaredAction{}, False{}), M.permits(M.Dev{}, M.CommandRun{}, False{})) == True{} : Bool}

# Adding a grant can only add entitlements; every existing grant is preserved.
law grant_preserves:
  for g: M.GrantList
  for w: M.Wid
  for c: M.GCap
  for w2: M.Wid
  for c2: M.GCap
  {M.has(M.GCons{w, c, g}, w2, c2)
     == Bool.or(M.has(g, w2, c2), Bool.and(M.wid_eq(w, w2), M.cap_eq(c, c2))) : Bool}

# Approving a capability makes it granted (grant monotonicity).
law grant_monotone:
  for g: M.GrantList
  for w: M.Wid
  for c: M.GCap
  {M.has(M.GCons{w, c, g}, w, c) == True{} : Bool}

# Approving the same capability twice == approving it once, for every query.
law grant_idempotent:
  for g: M.GrantList
  for w: M.Wid
  for c: M.GCap
  for +w2: M.Wid
  for +c2: M.GCap
  {M.has(M.GCons{w, c, M.GCons{w, c, g}}, w2, c2) == M.has(M.GCons{w, c, g}, w2, c2) : Bool}

# Grants are isolated per widget: approving W1 does not grant W2, at any cap.
law grant_isolated_w1:
  for g: M.GrantList
  for c1: M.GCap
  for c2: M.GCap
  {M.has(M.GCons{M.W1{}, c1, g}, M.W2{}, c2) == M.has(g, M.W2{}, c2) : Bool}

law grant_isolated_w2:
  for g: M.GrantList
  for c1: M.GCap
  for c2: M.GCap
  {M.has(M.GCons{M.W2{}, c1, g}, M.W1{}, c2) == M.has(g, M.W1{}, c2) : Bool}

# Helper algebra for the grant proofs.
law bool_or_idem:
  for a: Bool
  for b: Bool
  {Bool.or(Bool.or(a, b), b) == Bool.or(a, b) : Bool}

law bool_or_true:
  for a: Bool
  {Bool.or(a, True{}) == True{} : Bool}

law bool_or_false:
  for a: Bool
  {Bool.or(a, False{}) == a : Bool}

law wid_eq_refl:
  for w: M.Wid
  {M.wid_eq(w, w) == True{} : Bool}

law cap_eq_refl:
  for c: M.GCap
  {M.cap_eq(c, c) == True{} : Bool}

# ----- 2. Loopback Origin & webhook state machine --------------------------

law origin_accepts_local4:
  {M.origin_loopback(M.OLocal4{}) == True{} : Bool}

law origin_accepts_local6:
  {M.origin_loopback(M.OLocal6{}) == True{} : Bool}

law origin_accepts_localname:
  {M.origin_loopback(M.OLocalName{}) == True{} : Bool}

# Strict authority check: localhost.attacker.com / 127.0.0.1.attacker.com.
law origin_rejects_lookalike4:
  {M.origin_loopback(M.OLook4{}) == False{} : Bool}

law origin_rejects_lookalikename:
  {M.origin_loopback(M.OLookName{}) == False{} : Bool}

law origin_rejects_foreign:
  {M.origin_loopback(M.OForeign{}) == False{} : Bool}

law origin_rejects_malformed:
  {M.origin_loopback(M.OMalformed{}) == False{} : Bool}

# Precedence: malformed -> 400 regardless of everything else.
law webhook_malformed_first:
  for o: M.Origin
  for a: Bool
  for p: Bool
  for pa: Bool
  for j: Bool
  {M.status_code(M.webhook(True{}, o, a, p, pa, j)) == 400n : Nat}

# Bad Origin -> 403 ahead of auth/method/path/JSON.
law webhook_origin_before_auth:
  for a: Bool
  for p: Bool
  for pa: Bool
  for j: Bool
  {M.status_code(M.webhook(False{}, M.OLook4{}, a, p, pa, j)) == 403n : Nat}

# Missing auth -> 401 ahead of method/path/JSON.
law webhook_auth_before_method:
  for p: Bool
  for pa: Bool
  for j: Bool
  {M.status_code(M.webhook(False{}, M.OLocal4{}, False{}, p, pa, j)) == 401n : Nat}

# Non-POST -> 405 ahead of path/JSON.
law webhook_method_before_path:
  for pa: Bool
  for j: Bool
  {M.status_code(M.webhook(False{}, M.OLocal4{}, True{}, False{}, pa, j)) == 405n : Nat}

# Bad path -> 404 ahead of JSON.
law webhook_path_before_json:
  for j: Bool
  {M.status_code(M.webhook(False{}, M.OLocal4{}, True{}, True{}, False{}, j)) == 404n : Nat}

# Bad JSON -> 400 when everything else passed.
law webhook_bad_json:
  {M.status_code(M.webhook(False{}, M.OLocal4{}, True{}, True{}, True{}, False{})) == 400n : Nat}

# All checks pass -> 200 OK.
law webhook_ok:
  {M.status_code(M.webhook(False{}, M.OLocal4{}, True{}, True{}, True{}, True{})) == 200n : Nat}

# WebhookPush exists iff the response is 200 OK.
law webhook_push_iff_ok:
  for v: M.Verdict
  {M.has_push(v) == M.is_ok(v) : Bool}

# ----- 3. Bundle path confinement & import atomicity -----------------------

law bundle_accepts_safe:
  {M.path_ok(M.PSafe{}) == True{} : Bool}

law bundle_accepts_nested:
  {M.path_ok(M.PSafeNested{}) == True{} : Bool}

law bundle_rejects_parent:
  {M.path_ok(M.PParent{}) == False{} : Bool}

law bundle_rejects_inner_parent:
  {M.path_ok(M.PParentInner{}) == False{} : Bool}

law bundle_rejects_leading_slash:
  {M.path_ok(M.PLeadingSlash{}) == False{} : Bool}

law bundle_rejects_leading_backslash:
  {M.path_ok(M.PLeadingBackslash{}) == False{} : Bool}

law bundle_rejects_drive:
  {M.path_ok(M.PDrive{}) == False{} : Bool}

law bundle_rejects_empty:
  {M.path_ok(M.PEmpty{}) == False{} : Bool}

law bundle_rejects_dot:
  {M.path_ok(M.PDot{}) == False{} : Bool}

# Export and import agree on path/size acceptance for every entry.
law bundle_import_export_agree:
  for p: M.RelPath
  for s: Nat
  for l: Nat
  {M.import_accepts(p, s, l) == M.export_accepts(p, s, l) : Bool}

# A size just over the limit is rejected.
law bundle_size_over_limit:
  for l: Nat
  {M.export_accepts(M.PSafe{}, (1n + l : Nat), l) == False{} : Bool}

# Import validation is atomic: any bad entry means zero writes.
# Helper: n + 1 is never <= n.
law nat_succ_not_le:
  for n: Nat
  {Nat.is_le((1n + n : Nat), n) == False{} : Bool}

# Import validation is atomic: any invalid path or oversized entry means zero
# writes, wherever it appears in the archive.
law import_atomic:
  for xs: M.Entries
  for +limit: Nat
  for h: {M.all_validity(xs, limit) == M.Invalid{} : M.Validity}
  {M.import_writes(xs, limit) == 0n : Nat}

law import_commits_valid:
  for xs: M.Entries
  for +limit: Nat
  for h: {M.all_validity(xs, limit) == M.Valid{} : M.Validity}
  {M.import_writes(xs, limit) == M.entries_len(xs) : Nat}

law combine_validity_invalid:
  for v: M.Validity
  {M.combine_validity(v, M.Invalid{}) == M.Invalid{} : M.Validity}

law all_validity_tail_invalid:
  for p: M.RelPath
  for s: Nat
  for tail: M.Entries
  for +limit: Nat
  for h: {M.all_validity(tail, limit) == M.Invalid{} : M.Validity}
  {M.all_validity(M.ECons{M.Entry{p, s}, tail}, limit) == M.Invalid{} : M.Validity}

law size_validity_succ:
  for l: Nat
  {M.size_validity((1n + l : Nat), l) == M.Invalid{} : M.Validity}

law import_atomic_bad_parent:
  for s: Nat
  for tail: M.Entries
  for +limit: Nat
  {M.import_writes(M.ECons{M.Entry{M.PParent{}, s}, tail}, limit) == 0n : Nat}

law import_atomic_bad_inner_parent:
  for s: Nat
  for tail: M.Entries
  for +limit: Nat
  {M.import_writes(M.ECons{M.Entry{M.PParentInner{}, s}, tail}, limit) == 0n : Nat}

law import_atomic_bad_leading_slash:
  for s: Nat
  for tail: M.Entries
  for +limit: Nat
  {M.import_writes(M.ECons{M.Entry{M.PLeadingSlash{}, s}, tail}, limit) == 0n : Nat}

law import_atomic_bad_leading_backslash:
  for s: Nat
  for tail: M.Entries
  for +limit: Nat
  {M.import_writes(M.ECons{M.Entry{M.PLeadingBackslash{}, s}, tail}, limit) == 0n : Nat}

law import_atomic_bad_drive:
  for s: Nat
  for tail: M.Entries
  for +limit: Nat
  {M.import_writes(M.ECons{M.Entry{M.PDrive{}, s}, tail}, limit) == 0n : Nat}

law import_atomic_bad_empty:
  for s: Nat
  for tail: M.Entries
  for +limit: Nat
  {M.import_writes(M.ECons{M.Entry{M.PEmpty{}, s}, tail}, limit) == 0n : Nat}

law import_atomic_bad_dot:
  for s: Nat
  for tail: M.Entries
  for +limit: Nat
  {M.import_writes(M.ECons{M.Entry{M.PDot{}, s}, tail}, limit) == 0n : Nat}

law all_validity_oversized_head:
  for l: Nat
  for tail: M.Entries
  {M.all_validity(M.ECons{M.Entry{M.PSafe{}, (1n + l : Nat)}, tail}, l) == M.Invalid{} : M.Validity}

law import_atomic_oversized:
  for l: Nat
  for tail: M.Entries
  {M.import_writes(M.ECons{M.Entry{M.PSafe{}, (1n + l : Nat)}, tail}, l) == 0n : Nat}

# Proof-relevant order helpers for the length bound.
law le_refl:
  for n: Nat
  M.le_rel(n, n)

law le_succ:
  for a: Nat
  for n: Nat
  for ih: M.le_rel(a, n)
  M.le_rel(a, (1n + n : Nat))

law go_combine:
  for xs: M.EvList
  for +h1: Bool
  for +p1: Bool
  for +r1: Bool
  for +h2: Bool
  for +p2: Bool
  for +r2: Bool
  {M.go(xs, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))
     == M.go(M.go(xs, h1, p1, r1), h2, p2, r2) : M.EvList}

law go_len_le:
  for xs: M.EvList
  for +sh: Bool
  for +sp: Bool
  for +sr: Bool
  M.le_rel(M.ev_len(M.go(xs, sh, sp, sr)), M.ev_len(xs))

law go_clicks:
  for xs: M.EvList
  for +sh: Bool
  for +sp: Bool
  for +sr: Bool
  {M.clicks(xs) == M.clicks(M.go(xs, sh, sp, sr)) : List<Nat>}

law go_no_hover:
  for xs: M.EvList
  for +sp: Bool
  for +sr: Bool
  {0n == M.count_hover(M.go(xs, True{}, sp, sr)) : Nat}

law go_hover_le:
  for xs: M.EvList
  for +sh: Bool
  for +sp: Bool
  for +sr: Bool
  M.le_rel(M.count_hover(M.go(xs, sh, sp, sr)), 1n)

law go_no_pointer:
  for xs: M.EvList
  for +sh: Bool
  for +sr: Bool
  {0n == M.count_pointer(M.go(xs, sh, True{}, sr)) : Nat}

law go_pointer_le:
  for xs: M.EvList
  for +sh: Bool
  for +sp: Bool
  for +sr: Bool
  M.le_rel(M.count_pointer(M.go(xs, sh, sp, sr)), 1n)

law go_no_inprogress:
  for xs: M.EvList
  for +sh: Bool
  for +sp: Bool
  {0n == M.count_inprogress(M.go(xs, sh, sp, True{})) : Nat}

law go_inprogress_le:
  for xs: M.EvList
  for +sh: Bool
  for +sp: Bool
  for +sr: Bool
  M.le_rel(M.count_inprogress(M.go(xs, sh, sp, sr)), 1n)

law go_finished:
  for xs: M.EvList
  for +sh: Bool
  for +sp: Bool
  for +sr: Bool
  {M.count_finished(M.go(xs, sh, sp, sr)) == M.count_finished(xs) : Nat}

law go_segment_sum:
  for xs: M.EvList
  for +sh: Bool
  for +sp: Bool
  for +sr: Bool
  {M.segment_sum(M.go(xs, sh, sp, sr)) == M.segment_sum(xs) : Nat}

law coalesce_idempotent:
  for xs: M.EvList
  {M.coalesce(M.coalesce(xs)) == M.coalesce(xs) : M.EvList}

law coalesce_len_le:
  for xs: M.EvList
  M.le_rel(M.ev_len(M.coalesce(xs)), M.ev_len(xs))

law coalesce_click_subsequence:
  for xs: M.EvList
  {M.clicks(xs) == M.clicks(M.coalesce(xs)) : List<Nat>}

law coalesce_at_most_one_hover:
  for xs: M.EvList
  M.le_rel(M.count_hover(M.coalesce(xs)), 1n)

law coalesce_at_most_one_pointer:
  for xs: M.EvList
  M.le_rel(M.count_pointer(M.coalesce(xs)), 1n)

law coalesce_at_most_one_inprogress:
  for xs: M.EvList
  M.le_rel(M.count_inprogress(M.coalesce(xs)), 1n)

law coalesce_preserves_finished:
  for xs: M.EvList
  {M.count_finished(M.coalesce(xs)) == M.count_finished(xs) : Nat}

# Wheel deltas are conserved between two Clicks (the first segment).
law coalesce_segment_sum:
  for xs: M.EvList
  {M.segment_sum(M.coalesce(xs)) == M.segment_sum(xs) : Nat}
