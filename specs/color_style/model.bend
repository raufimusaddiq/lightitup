import Base

# ---------------------------------------------------------------------------
# StyleProps merge monoid (one representative field; each StyleProps field is
# merged independently by the same right-biased pick).
# ---------------------------------------------------------------------------

type Val is Data:
  Unset{}
  SetN{n: Nat}

type Style is Data:
  Style{v: Val}

def empty_style() -> Style:
  Style{Unset{}}

def pick(a: Val, b: Val) -> Val:
  match b:
    case Unset{}:
      a
    case SetN{+n}:
      SetN{n}

def merge(a: Style, b: Style) -> Style:
  match a:
    case Style{+av}:
      match b:
        case Style{+bv}:
          Style{pick(av, bv)}

def resolve(cls: Style, inline: Style, hover: Style, active: Style) -> Style:
  merge(merge(merge(cls, inline), hover), active)

# ---------------------------------------------------------------------------
# Spacing scale: p-N = 4*N on all sides, px-N = left/right, py-N = top/bottom.
# ---------------------------------------------------------------------------

type Spacing is Data:
  SNone{}
  SAll{n: Nat}
  SX{n: Nat}
  SY{n: Nat}

type Pad is Data:
  Pad{t: Nat, r: Nat, b: Nat, l: Nat}

def scale4(n: Nat) -> Nat:
  Nat.mul(4n, n)

def empty_pad() -> Pad:
  Pad{0n, 0n, 0n, 0n}

def apply_spacing(s: Spacing, p: Pad) -> Pad:
  match s:
    case SNone{}:
      p
    case SAll{+n}:
      Pad{scale4(n), scale4(n), scale4(n), scale4(n)}
    case SX{+n}:
      match p:
        case Pad{+t, +r, +b, +l}:
          Pad{t, scale4(n), b, scale4(n)}
    case SY{+n}:
      match p:
        case Pad{+t, +r, +b, +l}:
          Pad{scale4(n), r, scale4(n), l}

# ---------------------------------------------------------------------------
# Numeric channels: only finite values are accepted; NaN and Inf are rejected.
# ---------------------------------------------------------------------------

type Num is Data:
  NFin{n: Nat}
  NNaN{}
  NInf{}

def chan(n: Num) -> Maybe<Nat>:
  match n:
    case NFin{+n}:
      Some{n}
    case NNaN{}:
      None{}
    case NInf{}:
      None{}

type Rgba is Data:
  Rgba{r: Nat, g: Nat, b: Nat, a: Nat}

def clamp255(n: Nat) -> Nat:
  Nat.min(255n, n)

def rgba_alpha(c: Rgba) -> Nat:
  match c:
    case Rgba{+r, +g, +b, +a}:
      a

def with_alpha(c: Rgba, k: Nat) -> Rgba:
  match c:
    case Rgba{+r, +g, +b, +a}:
      Rgba{r, g, b, clamp255(Nat.div(Nat.mul(a, k), 255n))}

# Hex shorthand expansion: #RGB == #RRGGBB and #RGBA == #RRGGBBAA.
def expand3(r: Nat, g: Nat, b: Nat) -> Rgba:
  Rgba{Nat.mul(17n, r), Nat.mul(17n, g), Nat.mul(17n, b), 255n}

def expand6(r: Nat, g: Nat, b: Nat) -> Rgba:
  Rgba{r, g, b, 255n}

def expand4(r: Nat, g: Nat, b: Nat, a: Nat) -> Rgba:
  Rgba{Nat.mul(17n, r), Nat.mul(17n, g), Nat.mul(17n, b), Nat.mul(17n, a)}

def expand8(r: Nat, g: Nat, b: Nat, a: Nat) -> Rgba:
  Rgba{r, g, b, a}

# Case-insensitive hex letters: lowercase and uppercase carry the same value.
type HexLetter is Data:
  UA{}
  UB{}
  UC{}
  UD{}
  UE{}
  UF{}
  LA{}
  LB{}
  LC{}
  LD{}
  LE{}
  LF{}

def canon_letter(l: HexLetter) -> Nat:
  match l:
    case UA{}:
      10n
    case UB{}:
      11n
    case UC{}:
      12n
    case UD{}:
      13n
    case UE{}:
      14n
    case UF{}:
      15n
    case LA{}:
      10n
    case LB{}:
      11n
    case LC{}:
      12n
    case LD{}:
      13n
    case LE{}:
      14n
    case LF{}:
      15n

def lowercase_to_upper(l: HexLetter) -> HexLetter:
  match l:
    case UA{}:
      UA{}
    case UB{}:
      UB{}
    case UC{}:
      UC{}
    case UD{}:
      UD{}
    case UE{}:
      UE{}
    case UF{}:
      UF{}
    case LA{}:
      UA{}
    case LB{}:
      UB{}
    case LC{}:
      UC{}
    case LD{}:
      UD{}
    case LE{}:
      UE{}
    case LF{}:
      UF{}

# rgb(r,g,b) == rgba(r,g,b,1.0).
type ColorForm is Data:
  Rgb3{r: Nat, g: Nat, b: Nat}
  Rgba4{r: Nat, g: Nat, b: Nat, a: Nat}

def form_rgba(f: ColorForm) -> Rgba:
  match f:
    case Rgb3{+r, +g, +b}:
      Rgba{r, g, b, 255n}
    case Rgba4{+r, +g, +b, +a}:
      Rgba{r, g, b, a}

# Gradients: default angle 180deg and default stop offsets 0% / 100%.
def default_angle(a: Maybe<Nat>) -> Nat:
  match a:
    case None{}:
      180n
    case Some{+n}:
      n

type GradOffsets is Data:
  GOff{o1: Nat, o2: Nat}

def norm_first(p: Maybe<Nat>) -> Nat:
  match p:
    case None{}:
      0n
    case Some{+n}:
      n

def norm_second(p: Maybe<Nat>) -> Nat:
  match p:
    case None{}:
      100n
    case Some{+n}:
      n

def normalize2(p1: Maybe<Nat>, p2: Maybe<Nat>) -> GradOffsets:
  GOff{norm_first(p1), norm_second(p2)}

# Box shadows: 2..=4 finite length tokens (offset-x, offset-y, optional blur,
# optional spread); trailing garbage or a 5th length is rejected.
type ShadowIn is Data:
  ShadowIn{dx: Num, dy: Num, blur: Num, spread: Num, count: Nat, junk: Bool}

type ShadowOut is Data:
  NoShadow{}
  SomeShadow{dx: Nat, dy: Nat}

def parse_shadow(i: ShadowIn) -> ShadowOut:
  match i:
    case ShadowIn{+dx, +dy, +blur, +spread, +count, +junk}:
      match dx:
        case NNaN{}:
          NoShadow{}
        case NInf{}:
          NoShadow{}
        case NFin{+x}:
          match dy:
            case NNaN{}:
              NoShadow{}
            case NInf{}:
              NoShadow{}
            case NFin{+y}:
              match blur:
                case NNaN{}:
                  NoShadow{}
                case NInf{}:
                  NoShadow{}
                case NFin{+b}:
                  match spread:
                    case NNaN{}:
                      NoShadow{}
                    case NInf{}:
                      NoShadow{}
                    case NFin{+s}:
                      match count:
                        case 0n:
                          NoShadow{}
                        case 1n:
                          NoShadow{}
                        case 2n:
                          match junk:
                            case True{}:
                              NoShadow{}
                            case False{}:
                              SomeShadow{x, y}
                        case 3n:
                          match junk:
                            case True{}:
                              NoShadow{}
                            case False{}:
                              SomeShadow{x, y}
                        case 4n:
                          match junk:
                            case True{}:
                              NoShadow{}
                            case False{}:
                              SomeShadow{x, y}
                        case 1n+p:
                          NoShadow{}
