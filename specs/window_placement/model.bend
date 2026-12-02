import Base

# ---------------------------------------------------------------------------
# T-4 formal model: window placement, monitor selection, edge snapping and
# hotkey chords.  Geometry is modelled over `Nat` (non-negative work-area
# relative coordinates) so every law is total arithmetic with no overflow;
# the Rust conformance suite covers the signed i32 extremes.
# ---------------------------------------------------------------------------

# ----- Geometry ------------------------------------------------------------

type Rect is Data:
  Rect{x: Nat, y: Nat, w: Nat, h: Nat}

def rect_x(r: Rect) -> Nat:
  match r:
    case Rect{+x, +y, +w, +h}:
      x

def rect_y(r: Rect) -> Nat:
  match r:
    case Rect{+x, +y, +w, +h}:
      y

def rect_w(r: Rect) -> Nat:
  match r:
    case Rect{+x, +y, +w, +h}:
      w

def rect_h(r: Rect) -> Nat:
  match r:
    case Rect{+x, +y, +w, +h}:
      h

# Manhattan distance; symmetric and zero only on equal points.
def dist(+a: Nat, +b: Nat) -> Nat:
  Nat.add(Nat.sub(a, b), Nat.sub(b, a))

# ----- Clamp ---------------------------------------------------------------

# Structural rect equality as a Bool (used by the idempotence laws; the Bend
# kernel cannot transport a user-datatype equality, so equality is observed
# field-wise through `Nat.is_eq`).
def rect_eq(+a: Rect, +b: Rect) -> Bool:
  Bool.and(
    Nat.is_eq(rect_x(a), rect_x(b)),
    Bool.and(
      Nat.is_eq(rect_y(a), rect_y(b)),
      Bool.and(Nat.is_eq(rect_w(a), rect_w(b)), Nat.is_eq(rect_h(a), rect_h(b)))))

# Distance from `lo`, capped at the available slack, then placed back at `lo`.
def place_axis(v: Nat, +lo: Nat, slack: Nat) -> Nat:
  Nat.add(lo, Nat.min(Nat.sub(v, lo), slack))

def clamp_slack(outer: Nat, inner: Nat) -> Nat:
  Nat.sub(outer, inner)

def clamp_to_rect(r: Rect, b: Rect) -> Rect:
  match r:
    case Rect{+rx, +ry, +rw, +rh}:
      match b:
        case Rect{+bx, +by, +bw, +bh}:
          Rect{
            place_axis(rx, bx, Nat.sub(bw, rw)),
            place_axis(ry, by, Nat.sub(bh, rh)),
            rw,
            rh,
          }

# ----- Monitor selection ---------------------------------------------------

type Mid is Data:
  MA{}
  MB{}
  MC{}

type Mon is Data:
  Mon{mid: Mid, primary: Bool, work: Rect}

type MonList is Data:
  MNil{}
  MCons{head: Mon, tail: MonList}

type Target is Data:
  TIndex{n: Nat}
  TName{name: Mid}
  TPrimary{}

def mon_mid(m: Mon) -> Mid:
  match m:
    case Mon{+id, +p, +wk}:
      id

def mon_primary(m: Mon) -> Bool:
  match m:
    case Mon{+id, +p, +wk}:
      p

def mon_work(m: Mon) -> Rect:
  match m:
    case Mon{+id, +p, +wk}:
      wk

def mid_eq(a: Mid, b: Mid) -> Bool:
  match a b:
    case MA{} MA{}:
      True{}
    case MA{} MB{}:
      False{}
    case MA{} MC{}:
      False{}
    case MB{} MA{}:
      False{}
    case MB{} MB{}:
      True{}
    case MB{} MC{}:
      False{}
    case MC{} MA{}:
      False{}
    case MC{} MB{}:
      False{}
    case MC{} MC{}:
      True{}

def dummy_mon() -> Mon:
  Mon{MA{}, False{}, Rect{0n, 0n, 0n, 0n}}

# First primary monitor of `l`, otherwise `def`.
def first_primary(fb: Mon, l: MonList) -> Mon:
  match l:
    case MNil{}:
      fb
    case MCons{+m, +rest}:
      match m:
        case Mon{+id, +p, +wk}:
          match p:
            case True{}:
              Mon{id, True{}, wk}
            case False{}:
              first_primary(fb, rest)

# Total primary choice for any list; the dummy is only returned for empty lists,
# which `select_monitor` maps to `None` before calling this.
def primary_mon(l: MonList) -> Mon:
  match l:
    case MNil{}:
      dummy_mon()
    case MCons{+m, +rest}:
      match m:
        case Mon{+id, +p, +wk}:
          match p:
            case True{}:
              Mon{id, True{}, wk}
            case False{}:
              first_primary(Mon{id, False{}, wk}, rest)

def pick_index(n: Nat, l: MonList, fb: Mon) -> Mon:
  match n l:
    case 0n MNil{}:
      fb
    case 0n MCons{+m, +rest}:
      m
    case 1n+p MNil{}:
      fb
    case 1n+p MCons{m, rest}:
      pick_index(p, rest, fb)

def pick_ma(l: MonList, fb: Mon) -> Mon:
  match l:
    case MNil{}:
      fb
    case MCons{+m, +rest}:
      match m:
        case Mon{+id, +p, +wk}:
          match id:
            case MA{}:
              Mon{MA{}, p, wk}
            case MB{}:
              pick_ma(rest, fb)
            case MC{}:
              pick_ma(rest, fb)

def pick_mb(l: MonList, fb: Mon) -> Mon:
  match l:
    case MNil{}:
      fb
    case MCons{+m, +rest}:
      match m:
        case Mon{+id, +p, +wk}:
          match id:
            case MA{}:
              pick_mb(rest, fb)
            case MB{}:
              Mon{MB{}, p, wk}
            case MC{}:
              pick_mb(rest, fb)

def pick_mc(l: MonList, fb: Mon) -> Mon:
  match l:
    case MNil{}:
      fb
    case MCons{+m, +rest}:
      match m:
        case Mon{+id, +p, +wk}:
          match id:
            case MA{}:
              pick_mc(rest, fb)
            case MB{}:
              pick_mc(rest, fb)
            case MC{}:
              Mon{MC{}, p, wk}

def pick_name(name: Mid, l: MonList, fb: Mon) -> Mon:
  match name:
    case MA{}:
      pick_ma(l, fb)
    case MB{}:
      pick_mb(l, fb)
    case MC{}:
      pick_mc(l, fb)

def len(l: MonList) -> Nat:
  match l:
    case MNil{}:
      0n
    case MCons{+m, +rest}:
      (1n + len(rest) : Nat)

def has_id(+id: Mid, l: MonList) -> Bool:
  match l:
    case MNil{}:
      False{}
    case MCons{+m, +rest}:
      Bool.or(has_id(id, rest), mid_eq(id, mon_mid(m)))

def is_some(m: Maybe<Mon>) -> Bool:
  match m:
    case None{}:
      False{}
    case Some{+x}:
      True{}

def sel_index(n: Nat, l: MonList) -> Maybe<Mon>:
  match l:
    case MNil{}:
      None{}
    case MCons{+m, +rest}:
      Some{pick_index(n, MCons{m, rest}, primary_mon(MCons{m, rest}))}

def sel_name(name: Mid, l: MonList) -> Maybe<Mon>:
  match l:
    case MNil{}:
      None{}
    case MCons{+m, +rest}:
      Some{pick_name(name, MCons{m, rest}, primary_mon(MCons{m, rest}))}

def sel_primary(l: MonList) -> Maybe<Mon>:
  match l:
    case MNil{}:
      None{}
    case MCons{+m, +rest}:
      Some{primary_mon(MCons{m, rest})}

def select_monitor(t: Target, l: MonList) -> Maybe<Mon>:
  match t:
    case TIndex{n}:
      sel_index(n, l)
    case TName{name}:
      sel_name(name, l)
    case TPrimary{}:
      sel_primary(l)

def conn_primary(l: MonList) -> Bool:
  match l:
    case MNil{}:
      False{}
    case MCons{+m, +rest}:
      True{}

def conn_index(n: Nat, l: MonList) -> Bool:
  match l:
    case MNil{}:
      False{}
    case MCons{+m, +rest}:
      Nat.is_lt(n, len(MCons{m, rest}))

def conn_name(name: Mid, l: MonList) -> Bool:
  match l:
    case MNil{}:
      False{}
    case MCons{+m, +rest}:
      has_id(name, MCons{m, rest})

def is_target_monitor_connected(t: Target, l: MonList) -> Bool:
  match t:
    case TIndex{n}:
      conn_index(n, l)
    case TName{name}:
      conn_name(name, l)
    case TPrimary{}:
      conn_primary(l)
# ----- Widget rect resolution ---------------------------------------------

type Anchor is Data:
  ATopLeft{}
  ATop{}
  ATopRight{}
  ALeft{}
  ACenter{}
  ARight{}
  ABottomLeft{}
  ABottom{}
  ABottomRight{}

type WinCfg is Data:
  WinCfg{monitor: Target, anchor: Anchor}

def pos(n: Nat) -> Nat:
  match n:
    case 0n:
      1n
    case 1n+p:
      (1n + p : Nat)

def anchor_dx(a: Anchor, area: Rect) -> Nat:
  match a:
    case ATopLeft{}:
      0n
    case ATop{}:
      Nat.div(rect_w(area), 2n)
    case ATopRight{}:
      rect_w(area)
    case ALeft{}:
      0n
    case ACenter{}:
      Nat.div(rect_w(area), 2n)
    case ARight{}:
      rect_w(area)
    case ABottomLeft{}:
      0n
    case ABottom{}:
      Nat.div(rect_w(area), 2n)
    case ABottomRight{}:
      rect_w(area)

def anchor_dy(a: Anchor, area: Rect) -> Nat:
  match a:
    case ATopLeft{}:
      0n
    case ATop{}:
      0n
    case ATopRight{}:
      0n
    case ALeft{}:
      Nat.div(rect_h(area), 2n)
    case ACenter{}:
      Nat.div(rect_h(area), 2n)
    case ARight{}:
      Nat.div(rect_h(area), 2n)
    case ABottomLeft{}:
      rect_h(area)
    case ABottom{}:
      rect_h(area)
    case ABottomRight{}:
      rect_h(area)

def area_of(m: Maybe<Mon>) -> Rect:
  match m:
    case None{}:
      Rect{0n, 0n, 1920n, 1080n}
    case Some{+x}:
      mon_work(x)

def selected_area(t: Target, l: MonList) -> Rect:
  area_of(select_monitor(t, l))

def resolve_widget_rect(cfg: WinCfg, w: Nat, h: Nat, l: MonList) -> Rect:
  match cfg:
    case WinCfg{+t, +a}:
      +area = selected_area(t, l)
      Rect{
        Nat.add(rect_x(area), anchor_dx(a, area)),
        Nat.add(rect_y(area), anchor_dy(a, area)),
        pos(w),
        pos(h),
      }

# ----- Edge snapping -------------------------------------------------------

def within(v: Nat, c: Nat, t: Nat) -> Bool:
  Nat.is_le(dist(c, v), t)

def snap_bool(v: Nat, c: Nat, t: Nat, take: Bool) -> Nat:
  match take:
    case True{}:
      c
    case False{}:
      v

# `wa` is the nearest candidate edge rect chosen by the caller; the snap
# decision modelled here is the one the Rust implementation applies per axis.
def snap_axis(+v: Nat, +c: Nat, +t: Nat) -> Nat:
  snap_bool(v, c, t, within(v, c, t))

def snap_rect_to_edges(r: Rect, +wa: Rect, +t: Nat) -> Rect:
  match r:
    case Rect{+x, +y, +w, +h}:
      Rect{snap_axis(x, rect_x(wa), t), snap_axis(y, rect_y(wa), t), w, h}

# ----- Hotkey chords -------------------------------------------------------

type Mod is Data:
  MAlt{}
  MCtrl{}
  MShift{}
  MWin{}

type Mods is Data:
  Mods{alt: Bool, ctrl: Bool, shift: Bool, win: Bool}

def empty_mods() -> Mods:
  Mods{False{}, False{}, False{}, False{}}

def set_mod(m: Mod, s: Mods) -> Mods:
  match m s:
    case MAlt{} Mods{+a, +c, +sh, +w}:
      Mods{True{}, c, sh, w}
    case MCtrl{} Mods{+a, +c, +sh, +w}:
      Mods{a, True{}, sh, w}
    case MShift{} Mods{+a, +c, +sh, +w}:
      Mods{a, c, True{}, w}
    case MWin{} Mods{+a, +c, +sh, +w}:
      Mods{a, c, sh, True{}}

type VKey is Data:
  VK{n: Nat}

type Token is Data:
  ModTok{m: Mod}
  KeyTok{k: VKey}

type Tokens is Data:
  TNil{}
  TCons{head: Token, tail: Tokens}

# A chord is folded left-to-right: modifier tokens set their bit, key tokens are
# only counted.
def key_count(ts: Tokens) -> Nat:
  match ts:
    case TNil{}:
      0n
    case TCons{+h, +t}:
      match h:
        case ModTok{+m}:
          key_count(t)
        case KeyTok{+k}:
          (1n + key_count(t) : Nat)

def fold_mods(ts: Tokens, acc: Mods) -> Mods:
  match ts:
    case TNil{}:
      acc
    case TCons{+h, +t}:
      match h:
        case ModTok{+m}:
          fold_mods(t, set_mod(m, acc))
        case KeyTok{+k}:
          fold_mods(t, acc)

# Exactly one non-modifier key token is accepted.
def valid_key_count(n: Nat) -> Bool:
  match n:
    case 0n:
      False{}
    case 1n:
      True{}
    case 1n+p:
      False{}

type Parsed is Data:
  Parsed{mods: Mods, norepeat: Bool, ok: Bool}

# `MOD_NOREPEAT` is unconditionally part of every parsed chord.
def parse_hotkey_chord(+ts: Tokens) -> Parsed:
  Parsed{fold_mods(ts, empty_mods()), True{}, valid_key_count(key_count(ts))}

def parsed_mods(p: Parsed) -> Mods:
  match p:
    case Parsed{+m, +nr, +ok}:
      m

def parsed_norepeat(p: Parsed) -> Bool:
  match p:
    case Parsed{+m, +nr, +ok}:
      nr

def parsed_ok(p: Parsed) -> Bool:
  match p:
    case Parsed{+m, +nr, +ok}:
      ok



# Does the list contain at least one primary monitor?
def has_primary(l: MonList) -> Bool:
  match l:
    case MNil{}:
      False{}
    case MCons{+m, +rest}:
      match m:
        case Mon{+id, +p, +wk}:
          match p:
            case True{}:
              True{}
            case False{}:
              has_primary(rest)
