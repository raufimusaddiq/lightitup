import ./LAWS.bend as Laws
import ./model.bend as M

# ---------------------------------------------------------------------------
# MCP JSON-RPC 2.0 dispatch
# ---------------------------------------------------------------------------

def Laws.notification_never_responds(m):
  {==}

def Laws.request_always_responds(m, n):
  {==}

def Laws.response_echoes_exact_id(m, n):
  {==}

def Laws.unknown_method_error_code(n):
  {==}

def Laws.notification_method_with_id_is_answered_as_error(n):
  {==}

def Laws.every_response_declares_jsonrpc_2(m, i):
  match i:
    case M.NoId{}:
      {==}
    case M.WithId{n}:
      {==}

# ---------------------------------------------------------------------------
# MCP HTTP loopback Origin guard
# ---------------------------------------------------------------------------

def Laws.loopback_origins_accepted(s, h, p):
  match s:
    case M.GHttp{}:
      {==}
    case M.GHttps{}:
      {==}

def Laws.non_loopback_origins_rejected(b, s, p, t):
  match s:
    case M.SHttp{}:
      {==}
    case M.SHttps{}:
      {==}
    case M.SJavascript{}:
      {==}
    case M.SOther{}:
      {==}

def Laws.non_http_schemes_rejected(s, h, p, t):
  match s:
    case M.BJavascript{}:
      {==}
    case M.BOther{}:
      {==}

def Laws.dirty_origin_tails_rejected(s, h, p, t):
  match s:
    case M.SHttp{}:
      match h:
        case M.HGood{_}:
          match p:
            case M.PGood{_}:
              {==}
            case M.PBad{_}:
              {==}
        case M.HBad{_}:
          match p:
            case M.PGood{_}:
              {==}
            case M.PBad{_}:
              {==}
    case M.SHttps{}:
      match h:
        case M.HGood{_}:
          match p:
            case M.PGood{_}:
              {==}
            case M.PBad{_}:
              {==}
        case M.HBad{_}:
          match p:
            case M.PGood{_}:
              {==}
            case M.PBad{_}:
              {==}
    case M.SJavascript{}:
      match h:
        case M.HGood{_}:
          match p:
            case M.PGood{_}:
              {==}
            case M.PBad{_}:
              {==}
        case M.HBad{_}:
          match p:
            case M.PGood{_}:
              {==}
            case M.PBad{_}:
              {==}
    case M.SOther{}:
      match h:
        case M.HGood{_}:
          match p:
            case M.PGood{_}:
              {==}
            case M.PBad{_}:
              {==}
        case M.HBad{_}:
          match p:
            case M.PGood{_}:
              {==}
            case M.PBad{_}:
              {==}

def Laws.invalid_origin_ports_rejected(s, h, p, t):
  match s:
    case M.SHttp{}:
      match h:
        case M.HGood{_}:
          {==}
        case M.HBad{_}:
          {==}
    case M.SHttps{}:
      match h:
        case M.HGood{_}:
          {==}
        case M.HBad{_}:
          {==}
    case M.SJavascript{}:
      match h:
        case M.HGood{_}:
          {==}
        case M.HBad{_}:
          {==}
    case M.SOther{}:
      match h:
        case M.HGood{_}:
          {==}
        case M.HBad{_}:
          {==}

# ---------------------------------------------------------------------------
# Codemode Levenshtein metric
# ---------------------------------------------------------------------------

def Laws.levenshtein_identity(a):
  match a:
    case M.SEmpty{}:
      {==}
    case M.SA{}:
      {==}
    case M.SB{}:
      {==}
    case M.SAB{}:
      {==}

def Laws.levenshtein_positive_when_distinct(a, b):
  match a:
    case M.SEmpty{}:
      match b:
        case M.SEmpty{}:
          {==}
        case M.SA{}:
          {==}
        case M.SB{}:
          {==}
        case M.SAB{}:
          {==}
    case M.SA{}:
      match b:
        case M.SEmpty{}:
          {==}
        case M.SA{}:
          {==}
        case M.SB{}:
          {==}
        case M.SAB{}:
          {==}
    case M.SB{}:
      match b:
        case M.SEmpty{}:
          {==}
        case M.SA{}:
          {==}
        case M.SB{}:
          {==}
        case M.SAB{}:
          {==}
    case M.SAB{}:
      match b:
        case M.SEmpty{}:
          {==}
        case M.SA{}:
          {==}
        case M.SB{}:
          {==}
        case M.SAB{}:
          {==}

def Laws.levenshtein_symmetric(a, b):
  match a:
    case M.SEmpty{}:
      match b:
        case M.SEmpty{}:
          {==}
        case M.SA{}:
          {==}
        case M.SB{}:
          {==}
        case M.SAB{}:
          {==}
    case M.SA{}:
      match b:
        case M.SEmpty{}:
          {==}
        case M.SA{}:
          {==}
        case M.SB{}:
          {==}
        case M.SAB{}:
          {==}
    case M.SB{}:
      match b:
        case M.SEmpty{}:
          {==}
        case M.SA{}:
          {==}
        case M.SB{}:
          {==}
        case M.SAB{}:
          {==}
    case M.SAB{}:
      match b:
        case M.SEmpty{}:
          {==}
        case M.SA{}:
          {==}
        case M.SB{}:
          {==}
        case M.SAB{}:
          {==}

def Laws.levenshtein_triangle(a, b, c):
  match a:
    case M.SEmpty{}:
      match b:
        case M.SEmpty{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
        case M.SA{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
        case M.SB{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
        case M.SAB{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
    case M.SA{}:
      match b:
        case M.SEmpty{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
        case M.SA{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
        case M.SB{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
        case M.SAB{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
    case M.SB{}:
      match b:
        case M.SEmpty{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
        case M.SA{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
        case M.SB{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
        case M.SAB{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
    case M.SAB{}:
      match b:
        case M.SEmpty{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
        case M.SA{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
        case M.SB{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}
        case M.SAB{}:
          match c:
            case M.SEmpty{}:
              {==}
            case M.SA{}:
              {==}
            case M.SB{}:
              {==}
            case M.SAB{}:
              {==}

def Laws.suggests_iff_within_three(d):
  match d:
    case M.D0{}:
      {==}
    case M.D1{}:
      {==}
    case M.D2{}:
      {==}
    case M.D3{}:
      {==}
    case M.DFar{}:
      {==}

def Laws.suggests_accepts_within_threshold(w):
  match w:
    case M.W0{}:
      {==}
    case M.W1{}:
      {==}
    case M.W2{}:
      {==}
    case M.W3{}:
      {==}

def Laws.suggests_rejects_beyond_threshold(f):
  match f:
    case M.FFar{}:
      {==}
