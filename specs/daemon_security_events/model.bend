import Base

# ---------------------------------------------------------------------------
# T-2 formal model: daemon policy, webhook/loopback, bundle confinement, and
# window-event coalescing.  Definitions only; laws live in LAWS.bend and proofs
# in PROOF.bend.
# ---------------------------------------------------------------------------

# ----- Policy lattice -------------------------------------------------------

type Mode is Data:
  Strict{}
  Balanced{}
  Dev{}

type Cap is Data:
  BundleRead{}
  ExternalRead{}
  LocalNet{}
  RemoteNet{}
  ShmRead{}
  CommandRun{}
  ElevatedBuiltin{}
  UndeclaredAction{}

# Strict <= Balanced <= Dev: `permits` is monotone in the mode order.
def permits(m: Mode, c: Cap, granted: Bool) -> Bool:
  match m:
    case Dev{}:
      True{}
    case Balanced{}:
      match c:
        case BundleRead{}:
          True{}
        case LocalNet{}:
          True{}
        case ShmRead{}:
          True{}
        case ExternalRead{}:
          granted
        case RemoteNet{}:
          granted
        case CommandRun{}:
          granted
        case ElevatedBuiltin{}:
          granted
        case UndeclaredAction{}:
          False{}
    case Strict{}:
      match c:
        case UndeclaredAction{}:
          False{}
        case BundleRead{}:
          granted
        case LocalNet{}:
          granted
        case ShmRead{}:
          granted
        case ExternalRead{}:
          granted
        case RemoteNet{}:
          granted
        case CommandRun{}:
          granted
        case ElevatedBuiltin{}:
          granted

# Proof-relevant ordering used by the coalescing length bounds.
def le_rel(a: Nat, b: Nat) -> Type:
  match a:
    case 0n:
      Unit
    case 1n+ap:
      match b:
        case 0n:
          Empty
        case 1n+bp:
          le_rel(ap, bp)

# ----- Grants ---------------------------------------------------------------

type Wid is Data:
  W1{}
  W2{}

type GCap is Data:
  GRead{}
  GNet{}
  GExec{}

def wid_eq(a: Wid, b: Wid) -> Bool:
  match a b:
    case W1{} W1{}:
      True{}
    case W1{} W2{}:
      False{}
    case W2{} W1{}:
      False{}
    case W2{} W2{}:
      True{}

def cap_eq(a: GCap, b: GCap) -> Bool:
  match a b:
    case GRead{} GRead{}:
      True{}
    case GRead{} GNet{}:
      False{}
    case GRead{} GExec{}:
      False{}
    case GNet{} GRead{}:
      False{}
    case GNet{} GNet{}:
      True{}
    case GNet{} GExec{}:
      False{}
    case GExec{} GRead{}:
      False{}
    case GExec{} GNet{}:
      False{}
    case GExec{} GExec{}:
      True{}

type GrantList is Data:
  GNil{}
  GCons{w: Wid, c: GCap, rest: GrantList}

def has(g: GrantList, +w: Wid, +c: GCap) -> Bool:
  match g:
    case GNil{}:
      False{}
    case GCons{gw, gc, rest}:
      Bool.or(has(rest, w, c), Bool.and(wid_eq(gw, w), cap_eq(gc, c)))

# `approve` conses the grant; the entitlement set is observed through `has`.
def approve(g: GrantList, w: Wid, c: GCap) -> GrantList:
  GCons{w, c, g}

# ----- Loopback origin / webhook -------------------------------------------

type Origin is Data:
  ONoOrigin{}
  OLocal4{}
  OLocal6{}
  OLocalName{}
  OLook4{}
  OLookName{}
  OForeign{}
  OMalformed{}

def origin_loopback(o: Origin) -> Bool:
  match o:
    case ONoOrigin{}:
      True{}
    case OLocal4{}:
      True{}
    case OLocal6{}:
      True{}
    case OLocalName{}:
      True{}
    case OLook4{}:
      False{}
    case OLookName{}:
      False{}
    case OForeign{}:
      False{}
    case OMalformed{}:
      False{}

type Verdict is Data:
  VMalformed{}
  VBadOrigin{}
  VUnauth{}
  VMethod{}
  VPath{}
  VJson{}
  VOk{}

def status_code(v: Verdict) -> Nat:
  match v:
    case VMalformed{}:
      400n
    case VBadOrigin{}:
      403n
    case VUnauth{}:
      401n
    case VMethod{}:
      405n
    case VPath{}:
      404n
    case VJson{}:
      400n
    case VOk{}:
      200n

# Precedence: malformed -> origin -> auth -> method -> path -> JSON -> 200.
def webhook_tail(origin_ok: Bool, auth: Bool, post: Bool, path_ok: Bool, json_ok: Bool) -> Verdict:
  match origin_ok:
    case False{}:
      VBadOrigin{}
    case True{}:
      match auth:
        case False{}:
          VUnauth{}
        case True{}:
          match post:
            case False{}:
              VMethod{}
            case True{}:
              match path_ok:
                case False{}:
                  VPath{}
                case True{}:
                  match json_ok:
                    case True{}:
                      VOk{}
                    case False{}:
                      VJson{}

def webhook(malformed: Bool, origin: Origin, auth: Bool, post: Bool, path_ok: Bool, json_ok: Bool) -> Verdict:
  match malformed:
    case True{}:
      VMalformed{}
    case False{}:
      webhook_tail(origin_loopback(origin), auth, post, path_ok, json_ok)

# A WebhookPush is emitted exactly on 200 OK.
def has_push(v: Verdict) -> Bool:
  match v:
    case VOk{}:
      True{}
    case VMalformed{}:
      False{}
    case VBadOrigin{}:
      False{}
    case VUnauth{}:
      False{}
    case VMethod{}:
      False{}
    case VPath{}:
      False{}
    case VJson{}:
      False{}

def is_ok(v: Verdict) -> Bool:
  match v:
    case VOk{}:
      True{}
    case VMalformed{}:
      False{}
    case VBadOrigin{}:
      False{}
    case VUnauth{}:
      False{}
    case VMethod{}:
      False{}
    case VPath{}:
      False{}
    case VJson{}:
      False{}

# ----- Bundle paths / entry limits -----------------------------------------

type RelPath is Data:
  PSafe{}
  PSafeNested{}
  PParent{}
  PParentInner{}
  PLeadingSlash{}
  PLeadingBackslash{}
  PDrive{}
  PEmpty{}
  PDot{}

def path_ok(p: RelPath) -> Bool:
  match p:
    case PSafe{}:
      True{}
    case PSafeNested{}:
      True{}
    case PParent{}:
      False{}
    case PParentInner{}:
      False{}
    case PLeadingSlash{}:
      False{}
    case PLeadingBackslash{}:
      False{}
    case PDrive{}:
      False{}
    case PEmpty{}:
      False{}
    case PDot{}:
      False{}

def size_ok(size: Nat, limit: Nat) -> Bool:
  Nat.is_le(size, limit)

def entry_ok(p: RelPath, size: Nat, limit: Nat) -> Bool:
  Bool.and(path_ok(p), size_ok(size, limit))

# Export and import must agree on which entries are acceptable.
def export_accepts(p: RelPath, size: Nat, limit: Nat) -> Bool:
  entry_ok(p, size, limit)

def import_accepts(p: RelPath, size: Nat, limit: Nat) -> Bool:
  entry_ok(p, size, limit)

type Entry is Data:
  Entry{p: RelPath, size: Nat}

type Entries is Data:
  ENil{}
  ECons{head: Entry, tail: Entries}

type Validity is Data:
  Valid{}
  Invalid{}

# Constructor-driven size comparison so proofs can reduce it by case analysis.
def size_validity(size: Nat, limit: Nat) -> Validity:
  match size:
    case 0n:
      Valid{}
    case 1n+sp:
      match limit:
        case 0n:
          Invalid{}
        case 1n+lp:
          size_validity(sp, lp)

def entry_validity(p: RelPath, size: Nat, limit: Nat) -> Validity:
  match p:
    case PSafe{}:
      size_validity(size, limit)
    case PSafeNested{}:
      size_validity(size, limit)
    case PParent{}:
      Invalid{}
    case PParentInner{}:
      Invalid{}
    case PLeadingSlash{}:
      Invalid{}
    case PLeadingBackslash{}:
      Invalid{}
    case PDrive{}:
      Invalid{}
    case PEmpty{}:
      Invalid{}
    case PDot{}:
      Invalid{}

def combine_validity(a: Validity, b: Validity) -> Validity:
  match a:
    case Invalid{}:
      Invalid{}
    case Valid{}:
      match b:
        case Invalid{}:
          Invalid{}
        case Valid{}:
          Valid{}

# Validate-everything-first import: one invalid entry (bad path or oversized)
# rejects the whole archive, so a rejected import writes nothing.
def all_validity(xs: Entries, +limit: Nat) -> Validity:
  match xs:
    case ENil{}:
      Valid{}
    case ECons{h, t}:
      match h:
        case Entry{p, s}:
          combine_validity(entry_validity(p, s, limit), all_validity(t, limit))

def entries_len(xs: Entries) -> Nat:
  match xs:
    case ENil{}:
      0n
    case ECons{h, t}:
      (1n + entries_len(t) : Nat)

def writes_if(xs: Entries, v: Validity) -> Nat:
  match v:
    case Valid{}:
      entries_len(xs)
    case Invalid{}:
      0n

def import_writes(+xs: Entries, +limit: Nat) -> Nat:
  writes_if(xs, all_validity(xs, limit))

# ----- Window-event coalescing ---------------------------------------------

type Ev is Data:
  EClick{i: Wid, n: Nat}
  EWheel{i: Wid, d: Nat}
  EHover{i: Wid, n: Nat}
  EPointer{i: Wid, n: Nat}
  EResize{i: Wid, w: Nat, finished: Bool}
  EOther{n: Nat}

type EvList is Data:
  VNil{}
  VCons{head: Ev, tail: EvList}

type ClickEv is Data:
  ClickEv{i: Wid, n: Nat}

type WAcc is Data:
  ANone{}
  ASome{d: Nat}

# Addition that recurses on the right operand, so sum_add(x, 0) = x
# definitionally and associativity is a one-line induction on the 3rd arg.
def sum_add(a: Nat, b: Nat) -> Nat:
  match b:
    case 0n:
      a
    case 1n+bp:
      (1n + sum_add(a, bp) : Nat)

def acc_add(a: WAcc, d: Nat) -> WAcc:
  match a:
    case ANone{}:
      ASome{d}
    case ASome{ad}:
      ASome{sum_add(ad, d)}

def acc_combine(b: WAcc, a: WAcc) -> WAcc:
  match b:
    case ANone{}:
      a
    case ASome{bd}:
      match a:
        case ANone{}:
          ASome{bd}
        case ASome{ad}:
          ASome{sum_add(bd, ad)}

def acc_len(a: WAcc) -> Nat:
  match a:
    case ANone{}:
      0n
    case ASome{d}:
      1n

def acc_val(a: WAcc) -> Nat:
  match a:
    case ANone{}:
      0n
    case ASome{d}:
      d

# Pass 1: per-widget deduplication of Hover, Pointer, and in-progress Resize.
# Events for the other widget pass through untouched; finished Resizes are
# always preserved.
def keep_if(eq: Bool, seen: Bool, ev: Ev, rest: EvList) -> EvList:
  match eq:
    case True{}:
      match seen:
        case True{}:
          rest
        case False{}:
          VCons{ev, rest}
    case False{}:
      VCons{ev, rest}

def dedup_for(+w: Wid, +xs: EvList, +sh: Bool, +sp: Bool, +sr: Bool) -> EvList:
  match xs:
    case VNil{}:
      VNil{}
    case VCons{h, t}:
      match h:
        case EClick{i, n}:
          VCons{EClick{i, n}, dedup_for(w, t, sh, sp, sr)}
        case EWheel{i, d}:
          VCons{EWheel{i, d}, dedup_for(w, t, sh, sp, sr)}
        case EHover{+i, n}:
          keep_if(wid_eq(i, w), sh, EHover{i, n}, dedup_for(w, t, Bool.or(wid_eq(i, w), sh), sp, sr))
        case EPointer{+i, n}:
          keep_if(wid_eq(i, w), sp, EPointer{i, n}, dedup_for(w, t, sh, Bool.or(wid_eq(i, w), sp), sr))
        case EResize{+i, rw, finished}:
          match finished:
            case True{}:
              VCons{EResize{i, rw, True{}}, dedup_for(w, t, sh, sp, Bool.or(wid_eq(i, w), sr))}
            case False{}:
              keep_if(wid_eq(i, w), sr, EResize{i, rw, False{}}, dedup_for(w, t, sh, sp, Bool.or(wid_eq(i, w), sr)))
        case EOther{n}:
          VCons{EOther{n}, dedup_for(w, t, sh, sp, sr)}

def dedup_state(xs: EvList) -> EvList:
  dedup_for(W2{}, dedup_for(W1{}, xs, False{}, False{}, False{}), False{}, False{}, False{})

# Pass 2: per-widget Wheel merging between same-widget Clicks, flushing pending
# per-widget sums immediately before same-widget EClick and at VNil.
def emit_wheel(w: Wid, a: WAcc, rest: EvList) -> EvList:
  match a:
    case ANone{}:
      rest
    case ASome{d}:
      VCons{EWheel{w, d}, rest}

def flush_end(a1: WAcc, a2: WAcc) -> EvList:
  emit_wheel(W1{}, a1, emit_wheel(W2{}, a2, VNil{}))

def mw2(+xs: EvList, a1: WAcc, a2: WAcc) -> EvList:
  match xs:
    case VNil{}:
      flush_end(a1, a2)
    case VCons{h, t}:
      match h:
        case EWheel{i, d}:
          match i:
            case W1{}:
              mw2(t, acc_add(a1, d), a2)
            case W2{}:
              mw2(t, a1, acc_add(a2, d))
        case EClick{i, n}:
          match i:
            case W1{}:
              emit_wheel(W1{}, a1, VCons{EClick{W1{}, n}, mw2(t, ANone{}, a2)})
            case W2{}:
              emit_wheel(W2{}, a2, VCons{EClick{W2{}, n}, mw2(t, a1, ANone{})})
        case EHover{i, n}:
          VCons{EHover{i, n}, mw2(t, a1, a2)}
        case EPointer{i, n}:
          VCons{EPointer{i, n}, mw2(t, a1, a2)}
        case EResize{i, rw, finished}:
          VCons{EResize{i, rw, finished}, mw2(t, a1, a2)}
        case EOther{n}:
          VCons{EOther{n}, mw2(t, a1, a2)}

def merge_wheels(xs: EvList) -> EvList:
  mw2(xs, ANone{}, ANone{})

def coalesce(xs: EvList) -> EvList:
  merge_wheels(dedup_state(xs))

def ev_len(xs: EvList) -> Nat:
  match xs:
    case VNil{}:
      0n
    case VCons{h, t}:
      (1n + ev_len(t) : Nat)

def count_if(eq: Bool, rest: Nat) -> Nat:
  match eq:
    case True{}:
      (1n + rest : Nat)
    case False{}:
      rest

def count_hover(+w: Wid, xs: EvList) -> Nat:
  match xs:
    case VNil{}:
      0n
    case VCons{h, t}:
      match h:
        case EHover{i, n}:
          count_if(wid_eq(i, w), count_hover(w, t))
        case EClick{i, n}:
          count_hover(w, t)
        case EWheel{i, d}:
          count_hover(w, t)
        case EPointer{i, n}:
          count_hover(w, t)
        case EResize{i, rw, finished}:
          count_hover(w, t)
        case EOther{n}:
          count_hover(w, t)

def count_pointer(+w: Wid, xs: EvList) -> Nat:
  match xs:
    case VNil{}:
      0n
    case VCons{h, t}:
      match h:
        case EPointer{i, n}:
          count_if(wid_eq(i, w), count_pointer(w, t))
        case EClick{i, n}:
          count_pointer(w, t)
        case EWheel{i, d}:
          count_pointer(w, t)
        case EHover{i, n}:
          count_pointer(w, t)
        case EResize{i, rw, finished}:
          count_pointer(w, t)
        case EOther{n}:
          count_pointer(w, t)

def count_inprogress(+w: Wid, xs: EvList) -> Nat:
  match xs:
    case VNil{}:
      0n
    case VCons{h, t}:
      match h:
        case EResize{i, rw, finished}:
          match finished:
            case False{}:
              count_if(wid_eq(i, w), count_inprogress(w, t))
            case True{}:
              count_inprogress(w, t)
        case EClick{i, n}:
          count_inprogress(w, t)
        case EWheel{i, d}:
          count_inprogress(w, t)
        case EHover{i, n}:
          count_inprogress(w, t)
        case EPointer{i, n}:
          count_inprogress(w, t)
        case EOther{n}:
          count_inprogress(w, t)

def count_finished(+w: Wid, xs: EvList) -> Nat:
  match xs:
    case VNil{}:
      0n
    case VCons{h, t}:
      match h:
        case EResize{i, rw, finished}:
          match finished:
            case True{}:
              count_if(wid_eq(i, w), count_finished(w, t))
            case False{}:
              count_finished(w, t)
        case EClick{i, n}:
          count_finished(w, t)
        case EWheel{i, d}:
          count_finished(w, t)
        case EHover{i, n}:
          count_finished(w, t)
        case EPointer{i, n}:
          count_finished(w, t)
        case EOther{n}:
          count_finished(w, t)

def clicks(xs: EvList) -> List<ClickEv>:
  match xs:
    case VNil{}:
      Nil{}
    case VCons{h, t}:
      match h:
        case EClick{i, n}:
          ClickEv{i, n} <> clicks(t)
        case EWheel{i, d}:
          clicks(t)
        case EHover{i, n}:
          clicks(t)
        case EPointer{i, n}:
          clicks(t)
        case EResize{i, rw, finished}:
          clicks(t)
        case EOther{n}:
          clicks(t)

def add_if(eq: Bool, acc: Nat, d: Nat) -> Nat:
  match eq:
    case True{}:
      sum_add(acc, d)
    case False{}:
      acc

# Multi-segment per-widget wheel delta sums split at every same-widget EClick.
def wheel_segments_acc(xs: EvList, +w: Wid, acc: Nat) -> List<Nat>:
  match xs:
    case VNil{}:
      acc <> Nil{}
    case VCons{h, t}:
      match h:
        case EWheel{i, d}:
          wheel_segments_acc(t, w, add_if(wid_eq(i, w), acc, d))
        case EClick{i, n}:
          match i w:
            case W1{} W1{}:
              acc <> wheel_segments_acc(t, W1{}, 0n)
            case W1{} W2{}:
              wheel_segments_acc(t, W2{}, acc)
            case W2{} W1{}:
              wheel_segments_acc(t, W1{}, acc)
            case W2{} W2{}:
              acc <> wheel_segments_acc(t, W2{}, 0n)
        case EHover{i, n}:
          wheel_segments_acc(t, w, acc)
        case EPointer{i, n}:
          wheel_segments_acc(t, w, acc)
        case EResize{i, rw, finished}:
          wheel_segments_acc(t, w, acc)
        case EOther{n}:
          wheel_segments_acc(t, w, acc)

def wheel_segments(w: Wid, xs: EvList) -> List<Nat>:
  wheel_segments_acc(xs, w, 0n)

# Per-segment count of EWheel events for widget w (proves genuine merging).
def wheel_counts_acc(xs: EvList, +w: Wid, c: Nat) -> List<Nat>:
  match xs:
    case VNil{}:
      c <> Nil{}
    case VCons{h, t}:
      match h:
        case EWheel{i, d}:
          wheel_counts_acc(t, w, count_if(wid_eq(i, w), c))
        case EClick{i, n}:
          match i w:
            case W1{} W1{}:
              c <> wheel_counts_acc(t, W1{}, 0n)
            case W1{} W2{}:
              wheel_counts_acc(t, W2{}, c)
            case W2{} W1{}:
              wheel_counts_acc(t, W1{}, c)
            case W2{} W2{}:
              c <> wheel_counts_acc(t, W2{}, 0n)
        case EHover{i, n}:
          wheel_counts_acc(t, w, c)
        case EPointer{i, n}:
          wheel_counts_acc(t, w, c)
        case EResize{i, rw, finished}:
          wheel_counts_acc(t, w, c)
        case EOther{n}:
          wheel_counts_acc(t, w, c)

def wheel_counts(w: Wid, xs: EvList) -> List<Nat>:
  wheel_counts_acc(xs, w, 0n)

def is_le_one(n: Nat) -> Bool:
  match n:
    case 0n:
      True{}
    case 1n+p:
      match p:
        case 0n:
          True{}
        case 1n+pp:
          False{}

def all_le_one(ns: List<Nat>) -> Bool:
  match ns:
    case Nil{}:
      True{}
    case h <> t:
      Bool.and(is_le_one(h), all_le_one(t))
