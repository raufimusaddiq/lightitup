import ./model.bend as M

# CLAIMS for the declarative runtime, TSX export rewrite and WebView2 bridge.
# Every law is universally quantified over arbitrary segments, keys, values,
# token streams and ids; none is a single ground instance.

# --- Declarative lookup ---------------------------------------------------

law seg_eq_reflexive:
  for s: M.Seg
  {M.seg_eq(s, s) == True{} : Bool}

law keys_equal_reflexive:
  for k: M.Key
  {M.key_eq(k, k) == True{} : Bool}

# A longer dotted key never equals a strict prefix of itself.
law longer_key_is_distinct:
  for k: M.Key
  for h: M.Seg
  for rest: M.Key
  {M.key_eq(k, M.kapp(k, M.KCon{h, rest})) == False{} : Bool}

law object_field_hit:
  for s: M.Seg
  for v: M.Tree
  for ks: List<&2, M.Seg>
  for vs: List<&2, M.Tree>
  {M.fields_get(Con{s, ks}, Con{v, vs}, s) == v : M.Tree}

law object_field_miss_continues:
  for a: M.Seg
  for b: M.Seg
  for v: M.Tree
  for ks: List<&2, M.Seg>
  for vs: List<&2, M.Tree>
  for h: {M.seg_eq(a, b) == False{} : Bool}
  {M.fields_get(Con{a, ks}, Con{v, vs}, b) == M.fields_get(ks, vs, b) : M.Tree}

law object_field_absent:
  for s: M.Seg
  {M.fields_get(Nil{}, Nil{}, s) == M.TNull{} : M.Tree}

law list_index_zero:
  for v: M.Tree
  for rest: List<&2, M.Tree>
  {M.list_get(Con{v, rest}, 0n) == v : M.Tree}

# Indexing exactly at the length is always out of bounds.
law list_index_out_of_bounds:
  for xs: List<&2, M.Tree>
  {M.list_get(xs, M.list_len(xs)) == M.TNull{} : M.Tree}

# The only non-numeric array segment in the model is rejected.
law non_numeric_index_absent:
  for xs: List<&2, M.Tree>
  {M.segment_item(M.SC{}, xs) == M.TNull{} : M.Tree}

# An empty path leaves any value (object keys, array length, scalars) intact.
law empty_path_is_identity:
  for t: M.Tree
  {M.tree_descend(M.KNil{}, t) == t : M.Tree}

# Descending into a scalar can never produce a nested value.
law scalar_blocks_descent:
  for s: String
  for h: M.Seg
  for rest: M.Key
  {M.tree_descend(M.KCon{h, rest}, M.TStr{s}) == M.TNull{} : M.Tree}

# --- Fallback and single-pass substitution --------------------------------

law fallback_ignored_on_hit:
  for s: String
  for f: M.Fallback
  {M.fill(Some{s}, f) == s : String}

law fallback_used_on_miss:
  for f: M.Fallback
  {M.fill(None{}, f) == M.fb_text(f) : String}

# A miss with no `|` contributes the empty string, for every suffix.
law no_pipe_contributes_empty:
  for s: String
  {String.append(M.fill(None{}, M.FbNone{}), s) == s : String}

# Literal text (even text that looks like a placeholder) is emitted verbatim
# and is never re-scanned; resolvable hole values are likewise inserted as-is.
law literal_passes_through:
  for s: String
  for parts: List<&2, M.Part>
  {M.render_parts(Con{M.PLit{s}, parts}) == String.append(s, M.render_parts(parts)) : String}

law hole_inserts_value_verbatim:
  for v: String
  for f: M.Fallback
  for parts: List<&2, M.Part>
  {M.render_parts(Con{M.PHole{Some{v}, f}, parts})
    == String.append(v, M.render_parts(parts)) : String}

# --- Longest-prefix dotted-key resolution ---------------------------------

law dotted_key_exact:
  for k: M.Key
  for v: M.Tree
  for ctx: M.Ctx
  {M.resolve(M.KNil{}, M.CCons{k, v, ctx}, k) == v : M.Tree}

law deeper_prefix_preferred:
  for n: Nat
  for short: M.Tree
  {M.prefer(M.TNum{n}, short) == M.TNum{n} : M.Tree}

law missing_prefix_falls_back:
  for short: M.Tree
  {M.prefer(M.TNull{}, short) == short : M.Tree}

# A dotted top-level key resolves, then the remaining suffix descends into the
# stored value, even when the shorter prefix does not exist in the context.
law dotted_key_descends_suffix:
  for +k: M.Key
  for +h: M.Seg
  for +v: M.Tree
  {M.resolve(M.KCon{h, M.KNil{}}, M.CCons{k, v, M.CNil{}}, k)
    == M.tree_descend(M.KCon{h, M.KNil{}}, v) : M.Tree}

# --- TSX module-export rewrite -------------------------------------------

law default_export_rewrites:
  for b: String
  {M.rewrite_line(M.LDefault{b}) == M.ODefault{b} : M.OutLine}

law named_export_strips_keyword:
  for b: String
  {M.rewrite_line(M.LNamed{b}) == M.OPlain{b} : M.OutLine}

law plain_line_unchanged:
  for b: String
  {M.rewrite_line(M.LPlain{b}) == M.OPlain{b} : M.OutLine}

law default_output_text:
  for b: String
  {M.out_text(M.rewrite_line(M.LDefault{b}))
    == String.append("globalThis.__widget_default = ", b) : String}

law named_output_text:
  for b: String
  {M.out_text(M.rewrite_line(M.LNamed{b})) == b : String}

law line_count_preserved:
  for ls: List<&2, M.Line>
  {M.out_line_count(M.rewrite_lines(ls)) == M.in_line_count(ls) : Nat}

# --- WebView2 bridge escaping and placement ------------------------------

# After escaping, no raw `<` survives, so no `</script` (any case) or `<!--`
# can be formed inside the injected script block.
law escape_removes_raw_lt:
  for ts: List<&2, M.Tok>
  {M.has_raw_lt(M.escape(ts)) == False{} : Bool}

law placement_head_wins:
  for b: Bool
  {M.placement(M.Html{True{}, b}) == M.PHead{} : M.Placement}

law placement_without_head:
  for b: Bool
  {M.placement(M.Html{False{}, b}) == M.place_of_body(b) : M.Placement}

# --- WebView2 widget-id confinement --------------------------------------

law slash_id_rejected:
  for a: M.IdTok
  for t: List<&2, M.IdTok>
  {M.id_ok(Con{a, Con{M.ISlash{}, t}}) == False{} : Bool}

law backslash_id_rejected:
  for a: M.IdTok
  for t: List<&2, M.IdTok>
  {M.id_ok(Con{a, Con{M.IBackslash{}, t}}) == False{} : Bool}

law drive_colon_id_rejected:
  for a: M.IdTok
  for t: List<&2, M.IdTok>
  {M.id_ok(Con{a, Con{M.IColon{}, t}}) == False{} : Bool}

law dot_id_rejected:
  for a: M.IdTok
  {M.id_ok(Con{a, Con{M.IDot{}, Nil{}}}) == False{} : Bool}

law dotdot_id_rejected:
  for a: M.IdTok
  {M.id_ok(Con{a, Con{M.IDot{}, Con{M.IDot{}, Nil{}}}}) == False{} : Bool}

law ordinary_char_keeps_validity:
  for t: List<&2, M.IdTok>
  {M.id_ok(Con{M.IChar{}, t}) == M.id_rest(t) : Bool}
