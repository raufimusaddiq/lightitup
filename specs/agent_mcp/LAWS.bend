import Base
import ./model.bend as M

# CLAIMS for MCP JSON-RPC dispatch, the loopback HTTP Origin/auth guard, and
# the Codemode Levenshtein suggestion metric. Every law below is universally
# quantified over arbitrary ids, methods, origin components and strings; none
# is a single hardcoded ground instance.

# --- MCP JSON-RPC 2.0 dispatch -------------------------------------------

# A notification (no `id`) never produces a response, for every method.
law notification_never_responds:
  for m: M.Method
  {M.is_none_response(M.dispatch(m, M.NoId{})) == True{} : Bool}

# A request carrying an `id` always produces a response, for every method.
law request_always_responds:
  for m: M.Method
  for n: Nat
  {M.is_none_response(M.dispatch(m, M.WithId{n})) == False{} : Bool}

# The response echoes the caller's exact id.
law response_echoes_exact_id:
  for m: M.Method
  for n: Nat
  {M.response_id(M.dispatch(m, M.WithId{n})) == Some{n} : Maybe<Nat>}

# An unknown method is a JSON-RPC method-not-found error.
law unknown_method_error_code:
  for n: Nat
  {M.response_code(M.dispatch(M.MUnknown{}, M.WithId{n})) == M.Err32601{} : M.RpcCode}

# A `notifications/*` method that carries an `id` is a request, not a
# notification: it must be answered, and it is not a known method.
law notification_method_with_id_is_answered_as_error:
  for n: Nat
  {M.response_code(M.dispatch(M.MNotification{}, M.WithId{n})) == M.Err32601{} : M.RpcCode}

# Every response that is emitted declares `"jsonrpc": "2.0"`.
law every_response_declares_jsonrpc_2:
  for m: M.Method
  for i: M.Id
  {M.response_jsonrpc(M.dispatch(m, i)) == "2.0" : String}

# --- MCP HTTP loopback Origin guard --------------------------------------

# Every loopback origin with a valid scheme, port and tail is accepted.
law loopback_origins_accepted:
  for s: M.GoodScheme
  for h: M.GoodHost
  for p: M.GoodPort
  {M.origin_ok(M.Origin{M.scheme_of_good(s), M.host_of_good(h),
                        M.port_of_good(p), M.tail_of_good(M.TClean{})}) == True{} : Bool}

# Any non-loopback host is rejected, whatever the scheme, port and tail are.
# This covers localhost.attacker.com, 127.0.0.1.attacker.com,
# [::1].attacker.com, [::1, evil.com, evil.com\@localhost, user@localhost and
# lookalikes in one universal statement.
law non_loopback_origins_rejected:
  for b: M.BadHost
  for s: M.Scheme
  for p: M.Port
  for t: M.Tail
  {M.origin_ok(M.Origin{s, M.host_of_bad(b), p, t}) == False{} : Bool}

# Non-http(s) schemes (e.g. javascript://localhost) are rejected.
law non_http_schemes_rejected:
  for s: M.BadScheme
  for h: M.Host
  for p: M.Port
  for t: M.Tail
  {M.origin_ok(M.Origin{M.scheme_of_bad(s), h, p, t}) == False{} : Bool}

# A path, query, fragment, backslash or userinfo tail is rejected.
law dirty_origin_tails_rejected:
  for s: M.Scheme
  for h: M.Host
  for p: M.Port
  for t: M.BadTail
  {M.origin_ok(M.Origin{s, h, p, M.tail_of_bad(t)}) == False{} : Bool}

# An alphabetical, overflowing or empty port is rejected.
law invalid_origin_ports_rejected:
  for s: M.Scheme
  for h: M.Host
  for p: M.BadPort
  for t: M.Tail
  {M.origin_ok(M.Origin{s, h, M.port_of_bad(p), t}) == False{} : Bool}

# --- Codemode Levenshtein metric -----------------------------------------

# Identity: every string is at distance zero from itself.
law levenshtein_identity:
  for a: M.Str
  {M.lev(a, a) == 0n : Nat}

# Positivity: distinct strings are strictly further than zero apart.
law levenshtein_positive_when_distinct:
  for a: M.Str
  for b: M.Str
  {Bool.pick(Bool, M.str_eq(a, b), True{}, Nat.is_lt(0n, M.lev(a, b))) == True{} : Bool}

# Symmetry.
law levenshtein_symmetric:
  for a: M.Str
  for b: M.Str
  {M.lev(a, b) == M.lev(b, a) : Nat}

# Triangle inequality.
law levenshtein_triangle:
  for a: M.Str
  for b: M.Str
  for c: M.Str
  {Nat.is_le(M.lev(a, c), Nat.add(M.lev(a, b), M.lev(b, c))) == True{} : Bool}

# Suggestion threshold on Nat: a hint is offered exactly when the best
# distance is at most three, for every Nat.
law suggests_iff_at_most_three:
  for n: Nat
  {M.suggests(n) == Nat.is_le(n, 3n) : Bool}

# Every distance in 0n..=3n is accepted.
law suggests_accepts_0_to_3:
  for t: M.AtMostThree
  {M.suggests(M.rank_of(t)) == True{} : Bool}

# Every distance of the form 4n + k is rejected, for every k: Nat.
law suggests_rejects_above_three:
  for k: Nat
  {M.suggests(Nat.add(4n, k)) == False{} : Bool}

# --- MCP HTTP Bearer auth gate -------------------------------------------

# A bad Origin is 403 regardless of the Authorization header.
law bad_origin_is_403:
  for a: M.AuthHeader
  {M.gate_status(M.gate(M.OHInvalid{}, a)) == 403n : Nat}

law bad_origin_beats_valid_token:
  for a: M.AuthHeader
  {M.gate(M.OHInvalid{}, a) == M.GateForbidden{} : M.Gate}

# With a permitted Origin, a missing or wrong Bearer token is 401.
law missing_bearer_is_401:
  for o: M.PermittedOrigin
  {M.gate_status(M.gate(M.origin_of(o), M.AuthMissing{})) == 401n : Nat}

law wrong_bearer_is_401:
  for o: M.PermittedOrigin
  {M.gate_status(M.gate(M.origin_of(o), M.AuthWrong{})) == 401n : Nat}

# With a permitted Origin (present valid, or absent for non-browser clients)
# and the exact Bearer token, the request is 200.
law permitted_request_is_200:
  for o: M.PermittedOrigin
  {M.gate_status(M.gate(M.origin_of(o), M.AuthExact{})) == 200n : Nat}
