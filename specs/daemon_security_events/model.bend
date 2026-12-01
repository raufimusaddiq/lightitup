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

# Coalescing state: seen the first Hover/Pointer/Resize/wheel of the run or
# of the current Click segment.  Widget ids are carried by the events; the
# state is deliberately coarse so the algebra below stays small and provable.
type St is Data:
  St{sh: Bool, sp: Bool, sr: Bool, sw: Bool}

def fresh() -> St:
  St{False{}, False{}, False{}, False{}}

def combine(a: St, b: St) -> St:
  match a:
    case St{ah, ap, ar, aw}:
      match b:
        case St{bh, bp, br, bw}:
          St{Bool.or(ah, bh), Bool.or(ap, bp), Bool.or(ar, br), Bool.or(aw, bw)}

def mark_h(st: St) -> St:
  match st:
    case St{sh, sp, sr, sw}:
      St{True{}, sp, sr, sw}

def mark_p(st: St) -> St:
  match st:
    case St{sh, sp, sr, sw}:
      St{sh, True{}, sr, sw}

def mark_r(st: St) -> St:
  match st:
    case St{sh, sp, sr, sw}:
      St{sh, sp, True{}, sw}

def mark_w(st: St) -> St:
  match st:
    case St{sh, sp, sr, sw}:
      St{sh, sp, sr, True{}}

def reset_w(st: St) -> St:
  match st:
    case St{sh, sp, sr, sw}:
      St{sh, sp, sr, False{}}

# Addition that recurses on the right operand, so sum_add(x, 0) = x
# definitionally; this keeps the coalescing algebra free of arithmetic lemmas.
def sum_add(a: Nat, b: Nat) -> Nat:
  match b:
    case 0n:
      a
    case 1n+bp:
      (1n + sum_add(a, bp) : Nat)

# Sum of wheel deltas up to the first Click (one coalescing segment).
def segment_sum(xs: EvList) -> Nat:
  match xs:
    case VNil{}:
      0n
    case VCons{h, t}:
      match h:
        case EClick{i, n}:
          0n
        case EWheel{i, d}:
          sum_add(d, segment_sum(t))
        case EHover{i, n}:
          segment_sum(t)
        case EPointer{i, n}:
          segment_sum(t)
        case EResize{i, w, finished}:
          segment_sum(t)
        case EOther{n}:
          segment_sum(t)

def go(+xs: EvList, sh: Bool, sp: Bool, sr: Bool) -> EvList:
  match xs:
    case VNil{}:
      VNil{}
    case VCons{h, t}:
      match h:
        case EClick{i, n}:
          VCons{EClick{i, n}, go(t, sh, sp, sr)}
        case EWheel{i, d}:
          VCons{h, go(t, sh, sp, sr)}
        case EHover{i, n}:
          match sh:
            case True{}:
              go(t, True{}, sp, sr)
            case False{}:
              VCons{h, go(t, True{}, sp, sr)}
        case EPointer{i, n}:
          match sp:
            case True{}:
              go(t, sh, True{}, sr)
            case False{}:
              VCons{h, go(t, sh, True{}, sr)}
        case EResize{i, w, finished}:
          match finished:
            case True{}:
              VCons{h, go(t, sh, sp, True{})}
            case False{}:
              match sr:
                case True{}:
                  go(t, sh, sp, True{})
                case False{}:
                  VCons{h, go(t, sh, sp, True{})}
        case EOther{n}:
          VCons{h, go(t, sh, sp, sr)}

def coalesce(xs: EvList) -> EvList:
  go(xs, False{}, False{}, False{})

def ev_len(xs: EvList) -> Nat:
  match xs:
    case VNil{}:
      0n
    case VCons{h, t}:
      (1n + ev_len(t) : Nat)

def count_hover(xs: EvList) -> Nat:
  match xs:
    case VNil{}:
      0n
    case VCons{h, t}:
      match h:
        case EHover{i, n}:
          (1n + count_hover(t) : Nat)
        case EClick{i, n}:
          count_hover(t)
        case EWheel{i, d}:
          count_hover(t)
        case EPointer{i, n}:
          count_hover(t)
        case EResize{i, w, finished}:
          count_hover(t)
        case EOther{n}:
          count_hover(t)

def count_pointer(xs: EvList) -> Nat:
  match xs:
    case VNil{}:
      0n
    case VCons{h, t}:
      match h:
        case EPointer{i, n}:
          (1n + count_pointer(t) : Nat)
        case EClick{i, n}:
          count_pointer(t)
        case EWheel{i, d}:
          count_pointer(t)
        case EHover{i, n}:
          count_pointer(t)
        case EResize{i, w, finished}:
          count_pointer(t)
        case EOther{n}:
          count_pointer(t)

def count_inprogress(xs: EvList) -> Nat:
  match xs:
    case VNil{}:
      0n
    case VCons{h, t}:
      match h:
        case EResize{i, w, finished}:
          match finished:
            case False{}:
              (1n + count_inprogress(t) : Nat)
            case True{}:
              count_inprogress(t)
        case EClick{i, n}:
          count_inprogress(t)
        case EWheel{i, d}:
          count_inprogress(t)
        case EHover{i, n}:
          count_inprogress(t)
        case EPointer{i, n}:
          count_inprogress(t)
        case EOther{n}:
          count_inprogress(t)

def count_finished(xs: EvList) -> Nat:
  match xs:
    case VNil{}:
      0n
    case VCons{h, t}:
      match h:
        case EResize{i, w, finished}:
          match finished:
            case True{}:
              (1n + count_finished(t) : Nat)
            case False{}:
              count_finished(t)
        case EClick{i, n}:
          count_finished(t)
        case EWheel{i, d}:
          count_finished(t)
        case EHover{i, n}:
          count_finished(t)
        case EPointer{i, n}:
          count_finished(t)
        case EOther{n}:
          count_finished(t)

def clicks(xs: EvList) -> List<Nat>:
  match xs:
    case VNil{}:
      Nil{}
    case VCons{h, t}:
      match h:
        case EClick{i, n}:
          n <> clicks(t)
        case EWheel{i, d}:
          clicks(t)
        case EHover{i, n}:
          clicks(t)
        case EPointer{i, n}:
          clicks(t)
        case EResize{i, w, finished}:
          clicks(t)
        case EOther{n}:
          clicks(t)
