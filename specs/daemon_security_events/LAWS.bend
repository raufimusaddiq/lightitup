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

# Approving a capability makes it granted (grant monotonicity).
law grant_monotone:
  for g: M.GrantList
  for w: M.Wid
  for c: M.GCap
  {M.has(M.GCons{w, c, g}, w, c) == True{} : Bool}

# Approving the same capability twice == approving it once (idempotence).
law grant_idempotent:
  for g: M.GrantList
  for w: M.Wid
  for c: M.GCap
  {M.has(M.GCons{w, c, M.GCons{w, c, g}}, w, c) == M.has(M.GCons{w, c, g}, w, c) : Bool}

# Grants are isolated per widget: approving W1 does not grant W2.
law grant_isolated:
  for g: M.GrantList
  for c: M.GCap
  {M.has(M.GCons{M.W1{}, c, g}, M.W2{}, c) == M.has(g, M.W2{}, c) : Bool}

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

law bundle_import_atomic_bad:
  {M.bundle_writes([M.PSafe{}, M.PParent{}, M.PSafe{}]) == 0n : Nat}

law bundle_import_atomic_bad_drive:
  {M.bundle_writes([M.PSafeNested{}, M.PDrive{}]) == 0n : Nat}

law bundle_import_commits_good:
  {M.bundle_writes([M.PSafe{}, M.PSafeNested{}]) == 2n : Nat}

# ----- 4. Window-event coalescing algebra ----------------------------------

# Two right-to-left scans equal one scan with the saved flags OR-ed together.
law scan_or:
  for xs: List<M.Ev>
  for h1: Bool
  for p1: Bool
  for r1: Bool
  for h2: Bool
  for p2: Bool
  for r2: Bool
  {M.scan(xs, Bool.or(h1, h2), Bool.or(p1, p2), Bool.or(r1, r2))
     == M.scan(M.scan(xs, h1, p1, r1), h2, p2, r2) : List<M.Ev>}

law scan_len_le:
  for xs: List<M.Ev>
  for h: Bool
  for p: Bool
  for r: Bool
  M.le_rel(M.ev_len(M.scan(xs, h, p, r)), M.ev_len(xs))

law le_refl:
  for n: Nat
  M.le_rel(n, n)

# Helper: le_rel is preserved by a successor on the bound.
law le_succ:
  for a: Nat
  for n: Nat
  for ih: M.le_rel(a, n)
  M.le_rel(a, (1n + n : Nat))

law scan_wheel_total:
  for xs: List<M.Ev>
  for h: Bool
  for p: Bool
  for r: Bool
  {M.wheel_total(xs) == M.wheel_total(M.scan(xs, h, p, r)) : Nat}

law scan_clicks:
  for xs: List<M.Ev>
  for h: Bool
  for p: Bool
  for r: Bool
  {M.clicks(xs) == M.clicks(M.scan(xs, h, p, r)) : List<Nat>}

law scan_no_hover_when_seen:
  for xs: List<M.Ev>
  for p: Bool
  for r: Bool
  {0n == M.count_hover(M.scan(xs, True{}, p, r)) : Nat}

law scan_hover_le_one:
  for xs: List<M.Ev>
  for p: Bool
  for r: Bool
  M.le_rel(M.count_hover(M.scan(xs, False{}, p, r)), 1n)

law scan_no_pointer_when_seen:
  for xs: List<M.Ev>
  for h: Bool
  for r: Bool
  {0n == M.count_pointer(M.scan(xs, h, True{}, r)) : Nat}

law scan_pointer_le_one:
  for xs: List<M.Ev>
  for h: Bool
  for r: Bool
  M.le_rel(M.count_pointer(M.scan(xs, h, False{}, r)), 1n)

law scan_no_inprogress_when_seen:
  for xs: List<M.Ev>
  for h: Bool
  for p: Bool
  {0n == M.count_inprogress(M.scan(xs, h, p, True{})) : Nat}

law scan_inprogress_le_one:
  for xs: List<M.Ev>
  for h: Bool
  for p: Bool
  M.le_rel(M.count_inprogress(M.scan(xs, h, p, False{})), 1n)


law coalesce_idempotent:
  for xs: List<M.Ev>
  {M.coalesce(M.coalesce(xs)) == M.coalesce(xs) : List<M.Ev>}

law coalesce_len_le:
  for xs: List<M.Ev>
  M.le_rel(M.ev_len(M.coalesce(xs)), M.ev_len(xs))

law coalesce_wheel_total:
  for xs: List<M.Ev>
  {M.wheel_total(xs) == M.wheel_total(M.coalesce(xs)) : Nat}

law coalesce_click_subsequence:
  for xs: List<M.Ev>
  {M.clicks(xs) == M.clicks(M.coalesce(xs)) : List<Nat>}

law coalesce_at_most_one_hover:
  for xs: List<M.Ev>
  M.le_rel(M.count_hover(M.coalesce(xs)), 1n)

law coalesce_at_most_one_pointer:
  for xs: List<M.Ev>
  M.le_rel(M.count_pointer(M.coalesce(xs)), 1n)

law coalesce_at_most_one_inprogress:
  for xs: List<M.Ev>
  M.le_rel(M.count_inprogress(M.coalesce(xs)), 1n)
