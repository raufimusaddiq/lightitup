import ./LAWS.bend as LAWS
import ./model.bend as model

# Helper: a clamped channel stays within [0, 255].
law min_le_goal:
  for +a: Nat
  for +b: Nat
  {Nat.is_le(Nat.min(a, b), a) == True{} : Bool}

def min_le_goal(a, b):
  match a b:
    case 0n _:
      {==}
    case 1n+ap 0n:
      {==}
    case 1n+ap 1n+bp:
      min_le_goal(ap, bp)

def LAWS.clamp_in_unit(n):
  min_le_goal(255n, n)

# --- Style monoid ---------------------------------------------------------

def LAWS.merge_left_identity(a):
  match a:
    case model.Style{+v}:
      match v:
        case model.Unset{}:
          {==}
        case model.SetN{+n}:
          {==}

def LAWS.merge_right_identity(a):
  match a:
    case model.Style{+v}:
      match v:
        case model.Unset{}:
          {==}
        case model.SetN{+n}:
          {==}

def LAWS.merge_assoc(a, b, c):
  match a:
    case model.Style{+av}:
      match av:
        case model.Unset{}:
          match b:
            case model.Style{+bv}:
              match bv:
                case model.Unset{}:
                  match c:
                    case model.Style{+cv}:
                      match cv:
                        case model.Unset{}:
                          {==}
                        case model.SetN{+n}:
                          {==}
                case model.SetN{+m}:
                  match c:
                    case model.Style{+cv}:
                      match cv:
                        case model.Unset{}:
                          {==}
                        case model.SetN{+n}:
                          {==}
        case model.SetN{+k}:
          match b:
            case model.Style{+bv}:
              match bv:
                case model.Unset{}:
                  match c:
                    case model.Style{+cv}:
                      match cv:
                        case model.Unset{}:
                          {==}
                        case model.SetN{+n}:
                          {==}
                case model.SetN{+m}:
                  match c:
                    case model.Style{+cv}:
                      match cv:
                        case model.Unset{}:
                          {==}
                        case model.SetN{+n}:
                          {==}

def LAWS.merge_idempotent(a):
  match a:
    case model.Style{+v}:
      match v:
        case model.Unset{}:
          {==}
        case model.SetN{+n}:
          {==}

def LAWS.merge_right_bias(a, n):
  match a:
    case model.Style{+av}:
      {==}

def LAWS.resolve_precedence(c, i, h, a):
  {==}

def LAWS.resolve_active_wins():
  {==}

def LAWS.resolve_hover_wins():
  {==}

def LAWS.resolve_inline_wins():
  {==}

# --- Spacing --------------------------------------------------------------

def LAWS.p_all_sides(n):
  {==}

def LAWS.px_sides(n, t, r, b, l):
  {==}

def LAWS.py_sides(n, t, r, b, l):
  {==}

def LAWS.later_token_overrides(n, m):
  {==}

# --- Color ----------------------------------------------------------------

def LAWS.chan_finite(n):
  {==}

def LAWS.chan_rejects_nan():
  {==}

def LAWS.chan_rejects_inf():
  {==}

def LAWS.hex3_equiv(r, g, b):
  {==}

def LAWS.hex4_equiv(r, g, b, a):
  {==}

def LAWS.hex_case_insensitive(l):
  match l:
    case model.UA{}:
      {==}
    case model.UB{}:
      {==}
    case model.UC{}:
      {==}
    case model.UD{}:
      {==}
    case model.UE{}:
      {==}
    case model.UF{}:
      {==}
    case model.LA{}:
      {==}
    case model.LB{}:
      {==}
    case model.LC{}:
      {==}
    case model.LD{}:
      {==}
    case model.LE{}:
      {==}
    case model.LF{}:
      {==}

def LAWS.rgb_eq_rgba1(r, g, b):
  {==}

def LAWS.alpha_clamped(c, k):
  match c:
    case model.Rgba{+r, +g, +b, +a}:
      LAWS.clamp_in_unit(Nat.div(Nat.mul(a, k), 255n))

# --- Gradients and shadows ------------------------------------------------

def LAWS.gradient_default_angle():
  {==}

def LAWS.gradient_default_stops():
  {==}

def LAWS.shadow_valid_2token(dx, dy):
  {==}

def LAWS.shadow_valid_3token(dx, dy, b):
  {==}

def LAWS.shadow_valid_4token(dx, dy, b, s):
  {==}

def LAWS.shadow_rejects_nan():
  {==}

def LAWS.shadow_rejects_inf():
  {==}

def LAWS.shadow_rejects_garbage():
  {==}

def LAWS.shadow_rejects_5token():
  {==}
