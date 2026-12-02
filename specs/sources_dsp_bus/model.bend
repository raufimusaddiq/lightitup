import Base

# ===========================================================================
# T-6 formal model: TopicBus, markdown tasks, single-pass interpolation, and
# audio FFT band bounds.  Definitions only; laws live in LAWS.bend and proofs
# in PROOF.bend.
# ===========================================================================

# ---------------------------------------------------------------------------
# 1. TopicBus state machine
#
# Topics are modelled by a finite three-constructor abstraction of arbitrary
# string topic names.  Everything that varies at runtime -- live payloads,
# TTL deadlines, mock payloads, time, and values -- is universally quantified.
# ---------------------------------------------------------------------------

# Proof-relevant `a <= b`, used by the markdown and FFT laws.
def le_rel(a: Nat, b: Nat) -> Data:
  match a:
    case 0n:
      Unit
    case 1n+ap:
      match b:
        case 0n:
          Empty
        case 1n+bp:
          le_rel(ap, bp)

# Structural `deadline <= now` used by the bus.
def le(+a: Nat, +b: Nat) -> Bool:
  match a:
    case 0n:
      True{}
    case 1n+ap:
      match b:
        case 0n:
          False{}
        case 1n+bp:
          le(ap, bp)

type Topic is Data:
  TA{}
  TB{}
  TC{}

# Each field is the optional payload/deadline for one topic.
type Entries is Data:
  Entries{a: Maybe<&2, Nat>, b: Maybe<&2, Nat>, c: Maybe<&2, Nat>}

def lookup(+t: Topic, +e: Entries) -> Maybe<&2, Nat>:
  match t:
    case TA{}:
      match e:
        case Entries{a, b, c}:
          a
    case TB{}:
      match e:
        case Entries{a, b, c}:
          b
    case TC{}:
      match e:
        case Entries{a, b, c}:
          c

def put(+t: Topic, +v: Maybe<&2, Nat>, +e: Entries) -> Entries:
  match t:
    case TA{}:
      match e:
        case Entries{a, b, c}:
          Entries{v, b, c}
    case TB{}:
      match e:
        case Entries{a, b, c}:
          Entries{a, v, c}
    case TC{}:
      match e:
        case Entries{a, b, c}:
          Entries{a, b, v}

def store(+t: Topic, +v: Nat, +e: Entries) -> Entries:
  put(t, Some{v}, e)

def clear_at(+t: Topic, +e: Entries) -> Entries:
  put(t, None{}, e)

type Bus is Data:
  Bus{live: Entries, ttl: Entries, mocks: Entries}

def pick(+live: Maybe<&2, Nat>, +mock: Maybe<&2, Nat>) -> Maybe<&2, Nat>:
  match mock:
    case Some{v}:
      Some{v}
    case None{}:
      live

def get_data(+s: Bus, +t: Topic) -> Maybe<&2, Nat>:
  match s:
    case Bus{l, d, m}:
      pick(lookup(t, l), lookup(t, m))

def snapshot(+s: Bus) -> Entries:
  match s:
    case Bus{l, d, m}:
      match l m:
        case Entries{la, lb, lc} Entries{ma, mb, mc}:
          Entries{pick(la, ma), pick(lb, mb), pick(lc, mc)}

def live_at(+s: Bus, +t: Topic) -> Maybe<&2, Nat>:
  match s:
    case Bus{l, d, m}:
      lookup(t, l)

def ttl_at(+s: Bus, +t: Topic) -> Maybe<&2, Nat>:
  match s:
    case Bus{l, d, m}:
      lookup(t, d)

def mock_at(+s: Bus, +t: Topic) -> Maybe<&2, Nat>:
  match s:
    case Bus{l, d, m}:
      lookup(t, m)

def publish(+s: Bus, +t: Topic, +v: Nat) -> Bus:
  match s:
    case Bus{l, d, m}:
      Bus{store(t, v, l), clear_at(t, d), m}

# `TtlMillis 0` is the model of `Some(0)`; both `TtlNone` and `TtlMillis 0`
# clear any existing deadline.
type Ttl is Data:
  TtlNone{}
  TtlMillis{n: Nat}

def deadline(+a: Ttl, +now: Nat) -> Maybe<&2, Nat>:
  match a:
    case TtlNone{}:
      None{}
    case TtlMillis{n}:
      match n:
        case 0n:
          None{}
        case 1n+p:
          Some{Nat.add(now, 1n+p)}

def publish_with_ttl(
  +s: Bus, +t: Topic, +v: Nat, +a: Ttl, +now: Nat
) -> Bus:
  match s:
    case Bus{l, d, m}:
      Bus{store(t, v, l), put(t, deadline(a, now), d), m}

def set_mock(+s: Bus, +t: Topic, +v: Nat) -> Bus:
  match s:
    case Bus{l, d, m}:
      Bus{l, d, store(t, v, m)}

def clear_mock(+s: Bus, +t: Topic) -> Bus:
  match s:
    case Bus{l, d, m}:
      Bus{l, d, clear_at(t, m)}

# Structural "deadline <= now".
def expired(+d: Maybe<&2, Nat>, +now: Nat) -> Bool:
  match d:
    case None{}:
      False{}
    case Some{dl}:
      le(dl, now)

def prune_if(
  +live: Maybe<&2, Nat>, +is_expired: Bool, +deadline: Maybe<&2, Nat>
) -> Maybe<&2, Nat>:
  match is_expired:
    case True{}:
      None{}
    case False{}:
      live

def prune_slot(+live: Maybe<&2, Nat>, +deadline: Maybe<&2, Nat>, +now: Nat) -> Maybe<&2, Nat>:
  prune_if(live, expired(deadline, now), deadline)

def prune_deadline(
  +deadline: Maybe<&2, Nat>, +now: Nat
) -> Maybe<&2, Nat>:
  prune_if(deadline, expired(deadline, now), deadline)

def prune_entries(+live: Entries, +deadlines: Entries, +now: Nat) -> Entries:
  match live deadlines:
    case Entries{la, lb, lc} Entries{da, db, dc}:
      Entries{
        prune_slot(la, da, now),
        prune_slot(lb, db, now),
        prune_slot(lc, dc, now)
      }

def prune_deadlines(+deadlines: Entries, +now: Nat) -> Entries:
  match deadlines:
    case Entries{da, db, dc}:
      Entries{
        prune_deadline(da, now),
        prune_deadline(db, now),
        prune_deadline(dc, now)
      }

def prune_expired(+s: Bus, +now: Nat) -> Bus:
  match s:
    case Bus{l, +d, m}:
      Bus{prune_entries(l, d, now), prune_deadlines(d, now), m}

# Distinct topic pairs for the per-topic isolation laws.
type TPair is Data:
  PAB{}
  PBA{}
  PAC{}
  PCA{}
  PBC{}
  PCB{}

def pair_a(+p: TPair) -> Topic:
  match p:
    case PAB{}:
      TA{}
    case PBA{}:
      TB{}
    case PAC{}:
      TA{}
    case PCA{}:
      TC{}
    case PBC{}:
      TB{}
    case PCB{}:
      TC{}

def pair_b(+p: TPair) -> Topic:
  match p:
    case PAB{}:
      TB{}
    case PBA{}:
      TA{}
    case PAC{}:
      TC{}
    case PCA{}:
      TA{}
    case PBC{}:
      TC{}
    case PCB{}:
      TB{}

# ---------------------------------------------------------------------------
# 2. Markdown task parsing and toggle
# ---------------------------------------------------------------------------

type Bullet is Data:
  Dash{}
  Star{}

type RawLine is Data:
  RTask{indent: Nat, bullet: Bullet, checked: Bool, text: Nat}
  RPlain{tag: Nat}

type Item is Data:
  Item{line: Nat, checked: Bool, text: Nat}

type Parsed is Data:
  Parsed{items: List<&2, Item>, total: Nat, completed: Nat, remaining: Nat}

def item_len(+xs: List<&2, Item>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case Con{h, t}:
      1n+item_len(t)

def parsed_items(+p: Parsed) -> List<&2, Item>:
  match p:
    case Parsed{items, total, completed, remaining}:
      items

def parsed_total(+p: Parsed) -> Nat:
  match p:
    case Parsed{items, total, completed, remaining}:
      total

def parsed_completed(+p: Parsed) -> Nat:
  match p:
    case Parsed{items, total, completed, remaining}:
      completed

def parsed_remaining(+p: Parsed) -> Nat:
  match p:
    case Parsed{items, total, completed, remaining}:
      remaining

def scan_step(+p: Parsed, +line: Nat, +checked: Bool, +text: Nat) -> Parsed:
  match p:
    case Parsed{items, total, completed, remaining}:
      match checked:
        case True{}:
          Parsed{
            Item{line, True{}, text} <> items,
            1n+total,
            1n+completed,
            remaining
          }
        case False{}:
          Parsed{
            Item{line, False{}, text} <> items,
            1n+total,
            completed,
            1n+remaining
          }

def scan(+xs: List<&2, RawLine>, +line: Nat) -> Parsed:
  match xs:
    case Nil{}:
      Parsed{Nil{}, 0n, 0n, 0n}
    case Con{h, t}:
      match h:
        case RPlain{tag}:
          scan(t, 1n+line)
        case RTask{indent, bullet, checked, text}:
          scan_step(scan(t, 1n+line), line, checked, text)

def parse(+xs: List<&2, RawLine>) -> Parsed:
  scan(xs, 1n)

# Strictly increasing line numbers, each at least `start`.
def inc_below(+start: Nat, +xs: List<&2, Item>) -> Type:
  match xs:
    case Nil{}:
      Unit
    case Con{h, t}:
      match h:
        case Item{line, checked, text}:
          le_rel(start, line) & inc_below(1n+line, t)

# ---------------------------------------------------------------------------
# Toggle a markdown task at a 0-based position.
# ---------------------------------------------------------------------------

type Line is Data:
  Task{indent: Nat, bullet: Bullet, checked: Bool, text: Nat}
  Plain{tag: Nat}

def flip_line(+l: Line) -> Line:
  match l:
    case Task{indent, bullet, checked, text}:
      Task{indent, bullet, Bool.not(checked), text}
    case Plain{tag}:
      Plain{tag}

def toggle_at(+n: Nat, +xs: List<&2, Line>) -> List<&2, Line>:
  match n:
    case 0n:
      match xs:
        case Nil{}:
          Nil{}
        case Con{h, t}:
          flip_line(h) <> t
    case 1n+p:
      match xs:
        case Nil{}:
          Nil{}
        case Con{h, t}:
          h <> toggle_at(p, t)

def line_len(+xs: List<&2, Line>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case Con{h, t}:
      1n+line_len(t)

def indent_at(+n: Nat, +xs: List<&2, Line>) -> Maybe<&2, Nat>:
  match n:
    case 0n:
      match xs:
        case Nil{}:
          None{}
        case Con{h, t}:
          match h:
            case Task{indent, bullet, checked, text}:
              Some{indent}
            case Plain{tag}:
              None{}
    case 1n+p:
      match xs:
        case Nil{}:
          None{}
        case Con{h, t}:
          indent_at(p, t)

def text_at(+n: Nat, +xs: List<&2, Line>) -> Maybe<&2, Nat>:
  match n:
    case 0n:
      match xs:
        case Nil{}:
          None{}
        case Con{h, t}:
          match h:
            case Task{indent, bullet, checked, text}:
              Some{text}
            case Plain{tag}:
              None{}
    case 1n+p:
      match xs:
        case Nil{}:
          None{}
        case Con{h, t}:
          text_at(p, t)

# A split view of a task list makes "only the selected line changes" and
# "completed moves by exactly one" literal.
type Split is Data:
  Split{pre: List<&2, Line>, target: Line, post: List<&2, Line>}

def bit(+b: Bool) -> Nat:
  match b:
    case True{}:
      1n
    case False{}:
      0n

def line_completed(+l: Line) -> Nat:
  match l:
    case Task{indent, bullet, checked, text}:
      bit(checked)
    case Plain{tag}:
      0n

def list_completed(+xs: List<&2, Line>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case Con{h, t}:
      Nat.add(line_completed(h), list_completed(t))

def completed_split(+s: Split) -> Nat:
  match s:
    case Split{pre, target, post}:
      Nat.add(line_completed(target), Nat.add(list_completed(pre), list_completed(post)))

def toggle_split(+s: Split) -> Split:
  match s:
    case Split{pre, target, post}:
      Split{pre, flip_line(target), post}

def split_pre(+s: Split) -> List<&2, Line>:
  match s:
    case Split{pre, target, post}:
      pre

def split_post(+s: Split) -> List<&2, Line>:
  match s:
    case Split{pre, target, post}:
      post

def split_target(+s: Split) -> Line:
  match s:
    case Split{pre, target, post}:
      target

def target_indent(+l: Line) -> Nat:
  match l:
    case Task{indent, bullet, checked, text}:
      indent
    case Plain{tag}:
      0n

# ---------------------------------------------------------------------------
# 3. Single-pass template / secret interpolation
# ---------------------------------------------------------------------------

type Str is Data:
  TNil{}
  TCons{ch: Nat, rest: Str}

def sappend(+a: Str, +b: Str) -> Str:
  match a:
    case TNil{}:
      b
    case TCons{c, t}:
      TCons{c, sappend(t, b)}

type Key is Data:
  K1{}
  K2{}

type Env is Data:
  Env{
    p1: Maybe<&2, Str>,
    p2: Maybe<&2, Str>,
    s1: Maybe<&2, Str>,
    s2: Maybe<&2, Str>
  }

type Tok is Data:
  Lit{s: Str}
  Param{k: Key}
  Secret{k: Key}

def env_param(+e: Env, +k: Key) -> Maybe<&2, Str>:
  match e:
    case Env{p1, p2, s1, s2}:
      match k:
        case K1{}:
          p1
        case K2{}:
          p2

def env_secret(+e: Env, +k: Key) -> Maybe<&2, Str>:
  match e:
    case Env{p1, p2, s1, s2}:
      match k:
        case K1{}:
          s1
        case K2{}:
          s2

def found_value(+rest: Maybe<&2, Str>, +found: Maybe<&2, Str>) -> Maybe<&2, Str>:
  match rest:
    case None{}:
      None{}
    case Some{tail}:
      match found:
        case None{}:
          None{}
        case Some{v}:
          Some{sappend(v, tail)}

def interp_step(+h: Tok, +rest: Maybe<&2, Str>, +e: Env) -> Maybe<&2, Str>:
  match h:
    case Lit{s}:
      match rest:
        case None{}:
          None{}
        case Some{tail}:
          Some{sappend(s, tail)}
    case Param{k}:
      found_value(rest, env_param(e, k))
    case Secret{k}:
      found_value(rest, env_secret(e, k))

def interp(+ts: List<&2, Tok>, +e: Env) -> Maybe<&2, Str>:
  match ts:
    case Nil{}:
      Some{TNil{}}
    case Con{h, t}:
      interp_step(h, interp(t, e), e)

# ---------------------------------------------------------------------------
# 4. Audio FFT band bounds and RMS/peak
#
# Magnitudes are non-negative integers (a discretised, finite stand-in for the
# real FFT magnitudes).  Payload values are universally quantified.
# ---------------------------------------------------------------------------

def nlen(xs: List<&2, Nat>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case Con{h, t}:
      1n+nlen(t)

# `sum_sq` sums already-squared sample values; `peak_sq` is their maximum.
def sum_sq(xs: List<&2, Nat>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case Con{h, t}:
      Nat.add(h, sum_sq(t))

def nmax(+a: Nat, +b: Nat) -> Nat:
  match a b:
    case 0n _:
      b
    case 1n+ap 0n:
      1n+ap
    case 1n+ap 1n+bp:
      1n+nmax(ap, bp)

def peak(xs: List<&2, Nat>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case Con{h, t}:
      nmax(h, peak(t))

def peak_sq(xs: List<&2, Nat>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case Con{h, t}:
      nmax(h, peak_sq(t))

# Proof-relevant "every element is <= b".
def all_le(+b: Nat, xs: List<&2, Nat>) -> Type:
  match xs:
    case Nil{}:
      Unit
    case Con{h, t}:
      le_rel(h, b) & all_le(b, t)

# Proof-relevant "every element is zero".
def is_zero(+n: Nat) -> Type:
  match n:
    case 0n:
      Unit
    case 1n+p:
      Empty

def all_zero(xs: List<&2, Nat>) -> Type:
  match xs:
    case Nil{}:
      Unit
    case Con{h, t}:
      is_zero(h) & all_zero(t)

def nb(+n: Nat) -> Nat:
  match n:
    case 0n:
      1n
    case 1n+p:
      1n+p

def bands_tail(+n: Nat) -> List<&2, Nat>:
  match n:
    case 0n:
      Nil{}
    case 1n+p:
      0n <> bands_tail(p)

# Band 0 is the peak over the whole magnitude list (so it includes the lowest
# non-DC bin); the remaining bands are modelled as zero.  The bounds below are
# exactly the properties the Rust implementation must satisfy.
def bands(mags: List<&2, Nat>, +n: Nat) -> List<&2, Nat>:
  match n:
    case 0n:
      peak(mags) <> Nil{}
    case 1n+p:
      peak(mags) <> bands_tail(p)

def lhead(xs: List<&2, Nat>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case Con{h, t}:
      h

# RMS (squared) never exceeds peak (squared): for squared samples,
# sum_i <= n * max_i (the elementwise form of rms^2 <= peak^2).
def rms_le_peak(+xs: List<&2, Nat>) -> Type:
  le_rel(sum_sq(xs), Nat.mul(nlen(xs), peak_sq(xs)))
