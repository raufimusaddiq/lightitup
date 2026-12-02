import Base

# ---------------------------------------------------------------------------
# Declarative template engine model (mirrors crates/lightitup-runtime/src/declarative.rs)
#
# A dotted key is a list of segments. A segment is one of three atoms, so the
# laws below quantify over an arbitrary segment/name, not a single literal.
# A Tree is a JSON/TOML value: scalar string, scalar number, object, array, or
# the missing value `TNull`. Object values and array items are themselves Trees:
# `TCons`/`TEnd` is a cons chain, so substitution can recurse structurally on
# one type. Rendering never rewrites keys or non-string scalars.
# ---------------------------------------------------------------------------

type Seg is Data:
  SA{}
  SB{}
  SC{}

type Key is Data:
  KNil{}
  KCon{head: Seg, tail: Key}

type Tree is Data:
  TStr{s: String}
  TNum{n: Nat}
  TNull{}
  TObj{keys: +List<Seg>, vals: Tree}
  TArr{items: Tree}
  TCons{head: Tree, tail: Tree}
  TEnd{}

type Scalar is Data:
  SNum{n: Nat}
  SNull{}

def scalar_tree(s: Scalar) -> Tree:
  match s:
    case SNum{n}:
      TNum{n}
    case SNull{}:
      TNull{}

def seg_eq(a: Seg, b: Seg) -> Bool:
  match a b:
    case SA{} SA{}:
      True{}
    case SB{} SB{}:
      True{}
    case SC{} SC{}:
      True{}
    case _ _:
      False{}

# Object-field lookup walks the parallel key list and value chain and answers
# TNull when the key is absent. Non-string keys are never touched.
def fields_get(keys: +List<Seg>, vals: Tree, +s: Seg) -> Tree:
  match keys:
    case Nil{}:
      TNull{}
    case Con{k, kt}:
      match vals:
        case TCons{v, vt}:
          Bool.pick(Tree, seg_eq(k, s), v, fields_get(kt, vt, s))
        case _:
          TNull{}

def list_get(xs: Tree, n: Nat) -> Tree:
  match xs n:
    case TCons{h, t} 0n:
      h
    case TCons{_, t} 1n+p:
      list_get(t, p)
    case _ _:
      TNull{}

def list_len(xs: Tree) -> Nat:
  match xs:
    case TCons{_, t}:
      1n+list_len(t)
    case _:
      0n

def array_len(t: Tree) -> Nat:
  match t:
    case TArr{items}:
      list_len(items)
    case _:
      0n

# Only SA and SB are numeric array indices; SC is a non-numeric segment.
def segment_item(s: Seg, items: Tree) -> Tree:
  match s:
    case SA{}:
      list_get(items, 0n)
    case SB{}:
      list_get(items, 1n)
    case SC{}:
      TNull{}

# Recursive descent through a value tree. Out-of-bounds indices, non-numeric
# index segments and traversal into a scalar all yield TNull.
def tree_descend(path: Key, t: Tree) -> Tree:
  match path:
    case KNil{}:
      t
    case KCon{h, rest}:
      match t:
        case TStr{s}:
          TNull{}
        case TNum{n}:
          TNull{}
        case TNull{}:
          TNull{}
        case TObj{keys, vals}:
          tree_descend(rest, fields_get(keys, vals, h))
        case TArr{items}:
          tree_descend(rest, segment_item(h, items))
        case TCons{_, _}:
          TNull{}
        case TEnd{}:
          TNull{}

def kapp(a: Key, b: Key) -> Key:
  match a:
    case KNil{}:
      b
    case KCon{h, t}:
      KCon{h, kapp(t, b)}

def ksingleton(s: Seg) -> Key:
  KCon{s, KNil{}}

type Ctx is Data:
  CNil{}
  CCons{key: Key, val: Tree, rest: Ctx}

def key_eq(a: Key, b: Key) -> Bool:
  match a b:
    case KNil{} KNil{}:
      True{}
    case KCon{ha, ta} KCon{hb, tb}:
      Bool.pick(Bool, seg_eq(ha, hb), key_eq(ta, tb), False{})
    case _ _:
      False{}

def ctx_find(ctx: Ctx, +key: Key) -> Tree:
  match ctx:
    case CNil{}:
      TNull{}
    case CCons{k, v, rest}:
      Bool.pick(Tree, key_eq(k, key), v, ctx_find(rest, key))

def resolve_short(+ctx: Ctx, +prefix: Key, h: Seg, rest: Key) -> Tree:
  tree_descend(KCon{h, rest}, ctx_find(ctx, prefix))

def prefer(deeper: Tree, short: Tree) -> Tree:
  match deeper:
    case TNull{}:
      short
    case _:
      deeper

# Longest-prefix dotted-key lookup: try the full path as a literal dotted key
# first, then shorter prefixes, descending the remaining suffix in the value.
def resolve(+remaining: Key, +ctx: Ctx, +prefix: Key) -> Tree:
  match remaining:
    case KNil{}:
      ctx_find(ctx, prefix)
    case KCon{h, rest}:
      prefer(resolve(rest, ctx, kapp(prefix, ksingleton(h))),
             resolve_short(ctx, prefix, h, rest))

def is_null(t: Tree) -> Bool:
  match t:
    case TNull{}:
      True{}
    case _:
      False{}

def lookup(+ctx: Ctx, +path: Key) -> Maybe<Tree>:
  Bool.pick(Maybe<Tree>, is_null(resolve(path, ctx, KNil{})), None{},
            Some{resolve(path, ctx, KNil{})})

# Fallback semantics for a single `{{path | fb}}` placeholder.
type Fallback is Data:
  FbGiven{s: String}
  FbNone{}

def fb_text(f: Fallback) -> String:
  match f:
    case FbGiven{s}:
      s
    case FbNone{}:
      SNil{}

def fill(m: +Maybe<String>, f: Fallback) -> String:
  match m:
    case Some{s}:
      s
    case None{}:
      fb_text(f)

# Single-pass substitution over parsed template parts: a resolved value is
# inserted verbatim and never re-parsed, so it can never expand another hole.
type Part is Data:
  PLit{s: String}
  PHole{value: +Maybe<String>, fb: Fallback}

def render_parts(parts: +List<Part>) -> String:
  match parts:
    case Nil{}:
      SNil{}
    case Con{PLit{s}, rest}:
      String.append(s, render_parts(rest))
    case Con{PHole{value, fb}, rest}:
      String.append(fill(value, fb), render_parts(rest))

# Structural substitution: only TStr leaves are rewritten; object keys stay,
# array/item chains are mapped element-wise, and scalars are copied verbatim.
def subst_str(s: String) -> String:
  String.append(s, "*")

def subst_tree(t: Tree) -> Tree:
  match t:
    case TStr{s}:
      TStr{subst_str(s)}
    case TNum{n}:
      TNum{n}
    case TNull{}:
      TNull{}
    case TObj{keys, vals}:
      TObj{keys, subst_tree(vals)}
    case TArr{items}:
      TArr{subst_tree(items)}
    case TCons{h, tail}:
      TCons{subst_tree(h), subst_tree(tail)}
    case TEnd{}:
      TEnd{}

# ---------------------------------------------------------------------------
# TSX module-export rewrite model (mirrors transpile.rs: rewrite_module_exports)
# ---------------------------------------------------------------------------

type Line is Data:
  LDefault{body: String}
  LNamed{body: String}
  LPlain{body: String}

type OutLine is Data:
  ODefault{body: String}
  OPlain{body: String}

def rewrite_line(l: Line) -> OutLine:
  match l:
    case LDefault{b}:
      ODefault{b}
    case LNamed{b}:
      OPlain{b}
    case LPlain{b}:
      OPlain{b}

def rewrite_lines(ls: +List<Line>) -> +List<OutLine>:
  match ls:
    case Nil{}:
      Nil{}
    case Con{h, t}:
      Con{rewrite_line(h), rewrite_lines(t)}

def in_line_count(ls: +List<Line>) -> Nat:
  match ls:
    case Nil{}:
      0n
    case Con{_, t}:
      1n+in_line_count(t)

def out_line_count(ls: +List<OutLine>) -> Nat:
  match ls:
    case Nil{}:
      0n
    case Con{_, t}:
      1n+out_line_count(t)

def out_text(o: OutLine) -> String:
  match o:
    case ODefault{b}:
      String.append("globalThis.__widget_default = ", b)
    case OPlain{b}:
      b

# ---------------------------------------------------------------------------
# WebView2 bridge model (mirrors webview_host.rs)
# ---------------------------------------------------------------------------

type Tok is Data:
  TLt{}
  TEsc{}
  TSlash{}
  TScript{}
  TBang{}
  TDash{}
  TOther{}

def esc_tok(t: Tok) -> Tok:
  match t:
    case TLt{}:
      TEsc{}
    case TEsc{}:
      TEsc{}
    case TSlash{}:
      TSlash{}
    case TScript{}:
      TScript{}
    case TBang{}:
      TBang{}
    case TDash{}:
      TDash{}
    case TOther{}:
      TOther{}

def escape(ts: +List<Tok>) -> +List<Tok>:
  match ts:
    case Nil{}:
      Nil{}
    case Con{h, t}:
      Con{esc_tok(h), escape(t)}

# True when the stream still contains a raw `<`; a raw `</script` (any case)
# or `<!--` would have to contain one.
def has_raw_lt(ts: +List<Tok>) -> Bool:
  match ts:
    case Nil{}:
      False{}
    case Con{TLt{}, _}:
      True{}
    case Con{_, t}:
      has_raw_lt(t)

type Placement is Data:
  PHead{}
  PBody{}
  PPrepend{}

type Html is Data:
  Html{has_head: Bool, has_body: Bool}

def place_of_body(b: Bool) -> Placement:
  match b:
    case True{}:
      PBody{}
    case False{}:
      PPrepend{}

def placement(h: Html) -> Placement:
  match h:
    case Html{has_head, has_body}:
      match has_head:
        case True{}:
          PHead{}
        case False{}:
          match has_body:
            case True{}:
              PBody{}
            case False{}:
              PPrepend{}

type IdTok is Data:
  IChar{}
  ISlash{}
  IBackslash{}
  IColon{}
  IDot{}

# Rejects `/`, `\` and `:` anywhere after the first token. Dots are allowed
# here so names like `a.` and `..x` remain valid like Path::components.
def id_ok_tail(ts: +List<IdTok>) -> Bool:
  match ts:
    case Nil{}:
      True{}
    case Con{ISlash{}, _}:
      False{}
    case Con{IBackslash{}, _}:
      False{}
    case Con{IColon{}, _}:
      False{}
    case Con{_, t}:
      id_ok_tail(t)

# A reusable (Data) wrapper so the emptiness/dot checks can inspect the same
# token list more than once without breaking affinity.
type Ids is Data:
  Ids{ts: +List<IdTok>}

def ids_list(ids: Ids) -> +List<IdTok>:
  match ids:
    case Ids{ts}:
      ts

def ids_nil(ids: Ids) -> Bool:
  match ids:
    case Ids{ts}:
      match ts:
        case Nil{}:
          True{}
        case _:
          False{}

def ids_single_dot(ids: Ids) -> Bool:
  match ids:
    case Ids{ts}:
      match ts:
        case Con{IDot{}, rest}:
          ids_nil(Ids{rest})
        case _:
          False{}

def ids_tail(ids: Ids) -> Bool:
  match ids:
    case Ids{ts}:
      id_ok_tail(ts)

def ids_after_single(flag: Bool, +ids: Ids) -> Bool:
  match flag:
    case True{}:
      False{}
    case False{}:
      ids_tail(ids)

def ids_after_nil(flag: Bool, +ids: Ids) -> Bool:
  match flag:
    case True{}:
      False{}
    case False{}:
      ids_after_single(ids_single_dot(ids), ids)

def ids_after_dot(+ids: Ids) -> Bool:
  ids_after_nil(ids_nil(ids), ids)

def id_ok_ids(+ids: Ids) -> Bool:
  match ids:
    case Ids{ts}:
      match ts:
        case Nil{}:
          False{}
        case Con{ISlash{}, _}:
          False{}
        case Con{IBackslash{}, _}:
          False{}
        case Con{IColon{}, _}:
          False{}
        case Con{IDot{}, t}:
          ids_after_dot(Ids{t})
        case Con{_, t}:
          ids_tail(Ids{t})

# validate_widget_id for token ids: non-empty, no separators anywhere, and not
# exactly `.` or exactly `..` (other dotted names are ordinary components).
def id_ok(ts: +List<IdTok>) -> Bool:
  id_ok_ids(Ids{ts})

def kapp_id(pre: +List<IdTok>, suf: +List<IdTok>) -> +List<IdTok>:
  match pre:
    case Nil{}:
      suf
    case Con{h, t}:
      Con{h, kapp_id(t, suf)}

# The three shapes validate_widget_id rejects outright.
type BadShape is Data:
  BEmpty{}
  BDot{}
  BDotDot{}

def bad_shape_tokens(s: BadShape) -> +List<IdTok>:
  match s:
    case BEmpty{}:
      Nil{}
    case BDot{}:
      Con{IDot{}, Nil{}}
    case BDotDot{}:
      Con{IDot{}, Con{IDot{}, Nil{}}}
