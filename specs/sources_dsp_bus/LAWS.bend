import Base
import ./model.bend as M

# ===========================================================================
# T-6 laws.  Every law is universally quantified over arbitrary state, values,
# time, and topics (topic-pair laws enumerate all distinct pairs of the
# three-topic abstraction).  Proofs live in PROOF.bend as `def Laws.<name>`.
# ===========================================================================

# ---------------------------------------------------------------------------
# 1. TopicBus state machine
# ---------------------------------------------------------------------------

# `get_data` is exactly the snapshot map lookup (mocks override live).
law bus_get_data_matches_snapshot:
  for +s: M.Bus
  for +t: M.Topic
  {M.get_data(s, t) == M.lookup(t, M.snapshot(s)) : Maybe<&2, Nat>}

# A mock makes its topic read as the mock value.
law bus_mock_shadows_live:
  for +s: M.Bus
  for +t: M.Topic
  for +v: Nat
  {M.get_data(M.set_mock(s, t, v), t) == Some{v} : Maybe<&2, Nat>}

# Setting a mock never destroys the live payload behind it.
law bus_mock_preserves_live:
  for +s: M.Bus
  for +t: M.Topic
  for +v: Nat
  {M.live_at(M.set_mock(s, t, v), t) == M.live_at(s, t) : Maybe<&2, Nat>}

# Clearing a mock exposes the live payload again.
law bus_clear_mock_restores_live:
  for +s: M.Bus
  for +t: M.Topic
  {M.get_data(M.clear_mock(s, t), t) == M.live_at(s, t) : Maybe<&2, Nat>}

# `publish` clears any TTL deadline on that topic.
law bus_publish_clears_ttl:
  for +s: M.Bus
  for +t: M.Topic
  for +v: Nat
  {M.ttl_at(M.publish(s, t, v), t) == None{} : Maybe<&2, Nat>}

# A published value survives a prune at any time (no deadline remains).
law bus_publish_survives_prune:
  for +s: M.Bus
  for +t: M.Topic
  for +v: Nat
  for +now: Nat
  {M.live_at(M.prune_expired(M.publish(s, t, v), now), t) == Some{v} : Maybe<&2, Nat>}

# `publish_with_ttl(Some(0))` clears the TTL.
law bus_publish_with_ttl_zero_clears:
  for +s: M.Bus
  for +t: M.Topic
  for +v: Nat
  for +now: Nat
  {M.ttl_at(M.publish_with_ttl(s, t, v, M.TtlMillis{0n}, now), t) == None{} : Maybe<&2, Nat>}

# `publish_with_ttl(None)` also clears the TTL.
law bus_publish_with_ttl_none_clears:
  for +s: M.Bus
  for +t: M.Topic
  for +v: Nat
  for +now: Nat
  {M.ttl_at(M.publish_with_ttl(s, t, v, M.TtlNone{}, now), t) == None{} : Maybe<&2, Nat>}

# Pruning removes precisely the live entries whose deadline has expired and
# leaves every other live entry untouched, whatever the topic.
law bus_prune_only_expired_live:
  for +s: M.Bus
  for +now: Nat
  for +t: M.Topic
  {M.live_at(M.prune_expired(s, now), t)
     == M.prune_slot(M.live_at(s, t), M.ttl_at(s, t), now) : Maybe<&2, Nat>}

# Pruning never reads, removes, or rewrites a mock.
law bus_prune_never_touches_mocks:
  for +s: M.Bus
  for +now: Nat
  for +t: M.Topic
  {M.mock_at(M.prune_expired(s, now), t) == M.mock_at(s, t) : Maybe<&2, Nat>}

# Per-topic isolation: operations on the first topic of every distinct pair do
# not affect the second.  Pairs {{A,B},{B,A},{A,C},{C,A},{B,C},{C,B}} exhaust
# the distinct topic choices of the model.
law bus_publish_isolates_live:
  for +s: M.Bus
  for +p: M.TPair
  for +v: Nat
  {M.live_at(M.publish(s, M.pair_a(p), v), M.pair_b(p))
     == M.live_at(s, M.pair_b(p)) : Maybe<&2, Nat>}

law bus_publish_isolates_ttl:
  for +s: M.Bus
  for +p: M.TPair
  for +v: Nat
  {M.ttl_at(M.publish(s, M.pair_a(p), v), M.pair_b(p))
     == M.ttl_at(s, M.pair_b(p)) : Maybe<&2, Nat>}

law bus_publish_isolates_mock:
  for +s: M.Bus
  for +p: M.TPair
  for +v: Nat
  {M.mock_at(M.publish(s, M.pair_a(p), v), M.pair_b(p))
     == M.mock_at(s, M.pair_b(p)) : Maybe<&2, Nat>}

law bus_set_mock_isolates_live:
  for +s: M.Bus
  for +p: M.TPair
  for +v: Nat
  {M.live_at(M.set_mock(s, M.pair_a(p), v), M.pair_b(p))
     == M.live_at(s, M.pair_b(p)) : Maybe<&2, Nat>}

law bus_set_mock_isolates_mock:
  for +s: M.Bus
  for +p: M.TPair
  for +v: Nat
  {M.mock_at(M.set_mock(s, M.pair_a(p), v), M.pair_b(p))
     == M.mock_at(s, M.pair_b(p)) : Maybe<&2, Nat>}

law bus_clear_mock_isolates_live:
  for +s: M.Bus
  for +p: M.TPair
  {M.live_at(M.clear_mock(s, M.pair_a(p)), M.pair_b(p))
     == M.live_at(s, M.pair_b(p)) : Maybe<&2, Nat>}

law bus_clear_mock_isolates_mock:
  for +s: M.Bus
  for +p: M.TPair
  {M.mock_at(M.clear_mock(s, M.pair_a(p)), M.pair_b(p))
     == M.mock_at(s, M.pair_b(p)) : Maybe<&2, Nat>}

# ---------------------------------------------------------------------------
# 2. Markdown tasks: parse invariants and toggle involution
# ---------------------------------------------------------------------------

law md_total_equals_len:
  for +xs: List<&2, M.RawLine>
  {M.parsed_total(M.parse(xs)) == M.item_len(M.parsed_items(M.parse(xs))) : Nat}

law md_total_equals_completed_plus_remaining:
  for +xs: List<&2, M.RawLine>
  {M.parsed_total(M.parse(xs))
     == Nat.add(M.parsed_completed(M.parse(xs)), M.parsed_remaining(M.parse(xs))) : Nat}

law md_line_numbers_strictly_increasing:
  for xs: List<&2, M.RawLine>
  M.inc_below(1n, M.parsed_items(M.parse(xs)))

law md_toggle_involution:
  for +n: Nat
  for +xs: List<&2, M.Line>
  {M.toggle_at(n, M.toggle_at(n, xs)) == xs : List<&2, M.Line>}

law md_toggle_preserves_length:
  for +n: Nat
  for +xs: List<&2, M.Line>
  {M.line_len(M.toggle_at(n, xs)) == M.line_len(xs) : Nat}

law md_toggle_preserves_indent:
  for +n: Nat
  for +xs: List<&2, M.Line>
  {M.indent_at(n, M.toggle_at(n, xs)) == M.indent_at(n, xs) : Maybe<&2, Nat>}

law md_toggle_preserves_text:
  for +n: Nat
  for +xs: List<&2, M.Line>
  {M.text_at(n, M.toggle_at(n, xs)) == M.text_at(n, xs) : Maybe<&2, Nat>}

law md_toggle_split_involution:
  for +s: M.Split
  {M.toggle_split(M.toggle_split(s)) == s : M.Split}

law md_toggle_split_preserves_pre:
  for +s: M.Split
  {M.split_pre(M.toggle_split(s)) == M.split_pre(s) : List<&2, M.Line>}

law md_toggle_split_preserves_post:
  for +s: M.Split
  {M.split_post(M.toggle_split(s)) == M.split_post(s) : List<&2, M.Line>}

law md_toggle_split_preserves_indent:
  for +s: M.Split
  {M.target_indent(M.split_target(M.toggle_split(s)))
     == M.target_indent(M.split_target(s)) : Nat}

# Toggling an unchecked task at any position raises `completed` by exactly one.
law md_toggle_unchecked_raises_completed:
  for +pre: List<&2, M.Line>
  for +post: List<&2, M.Line>
  for indent: Nat
  for bullet: M.Bullet
  for text: Nat
  {M.completed_split(M.toggle_split(M.Split{pre, M.Task{indent, bullet, False{}, text}, post}))
     == Nat.add(1n,
       M.completed_split(M.Split{pre, M.Task{indent, bullet, False{}, text}, post})) : Nat}

# Toggling a checked task at any position lowers `completed` by exactly one.
law md_toggle_checked_lowers_completed:
  for +pre: List<&2, M.Line>
  for +post: List<&2, M.Line>
  for indent: Nat
  for bullet: M.Bullet
  for text: Nat
  {Nat.add(1n,
     M.completed_split(M.toggle_split(M.Split{pre, M.Task{indent, bullet, True{}, text}, post})))
     == M.completed_split(M.Split{pre, M.Task{indent, bullet, True{}, text}, post}) : Nat}

# ---------------------------------------------------------------------------
# 3. Single-pass template / secret interpolation
# ---------------------------------------------------------------------------

law interp_identity_literal:
  for +s: M.Str
  for e: M.Env
  {M.interp(Con{M.Lit{s}, Nil{}}, e) == Some{s} : Maybe<&2, M.Str>}

law interp_concatenates_literals:
  for +a: M.Str
  for +b: M.Str
  for e: M.Env
  {M.interp(Con{M.Lit{a}, Con{M.Lit{b}, Nil{}}}, e)
     == Some{M.sappend(a, b)} : Maybe<&2, M.Str>}

# A parameter value is inserted verbatim, even if it itself looks like a
# placeholder: interpolation is a single non-recursive pass.
law interp_param_inserted_verbatim:
  for +v: M.Str
  for p2: Maybe<&2, M.Str>
  for s1: Maybe<&2, M.Str>
  for s2: Maybe<&2, M.Str>
  {M.interp(Con{M.Param{M.K1{}}, Nil{}}, M.Env{Some{v}, p2, s1, s2})
     == Some{v} : Maybe<&2, M.Str>}

law interp_secret_inserted_verbatim:
  for +v: M.Str
  for p1: Maybe<&2, M.Str>
  for p2: Maybe<&2, M.Str>
  for s2: Maybe<&2, M.Str>
  {M.interp(Con{M.Secret{M.K1{}}, Nil{}}, M.Env{p1, p2, Some{v}, s2})
     == Some{v} : Maybe<&2, M.Str>}

# Missing keys are reported cleanly as `None` (never fabricated, never looped).
law interp_missing_param_is_none:
  for +k: M.Key
  {M.interp(Con{M.Param{k}, Nil{}},
      M.Env{None{}, None{}, None{}, None{}}) == None{} : Maybe<&2, M.Str>}

law interp_missing_secret_is_none:
  for +k: M.Key
  {M.interp(Con{M.Secret{k}, Nil{}},
      M.Env{None{}, None{}, None{}, None{}}) == None{} : Maybe<&2, M.Str>}

law interp_literal_then_missing_is_none:
  for +s: M.Str
  {M.interp(Con{M.Lit{s}, Con{M.Param{M.K2{}}, Nil{}}},
      M.Env{None{}, None{}, None{}, None{}}) == None{} : Maybe<&2, M.Str>}

# ---------------------------------------------------------------------------
# 4. Audio FFT bands, silence, lowest bin, RMS <= peak
# ---------------------------------------------------------------------------

# Output length is `num_bands.max(1)`.
law fft_bands_length:
  for +mags: List<&2, Nat>
  for +n: Nat
  {M.nlen(M.bands(mags, n)) == M.nb(n) : Nat}

# Every band is in [0, 1000] whenever every magnitude is.
law fft_bands_in_range:
  for +mags: List<&2, Nat>
  for +n: Nat
  for h: M.all_le(1000n, mags)
  M.all_le(1000n, M.bands(mags, n))

# Silence (empty or all-zero magnitudes) yields all-zero bands.
law fft_silence_yields_zero_bands:
  for +mags: List<&2, Nat>
  for +n: Nat
  for h: M.all_zero(mags)
  M.all_zero(M.bands(mags, n))

# Zeros are silent too, so `bands` can never be non-zero without input energy.
law fft_empty_magnitudes_are_silent:
  for +n: Nat
  M.all_zero(M.bands(Nil{}, n))

# Band 0 includes the lowest non-DC bin, which is the head of the magnitude
# list (`mags[0]`, i.e. FFT bin 1 in the Rust implementation).
law fft_band_zero_contains_lowest_bin:
  for +m: Nat
  for +rest: List<&2, Nat>
  for +n: Nat
  M.le_rel(m, M.lhead(M.bands(Con{m, rest}, n)))

# RMS <= peak, stated as the equivalent squared inequality
# `sum(s_i^2) <= len * peak^2`.
law fft_rms_le_peak:
  for +xs: List<&2, Nat>
  M.rms_le_peak(xs)
