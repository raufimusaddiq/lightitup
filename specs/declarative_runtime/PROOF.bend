import ./LAWS.bend as Laws
import ./model.bend as M

# ---------------------------------------------------------------------------
# Declarative lookup
# ---------------------------------------------------------------------------

def Laws.seg_eq_reflexive(s):
  match s:
    case M.SA{}:
      {==}
    case M.SB{}:
      {==}
    case M.SC{}:
      {==}

def Laws.keys_equal_reflexive(k):
  match k:
    case M.KNil{}:
      {==}
    case M.KCon{a, t}:
      %Equal.sym(Bool, M.seg_eq(a, a), True{}, Laws.seg_eq_reflexive(a)) : {Bool.pick(Bool, _, M.key_eq(t, t), False{}) == True{} : Bool}
      %Equal.sym(Bool, M.key_eq(t, t), True{}, Laws.keys_equal_reflexive(t)) : {Bool.pick(Bool, True{}, _, False{}) == True{} : Bool}
      {==}

def Laws.longer_key_is_distinct(k, h, rest):
  match k:
    case M.KNil{}:
      {==}
    case M.KCon{a, t}:
      %Equal.sym(Bool, M.seg_eq(a, a), True{}, Laws.seg_eq_reflexive(a)) : {Bool.pick(Bool, _, M.key_eq(t, M.kapp(t, M.KCon{h, rest})), False{}) == False{} : Bool}
      %Equal.sym(Bool, M.key_eq(t, M.kapp(t, M.KCon{h, rest})), False{}, Laws.longer_key_is_distinct(t, h, rest)) : {Bool.pick(Bool, True{}, _, False{}) == False{} : Bool}
      {==}

def Laws.object_field_hit(s, v, ks, vs):
  %Equal.sym(Bool, M.seg_eq(s, s), True{}, Laws.seg_eq_reflexive(s)) : {Bool.pick(M.Tree, _, v, M.fields_get(ks, vs, s)) == v : M.Tree}
  {==}

def Laws.object_field_miss_continues(a, b, v, ks, vs, h):
  %Equal.sym(Bool, M.seg_eq(a, b), False{}, h) : {Bool.pick(M.Tree, _, v, M.fields_get(ks, vs, b)) == M.fields_get(ks, vs, b) : M.Tree}
  {==}

def Laws.object_field_absent(s):
  {==}

def Laws.list_index_zero(v, rest):
  {==}

def Laws.list_index_out_of_bounds(xs):
  match xs:
    case M.TCons{_, t}:
      %Equal.sym(M.Tree, M.list_get(t, M.list_len(t)), M.TNull{}, Laws.list_index_out_of_bounds(t)) : {_ == M.TNull{} : M.Tree}
      {==}
    case M.TStr{_}:
      {==}
    case M.TNum{_}:
      {==}
    case M.TObj{_, _}:
      {==}
    case M.TArr{_}:
      {==}
    case M.TEnd{}:
      {==}
    case M.TNull{}:
      {==}

def Laws.non_numeric_index_absent(xs):
  {==}

def Laws.empty_path_is_identity(t):
  match t:
    case M.TStr{_}:
      {==}
    case M.TNum{_}:
      {==}
    case M.TObj{_, _}:
      {==}
    case M.TArr{_}:
      {==}
    case M.TCons{_, _}:
      {==}
    case M.TEnd{}:
      {==}
    case M.TNull{}:
      {==}

def Laws.scalar_blocks_descent(s, h, rest):
  {==}

# ---------------------------------------------------------------------------
# Fallback and single-pass substitution
# ---------------------------------------------------------------------------

def Laws.fallback_ignored_on_hit(s, f):
  {==}

def Laws.fallback_used_on_miss(f):
  {==}

def Laws.no_pipe_contributes_empty(s):
  {==}

def Laws.literal_passes_through(s, parts):
  {==}

def Laws.hole_inserts_value_verbatim(v, f, parts):
  {==}

# ---------------------------------------------------------------------------
# Structural substitution
# ---------------------------------------------------------------------------

def Laws.subst_preserves_object_keys(keys, vals):
  {==}

def Laws.subst_preserves_chain_length(items):
  match items:
    case M.TCons{_, t}:
      %Equal.sym(Nat, M.list_len(M.subst_tree(t)), M.list_len(t), Laws.subst_preserves_chain_length(t)) : {Nat.add(1n, _) == Nat.add(1n, M.list_len(t)) : Nat}
      {==}
    case M.TStr{_}:
      {==}
    case M.TNum{_}:
      {==}
    case M.TObj{_, _}:
      {==}
    case M.TArr{_}:
      {==}
    case M.TEnd{}:
      {==}
    case M.TNull{}:
      {==}

def Laws.subst_preserves_array_length(items):
  %Equal.sym(Nat, M.list_len(M.subst_tree(items)), M.list_len(items), Laws.subst_preserves_chain_length(items)) : {_ == M.list_len(items) : Nat}
  {==}

def Laws.subst_preserves_scalars(sc):
  match sc:
    case M.SNum{n}:
      {==}
    case M.SNull{}:
      {==}

# ---------------------------------------------------------------------------
# Longest-prefix dotted-key resolution
# ---------------------------------------------------------------------------

def Laws.dotted_key_exact(k, v, ctx):
  %Equal.sym(Bool, M.key_eq(k, k), True{}, Laws.keys_equal_reflexive(k)) : {Bool.pick(M.Tree, _, v, M.ctx_find(ctx, k)) == v : M.Tree}
  {==}

def Laws.deeper_prefix_preferred(n, short):
  {==}

def Laws.missing_prefix_falls_back(short):
  {==}

def Laws.dotted_key_descends_suffix(k, h, v):
  %Equal.sym(Bool, M.key_eq(k, M.kapp(k, M.KCon{h, M.KNil{}})), False{}, Laws.longer_key_is_distinct(k, h, M.KNil{})) : {M.prefer(Bool.pick(M.Tree, _, v, M.TNull{}), M.tree_descend(M.KCon{h, M.KNil{}}, Bool.pick(M.Tree, M.key_eq(k, k), v, M.TNull{}))) == M.tree_descend(M.KCon{h, M.KNil{}}, v) : M.Tree}
  %Equal.sym(Bool, M.key_eq(k, k), True{}, Laws.keys_equal_reflexive(k)) : {M.tree_descend(M.KCon{h, M.KNil{}}, Bool.pick(M.Tree, _, v, M.TNull{})) == M.tree_descend(M.KCon{h, M.KNil{}}, v) : M.Tree}
  {==}

# ---------------------------------------------------------------------------
# TSX module-export rewrite
# ---------------------------------------------------------------------------

def Laws.default_export_rewrites(b):
  {==}

def Laws.named_export_strips_keyword(b):
  {==}

def Laws.plain_line_unchanged(b):
  {==}

def Laws.default_output_text(b):
  {==}

def Laws.named_output_text(b):
  {==}

def Laws.line_count_preserved(ls):
  match ls:
    case Nil{}:
      {==}
    case Con{_, +t}:
      %Equal.sym(Nat, M.out_line_count(M.rewrite_lines(t)), M.in_line_count(t), Laws.line_count_preserved(t)) : {Nat.add(1n, _) == Nat.add(1n, M.in_line_count(t)) : Nat}
      {==}

# ---------------------------------------------------------------------------
# WebView2 bridge escaping and placement
# ---------------------------------------------------------------------------

def Laws.escape_removes_raw_lt(ts):
  match ts:
    case Nil{}:
      {==}
    case Con{h, t}:
      match h:
        case M.TLt{}:
          %Equal.sym(Bool, M.has_raw_lt(M.escape(t)), False{}, Laws.escape_removes_raw_lt(t)) : {_ == False{} : Bool}
          {==}
        case M.TEsc{}:
          %Equal.sym(Bool, M.has_raw_lt(M.escape(t)), False{}, Laws.escape_removes_raw_lt(t)) : {_ == False{} : Bool}
          {==}
        case M.TSlash{}:
          %Equal.sym(Bool, M.has_raw_lt(M.escape(t)), False{}, Laws.escape_removes_raw_lt(t)) : {_ == False{} : Bool}
          {==}
        case M.TScript{}:
          %Equal.sym(Bool, M.has_raw_lt(M.escape(t)), False{}, Laws.escape_removes_raw_lt(t)) : {_ == False{} : Bool}
          {==}
        case M.TBang{}:
          %Equal.sym(Bool, M.has_raw_lt(M.escape(t)), False{}, Laws.escape_removes_raw_lt(t)) : {_ == False{} : Bool}
          {==}
        case M.TDash{}:
          %Equal.sym(Bool, M.has_raw_lt(M.escape(t)), False{}, Laws.escape_removes_raw_lt(t)) : {_ == False{} : Bool}
          {==}
        case M.TOther{}:
          %Equal.sym(Bool, M.has_raw_lt(M.escape(t)), False{}, Laws.escape_removes_raw_lt(t)) : {_ == False{} : Bool}
          {==}

def Laws.placement_head_wins(b):
  {==}

def Laws.placement_without_head(b):
  match b:
    case True{}:
      {==}
    case False{}:
      {==}

# ---------------------------------------------------------------------------
# WebView2 widget-id confinement
# ---------------------------------------------------------------------------

def Laws.bad_shapes_rejected(sh):
  match sh:
    case M.BEmpty{}:
      {==}
    case M.BDot{}:
      {==}
    case M.BDotDot{}:
      {==}

def Laws.id_ok_tail_slash_anywhere(pre, suf):
  match pre:
    case Nil{}:
      {==}
    case Con{h, t}:
      match h:
        case M.ISlash{}:
          {==}
        case M.IBackslash{}:
          {==}
        case M.IColon{}:
          {==}
        case M.IChar{}:
          %Equal.sym(Bool, M.id_ok_tail(M.kapp_id(t, Con{M.ISlash{}, suf})), False{}, Laws.id_ok_tail_slash_anywhere(t, suf)) : {_ == False{} : Bool}
          {==}
        case M.IDot{}:
          %Equal.sym(Bool, M.id_ok_tail(M.kapp_id(t, Con{M.ISlash{}, suf})), False{}, Laws.id_ok_tail_slash_anywhere(t, suf)) : {_ == False{} : Bool}
          {==}

def Laws.id_ok_tail_backslash_anywhere(pre, suf):
  match pre:
    case Nil{}:
      {==}
    case Con{h, t}:
      match h:
        case M.ISlash{}:
          {==}
        case M.IBackslash{}:
          {==}
        case M.IColon{}:
          {==}
        case M.IChar{}:
          %Equal.sym(Bool, M.id_ok_tail(M.kapp_id(t, Con{M.IBackslash{}, suf})), False{}, Laws.id_ok_tail_backslash_anywhere(t, suf)) : {_ == False{} : Bool}
          {==}
        case M.IDot{}:
          %Equal.sym(Bool, M.id_ok_tail(M.kapp_id(t, Con{M.IBackslash{}, suf})), False{}, Laws.id_ok_tail_backslash_anywhere(t, suf)) : {_ == False{} : Bool}
          {==}

def Laws.id_ok_tail_colon_anywhere(pre, suf):
  match pre:
    case Nil{}:
      {==}
    case Con{h, t}:
      match h:
        case M.ISlash{}:
          {==}
        case M.IBackslash{}:
          {==}
        case M.IColon{}:
          {==}
        case M.IChar{}:
          %Equal.sym(Bool, M.id_ok_tail(M.kapp_id(t, Con{M.IColon{}, suf})), False{}, Laws.id_ok_tail_colon_anywhere(t, suf)) : {_ == False{} : Bool}
          {==}
        case M.IDot{}:
          %Equal.sym(Bool, M.id_ok_tail(M.kapp_id(t, Con{M.IColon{}, suf})), False{}, Laws.id_ok_tail_colon_anywhere(t, suf)) : {_ == False{} : Bool}
          {==}

def Laws.ids_nil_append_any(pre, h, suf):
  match pre:
    case Nil{}:
      {==}
    case Con{_, t}:
      {==}

def Laws.ids_single_dot_slash_append(pre, suf):
  match pre:
    case Nil{}:
      {==}
    case Con{h, t}:
      match h:
        case M.ISlash{}:
          {==}
        case M.IBackslash{}:
          {==}
        case M.IColon{}:
          {==}
        case M.IChar{}:
          {==}
        case M.IDot{}:
          %Equal.sym(Bool, M.ids_nil(M.Ids{M.kapp_id(t, Con{M.ISlash{}, suf})}), False{}, Laws.ids_nil_append_any(t, M.ISlash{}, suf)) : {_ == False{} : Bool}
          {==}

def Laws.ids_single_dot_backslash_append(pre, suf):
  match pre:
    case Nil{}:
      {==}
    case Con{h, t}:
      match h:
        case M.ISlash{}:
          {==}
        case M.IBackslash{}:
          {==}
        case M.IColon{}:
          {==}
        case M.IChar{}:
          {==}
        case M.IDot{}:
          %Equal.sym(Bool, M.ids_nil(M.Ids{M.kapp_id(t, Con{M.IBackslash{}, suf})}), False{}, Laws.ids_nil_append_any(t, M.IBackslash{}, suf)) : {_ == False{} : Bool}
          {==}

def Laws.ids_single_dot_colon_append(pre, suf):
  match pre:
    case Nil{}:
      {==}
    case Con{h, t}:
      match h:
        case M.ISlash{}:
          {==}
        case M.IBackslash{}:
          {==}
        case M.IColon{}:
          {==}
        case M.IChar{}:
          {==}
        case M.IDot{}:
          %Equal.sym(Bool, M.ids_nil(M.Ids{M.kapp_id(t, Con{M.IColon{}, suf})}), False{}, Laws.ids_nil_append_any(t, M.IColon{}, suf)) : {_ == False{} : Bool}
          {==}

def Laws.slash_rejected_anywhere(pre, suf):
  match pre:
    case Nil{}:
      {==}
    case Con{+h, +t}:
      match h:
        case M.ISlash{}:
          {==}
        case M.IBackslash{}:
          {==}
        case M.IColon{}:
          {==}
        case M.IChar{}:
          %Equal.sym(Bool, M.id_ok_tail(M.kapp_id(t, Con{M.ISlash{}, M.ids_list(suf)})), False{}, Laws.id_ok_tail_slash_anywhere(t, M.ids_list(suf))) : {_ == False{} : Bool}
          {==}
        case M.IDot{}:
          %Equal.sym(Bool, M.ids_nil(M.Ids{M.kapp_id(t, Con{M.ISlash{}, M.ids_list(suf)})}), False{}, Laws.ids_nil_append_any(t, M.ISlash{}, M.ids_list(suf))) : {M.ids_after_nil(_, M.Ids{M.kapp_id(t, Con{M.ISlash{}, M.ids_list(suf)})}) == False{} : Bool}
          %Equal.sym(Bool, M.ids_single_dot(M.Ids{M.kapp_id(t, Con{M.ISlash{}, M.ids_list(suf)})}), False{}, Laws.ids_single_dot_slash_append(t, M.ids_list(suf))) : {M.ids_after_single(_, M.Ids{M.kapp_id(t, Con{M.ISlash{}, M.ids_list(suf)})}) == False{} : Bool}
          %Equal.sym(Bool, M.id_ok_tail(M.kapp_id(t, Con{M.ISlash{}, M.ids_list(suf)})), False{}, Laws.id_ok_tail_slash_anywhere(t, M.ids_list(suf))) : {_ == False{} : Bool}
          {==}

def Laws.backslash_rejected_anywhere(pre, suf):
  match pre:
    case Nil{}:
      {==}
    case Con{+h, +t}:
      match h:
        case M.ISlash{}:
          {==}
        case M.IBackslash{}:
          {==}
        case M.IColon{}:
          {==}
        case M.IChar{}:
          %Equal.sym(Bool, M.id_ok_tail(M.kapp_id(t, Con{M.IBackslash{}, M.ids_list(suf)})), False{}, Laws.id_ok_tail_backslash_anywhere(t, M.ids_list(suf))) : {_ == False{} : Bool}
          {==}
        case M.IDot{}:
          %Equal.sym(Bool, M.ids_nil(M.Ids{M.kapp_id(t, Con{M.IBackslash{}, M.ids_list(suf)})}), False{}, Laws.ids_nil_append_any(t, M.IBackslash{}, M.ids_list(suf))) : {M.ids_after_nil(_, M.Ids{M.kapp_id(t, Con{M.IBackslash{}, M.ids_list(suf)})}) == False{} : Bool}
          %Equal.sym(Bool, M.ids_single_dot(M.Ids{M.kapp_id(t, Con{M.IBackslash{}, M.ids_list(suf)})}), False{}, Laws.ids_single_dot_backslash_append(t, M.ids_list(suf))) : {M.ids_after_single(_, M.Ids{M.kapp_id(t, Con{M.IBackslash{}, M.ids_list(suf)})}) == False{} : Bool}
          %Equal.sym(Bool, M.id_ok_tail(M.kapp_id(t, Con{M.IBackslash{}, M.ids_list(suf)})), False{}, Laws.id_ok_tail_backslash_anywhere(t, M.ids_list(suf))) : {_ == False{} : Bool}
          {==}

def Laws.colon_rejected_anywhere(pre, suf):
  match pre:
    case Nil{}:
      {==}
    case Con{+h, +t}:
      match h:
        case M.ISlash{}:
          {==}
        case M.IBackslash{}:
          {==}
        case M.IColon{}:
          {==}
        case M.IChar{}:
          %Equal.sym(Bool, M.id_ok_tail(M.kapp_id(t, Con{M.IColon{}, M.ids_list(suf)})), False{}, Laws.id_ok_tail_colon_anywhere(t, M.ids_list(suf))) : {_ == False{} : Bool}
          {==}
        case M.IDot{}:
          %Equal.sym(Bool, M.ids_nil(M.Ids{M.kapp_id(t, Con{M.IColon{}, M.ids_list(suf)})}), False{}, Laws.ids_nil_append_any(t, M.IColon{}, M.ids_list(suf))) : {M.ids_after_nil(_, M.Ids{M.kapp_id(t, Con{M.IColon{}, M.ids_list(suf)})}) == False{} : Bool}
          %Equal.sym(Bool, M.ids_single_dot(M.Ids{M.kapp_id(t, Con{M.IColon{}, M.ids_list(suf)})}), False{}, Laws.ids_single_dot_colon_append(t, M.ids_list(suf))) : {M.ids_after_single(_, M.Ids{M.kapp_id(t, Con{M.IColon{}, M.ids_list(suf)})}) == False{} : Bool}
          %Equal.sym(Bool, M.id_ok_tail(M.kapp_id(t, Con{M.IColon{}, M.ids_list(suf)})), False{}, Laws.id_ok_tail_colon_anywhere(t, M.ids_list(suf))) : {_ == False{} : Bool}
          {==}
