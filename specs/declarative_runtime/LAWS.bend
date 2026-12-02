import ./model.bend as M

# CLAIMS for the declarative runtime, TSX export rewrite and WebView2 bridge.
# Every law is universally quantified over arbitrary segments, keys, values,
# token streams and ids; none is a single ground instance.

# --- Declarative lookup ---------------------------------------------------

law seg_eq_reflexive:
  for +s: M.Seg
  {M.seg_eq(s, s) == True{} : Bool}

law keys_equal_reflexive:
  for +k: M.Key
  {M.key_eq(k, k) == True{} : Bool}

# A longer dotted key never equals a strict prefix of itself.
law longer_key_is_distinct:
  for +k: M.Key
  for h: M.Seg
  for rest: M.Key
  {M.key_eq(k, M.kapp(k, M.KCon{h, rest})) == False{} : Bool}

law object_field_hit:
  for +s: M.Seg
  for v: M.Tree
  for ks: List<&2, M.Seg>
  for vs: M.Tree
  {M.fields_get(Con{s, ks}, M.TCons{v, vs}, s) == v : M.Tree}

law object_field_miss_continues:
  for +a: M.Seg
  for +b: M.Seg
  for v: M.Tree
  for ks: List<&2, M.Seg>
  for vs: M.Tree
  for h: {M.seg_eq(a, b) == False{} : Bool}
  {M.fields_get(Con{a, ks}, M.TCons{v, vs}, b) == M.fields_get(ks, vs, b) : M.Tree}

law object_field_absent:
  for s: M.Seg
  {M.fields_get(Nil{}, M.TEnd{}, s) == M.TNull{} : M.Tree}

law list_index_zero:
  for v: M.Tree
  for rest: M.Tree
  {M.list_get(M.TCons{v, rest}, 0n) == v : M.Tree}

# Indexing exactly at the length is always out of bounds.
law list_index_out_of_bounds:
  for xs: M.Tree
  {M.list_get(xs, M.list_len(xs)) == M.TNull{} : M.Tree}

# The only non-numeric array segment in the model is rejected.
law non_numeric_index_absent:
  for xs: M.Tree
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
  for +s: String
  for parts: List<&2, M.Part>
  {M.render_parts(Con{M.PLit{s}, parts}) == String.append(s, M.render_parts(parts)) : String}

law hole_inserts_value_verbatim:
  for +v: String
  for f: M.Fallback
  for parts: List<&2, M.Part>
  {M.render_parts(Con{M.PHole{Some{v}, f}, parts})
    == String.append(v, M.render_parts(parts)) : String}

# --- Structural substitution (only TStr changes) --------------------------

# Substitution rebuilds an object with the identical key list.
law subst_preserves_object_keys:
  for keys: List<&2, M.Seg>
  for vals: M.Tree
  {M.subst_tree(M.TObj{keys, vals}) == M.TObj{keys, M.subst_tree(vals)} : M.Tree}

# Substitution maps an array item chain element-wise and never changes its
# length.
law subst_preserves_chain_length:
  for items: M.Tree
  {M.list_len(M.subst_tree(items)) == M.list_len(items) : Nat}

law subst_preserves_array_length:
  for items: M.Tree
  {M.array_len(M.subst_tree(M.TArr{items})) == M.array_len(M.TArr{items}) : Nat}

# Non-string scalars (both TNum and TNull) are copied verbatim.
law subst_preserves_scalars:
  for sc: M.Scalar
  {M.subst_tree(M.scalar_tree(sc)) == M.scalar_tree(sc) : M.Tree}

# --- Longest-prefix dotted-key resolution ---------------------------------

law dotted_key_exact:
  for +k: M.Key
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

# Empty, exact `.` and exact `..` ids are rejected.
law bad_shapes_rejected:
  for sh: M.BadShape
  {M.id_ok(M.bad_shape_tokens(sh)) == False{} : Bool}

# Helper: an appended list is non-empty.
law ids_nil_append_any:
  for pre: List<&2, M.IdTok>
  for h: M.IdTok
  for suf: List<&2, M.IdTok>
  {M.ids_nil(M.Ids{M.kapp_id(pre, Con{h, suf})}) == False{} : Bool}

# Helper: an appended list containing a separator is never exactly `[IDot]`.
law ids_single_dot_slash_append:
  for pre: List<&2, M.IdTok>
  for suf: List<&2, M.IdTok>
  {M.ids_single_dot(M.Ids{M.kapp_id(pre, Con{M.ISlash{}, suf})}) == False{} : Bool}

law ids_single_dot_backslash_append:
  for pre: List<&2, M.IdTok>
  for suf: List<&2, M.IdTok>
  {M.ids_single_dot(M.Ids{M.kapp_id(pre, Con{M.IBackslash{}, suf})}) == False{} : Bool}

law ids_single_dot_colon_append:
  for pre: List<&2, M.IdTok>
  for suf: List<&2, M.IdTok>
  {M.ids_single_dot(M.Ids{M.kapp_id(pre, Con{M.IColon{}, suf})}) == False{} : Bool}

# Helper: the tail validator rejects a separator wherever it appears.
law id_ok_tail_slash_anywhere:
  for pre: List<&2, M.IdTok>
  for suf: List<&2, M.IdTok>
  {M.id_ok_tail(M.kapp_id(pre, Con{M.ISlash{}, suf})) == False{} : Bool}

law id_ok_tail_backslash_anywhere:
  for pre: List<&2, M.IdTok>
  for suf: List<&2, M.IdTok>
  {M.id_ok_tail(M.kapp_id(pre, Con{M.IBackslash{}, suf})) == False{} : Bool}

law id_ok_tail_colon_anywhere:
  for pre: List<&2, M.IdTok>
  for suf: List<&2, M.IdTok>
  {M.id_ok_tail(M.kapp_id(pre, Con{M.IColon{}, suf})) == False{} : Bool}

# `/`, `\` and `:` are rejected at ANY position, including after any prefix.
law slash_rejected_anywhere:
  for pre: List<&2, M.IdTok>
  for +suf: M.Ids
  {M.id_ok(M.kapp_id(pre, Con{M.ISlash{}, M.ids_list(suf)})) == False{} : Bool}

law backslash_rejected_anywhere:
  for pre: List<&2, M.IdTok>
  for +suf: M.Ids
  {M.id_ok(M.kapp_id(pre, Con{M.IBackslash{}, M.ids_list(suf)})) == False{} : Bool}

law colon_rejected_anywhere:
  for pre: List<&2, M.IdTok>
  for +suf: M.Ids
  {M.id_ok(M.kapp_id(pre, Con{M.IColon{}, M.ids_list(suf)})) == False{} : Bool}
