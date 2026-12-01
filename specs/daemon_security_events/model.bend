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

def cap_tag(c: GCap) -> Nat:
  match c:
    case GRead{}:
      0n
    case GNet{}:
      1n
    case GExec{}:
      2n

type GrantList is Data:
  GNil{}
  GCons{w: Wid, c: GCap, rest: GrantList}

def has(g: GrantList, w: Wid, c: GCap) -> Bool:
  match g:
    case GNil{}:
      False{}
    case GCons{gw, gc, rest}:
      match gw w:
        case W1{} W1{}:
          Nat.is_eq(cap_tag(gc), cap_tag(c))
        case W2{} W2{}:
          Nat.is_eq(cap_tag(gc), cap_tag(c))
        case W1{} W2{}:
          has(rest, w, c)
        case W2{} W1{}:
          has(rest, w, c)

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

type Outcome is Data:
  Rejected{}
  Committed{n: Nat}

# Validate-everything-first import: one bad entry rejects the whole archive,
# which is why a rejected import writes nothing (writes = 0).
def import_combine(ok: Bool, tail: Outcome) -> Outcome:
  match ok:
    case False{}:
      Rejected{}
    case True{}:
      match tail:
        case Rejected{}:
          Rejected{}
        case Committed{n}:
          Committed{(1n + n : Nat)}

def import_outcome(xs: List<RelPath>) -> Outcome:
  match xs:
    case Nil{}:
      Committed{0n}
    case h <> t:
      import_combine(path_ok(h), import_outcome(t))

def outcome_writes(o: Outcome) -> Nat:
  match o:
    case Rejected{}:
      0n
    case Committed{n}:
      n

def bundle_writes(xs: List<RelPath>) -> Nat:
  outcome_writes(import_outcome(xs))

# ----- Window-event coalescing ---------------------------------------------

type Ev is Data:
  EClick{n: Nat}
  EWheel{d: Nat}
  EHover{n: Nat}
  EPointer{n: Nat}
  EResize{w: Nat, finished: Bool}
  EOther{n: Nat}
  EDrop{}

# Right-to-left pass: keeps the last Hover/Pointer/Resize and every other kind.
# Flags say a coalescible kind was already seen to the right.
def scan(xs: List<Ev>, hb: Bool, pb: Bool, rb: Bool) -> List<Ev>:
  match xs:
    case Nil{}:
      Nil{}
    case h <> t:
      match h:
        case EHover{n}:
          match hb:
            case True{}:
              EDrop{} <> scan(t, True{}, pb, rb)
            case False{}:
              EHover{n} <> scan(t, True{}, pb, rb)
        case EPointer{n}:
          match pb:
            case True{}:
              EDrop{} <> scan(t, hb, True{}, rb)
            case False{}:
              EPointer{n} <> scan(t, hb, True{}, rb)
        case EResize{w, finished}:
          match rb:
            case True{}:
              EDrop{} <> scan(t, hb, pb, True{})
            case False{}:
              EResize{w, finished} <> scan(t, hb, pb, True{})
        case EClick{n}:
          EClick{n} <> scan(t, hb, pb, rb)
        case EWheel{d}:
          EWheel{d} <> scan(t, hb, pb, rb)
        case EOther{n}:
          EOther{n} <> scan(t, hb, pb, rb)
        case EDrop{}:
          EDrop{} <> scan(t, hb, pb, rb)

def coalesce(xs: List<Ev>) -> List<Ev>:
  scan(xs, False{}, False{}, False{})

def ev_len(xs: List<Ev>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case h <> t:
      (1n + ev_len(t) : Nat)

def wheel_total(xs: List<Ev>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case h <> t:
      match h:
        case EWheel{d}:
          (d + wheel_total(t) : Nat)
        case EClick{n}:
          wheel_total(t)
        case EHover{n}:
          wheel_total(t)
        case EPointer{n}:
          wheel_total(t)
        case EResize{w, finished}:
          wheel_total(t)
        case EOther{n}:
          wheel_total(t)
        case EDrop{}:
          wheel_total(t)

def count_hover(xs: List<Ev>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case h <> t:
      match h:
        case EHover{n}:
          (1n + count_hover(t) : Nat)
        case EClick{n}:
          count_hover(t)
        case EWheel{d}:
          count_hover(t)
        case EPointer{n}:
          count_hover(t)
        case EResize{w, finished}:
          count_hover(t)
        case EOther{n}:
          count_hover(t)
        case EDrop{}:
          count_hover(t)

def count_pointer(xs: List<Ev>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case h <> t:
      match h:
        case EPointer{n}:
          (1n + count_pointer(t) : Nat)
        case EClick{n}:
          count_pointer(t)
        case EWheel{d}:
          count_pointer(t)
        case EHover{n}:
          count_pointer(t)
        case EResize{w, finished}:
          count_pointer(t)
        case EOther{n}:
          count_pointer(t)
        case EDrop{}:
          count_pointer(t)

def count_inprogress(xs: List<Ev>) -> Nat:
  match xs:
    case Nil{}:
      0n
    case h <> t:
      match h:
        case EResize{w, finished}:
          match finished:
            case False{}:
              (1n + count_inprogress(t) : Nat)
            case True{}:
              count_inprogress(t)
        case EClick{n}:
          count_inprogress(t)
        case EWheel{d}:
          count_inprogress(t)
        case EHover{n}:
          count_inprogress(t)
        case EPointer{n}:
          count_inprogress(t)
        case EOther{n}:
          count_inprogress(t)
        case EDrop{}:
          count_inprogress(t)


# Click subsequence, used to state order preservation.
def clicks(xs: List<Ev>) -> List<Nat>:
  match xs:
    case Nil{}:
      Nil{}
    case h <> t:
      match h:
        case EClick{n}:
          n <> clicks(t)
        case EWheel{d}:
          clicks(t)
        case EHover{n}:
          clicks(t)
        case EPointer{n}:
          clicks(t)
        case EResize{w, finished}:
          clicks(t)
        case EOther{n}:
          clicks(t)
        case EDrop{}:
          clicks(t)
