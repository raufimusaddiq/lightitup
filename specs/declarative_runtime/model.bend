import Base

# ---------------------------------------------------------------------------
# Declarative template engine model (mirrors crates/lightitup-runtime/src/declarative.rs)
#
# A dotted key is a list of segments. A segment is one of three atoms, so the
# laws below quantify over an arbitrary segment/name, not a single literal.
# A Tree is a JSON/TOML value: scalar string, scalar number, object (parallel
# key/value lists), array, or the missing value `TNull`. Rendering never
# rewrites keys or non-string scalars.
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
  TObj{keys: +List<Seg>, vals: +List<Tree>}
  TArr{items: +List<Tree>}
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

# Object-field lookup walks the parallel key/value lists and answers TNull when
# the key is absent. Non-string keys are never touched by substitution.
def fields_get(keys: +List<Seg>, vals: +List<Tree>, +s: Seg) -> Tree:
  match keys:
    case Nil{}:
      TNull{}
    case Con{k, kt}:
      match vals:
        case Nil{}:
          TNull{}
        case Con{v, vt}:
          Bool.pick(Tree, seg_eq(k, s), v, fields_get(kt, vt, s))

def list_get(xs: +List<Tree>, n: Nat) -> Tree:
  match xs n:
    case Nil{} _:
      TNull{}
    case Con{h, t} 0n:
      h
    case Con{_, t} 1n+p:
      list_get(t, p)

def list_len(xs: +List<Tree>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case Con{_, t}:
      1n+list_len(t)

# Only SA and SB are numeric array indices; SC is a non-numeric segment.
def segment_item(s: Seg, items: +List<Tree>) -> Tree:
  match s:
    case SA{}:
      list_get(items, 0n)
    case SB{}:
      list_get(items, 1n)
    case SC{}:
      TNull{}

# Recursive descent through a value tree. Out-of-bounds indices, non-numeric
# index segments and traversal into a scalar all yield TNull. The path is the
# first parameter so the recursive call is structurally smaller.
def tree_descend(path: Key, t: Tree) -> Tree:
  match path t:
    case KNil{} TStr{s}:
      TStr{s}
    case KCon{_, _} TStr{s}:
      TNull{}
    case KNil{} TNum{n}:
      TNum{n}
    case KCon{_, _} TNum{n}:
      TNull{}
    case KNil{} TNull{}:
      TNull{}
    case KCon{_, _} TNull{}:
      TNull{}
    case KNil{} TObj{keys, vals}:
      TObj{keys, vals}
    case KCon{h, rest} TObj{keys, vals}:
      tree_descend(rest, fields_get(keys, vals, h))
    case KNil{} TArr{items}:
      TArr{items}
    case KCon{h, rest} TArr{items}:
      tree_descend(rest, segment_item(h, items))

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

# `id_rest` validates every token of a non-empty id.
def id_rest(ts: +List<IdTok>) -> Bool:
  match ts:
    case Nil{}:
      True{}
    case Con{ISlash{}, _}:
      False{}
    case Con{IBackslash{}, _}:
      False{}
    case Con{IColon{}, _}:
      False{}
    case Con{IDot{}, Con{IDot{}, Nil{}}}:
      False{}
    case Con{IDot{}, Nil{}}:
      False{}
    case Con{_, t}:
      id_rest(t)

# An id must be a single non-empty component with no `.`/`..`/separators.
def id_ok(ts: +List<IdTok>) -> Bool:
  match ts:
    case Nil{}:
      False{}
    case Con{h, t}:
      id_rest(Con{h, t})
