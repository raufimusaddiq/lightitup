import Base

# ---------------------------------------------------------------------------
# MCP JSON-RPC 2.0 dispatch model (mirrors mcp.rs::handle_mcp_message).
#
# A message either carries no `id` (a notification: no response is emitted) or
# an `id` (a request: exactly one response, echoing that exact id). Every
# emitted JSON-RPC response declares "2.0".
# ---------------------------------------------------------------------------

type Id is Data:
  NoId{}
  WithId{n: Nat}

type Method is Data:
  MInitialize{}
  MPing{}
  MListTools{}
  MNotification{}
  MUnknown{}

type RpcCode is Data:
  Ok{}
  Err32601{}
  Err32000{}

type Rpc is Data:
  Rpc{id: Nat, code: RpcCode, jsonrpc: String}

def method_code(m: Method) -> RpcCode:
  match m:
    case MInitialize{}:
      Ok{}
    case MPing{}:
      Ok{}
    case MListTools{}:
      Ok{}
    case MNotification{}:
      Err32601{}
    case MUnknown{}:
      Err32601{}

def dispatch(m: Method, i: Id) -> Maybe<Rpc>:
  match i:
    case NoId{}:
      None{}
    case WithId{n}:
      Some{Rpc{n, method_code(m), "2.0"}}

def is_none_response(r: Maybe<Rpc>) -> Bool:
  match r:
    case None{}:
      True{}
    case Some{_}:
      False{}

def response_id(r: Maybe<Rpc>) -> Maybe<Nat>:
  match r:
    case None{}:
      None{}
    case Some{Rpc{id, _, _}}:
      Some{id}

def response_code(r: Maybe<Rpc>) -> RpcCode:
  match r:
    case None{}:
      Ok{}
    case Some{Rpc{_, code, _}}:
      code

def response_jsonrpc(r: Maybe<Rpc>) -> String:
  match r:
    case None{}:
      "2.0"
    case Some{Rpc{_, _, jsonrpc}}:
      jsonrpc

# ---------------------------------------------------------------------------
# MCP HTTP loopback Origin model (mirrors the strict authority guard).
#
# Accepts http/https, host exactly localhost, 127.0.0.1 or [::1], an optional
# numeric u16 port, and no userinfo, path, query, fragment or backslash.
# ---------------------------------------------------------------------------

type Scheme is Data:
  SHttp{}
  SHttps{}
  SJavascript{}
  SOther{}

type GoodScheme is Data:
  GHttp{}
  GHttps{}

type BadScheme is Data:
  BJavascript{}
  BOther{}

type GoodHost is Data:
  GLocalhost{}
  GIPv4{}
  GIPv6{}

# Each constructor is one real bypass payload: localhost.attacker.com,
# 127.0.0.1.attacker.com, [::1].attacker.com, [::1, evil.com,
# evil.com\@localhost, user@localhost, localhost-lookalike.
type BadHost is Data:
  BLocalhostSuffix{}
  BIpv4Suffix{}
  BIpv6Suffix{}
  BIpv6Open{}
  BEvil{}
  BBackslashAt{}
  BAtHost{}
  BLookalike{}

type Host is Data:
  HGood{h: GoodHost}
  HBad{h: BadHost}

type GoodPort is Data:
  GNone{}
  GNumber{}

# bad port: alphabetical (`localhost:evil.com`), > u16 (`:65536`), empty (`:`)
type BadPort is Data:
  BAlpha{}
  BOverflow{}
  BEmpty{}

type Port is Data:
  PGood{p: GoodPort}
  PBad{p: BadPort}

type GoodTail is Data:
  TClean{}

# path, query, fragment, raw backslash / userinfo tail
type BadTail is Data:
  TSlash{}
  TQuery{}
  TFragment{}
  TBackslash{}

type Tail is Data:
  TGood{t: GoodTail}
  TBad{t: BadTail}

def scheme_of_good(s: GoodScheme) -> Scheme:
  match s:
    case GHttp{}:
      SHttp{}
    case GHttps{}:
      SHttps{}

def scheme_of_bad(s: BadScheme) -> Scheme:
  match s:
    case BJavascript{}:
      SJavascript{}
    case BOther{}:
      SOther{}

def host_of_good(h: GoodHost) -> Host:
  HGood{h}

def host_of_bad(h: BadHost) -> Host:
  HBad{h}

def port_of_good(p: GoodPort) -> Port:
  PGood{p}

def port_of_bad(p: BadPort) -> Port:
  PBad{p}

def tail_of_good(t: GoodTail) -> Tail:
  TGood{t}

def tail_of_bad(t: BadTail) -> Tail:
  TBad{t}

def scheme_ok(s: Scheme) -> Bool:
  match s:
    case SHttp{}:
      True{}
    case SHttps{}:
      True{}
    case SJavascript{}:
      False{}
    case SOther{}:
      False{}

def host_ok(h: Host) -> Bool:
  match h:
    case HGood{_}:
      True{}
    case HBad{_}:
      False{}

def port_ok(p: Port) -> Bool:
  match p:
    case PGood{_}:
      True{}
    case PBad{_}:
      False{}

def tail_ok(t: Tail) -> Bool:
  match t:
    case TGood{_}:
      True{}
    case TBad{_}:
      False{}

type Origin is Data:
  Origin{scheme: Scheme, host: Host, port: Port, tail: Tail}

# Layered so the guard is confluent: any rejected component forces False.
def origin_ok(o: Origin) -> Bool:
  match o:
    case Origin{scheme, host, port, tail}:
      Bool.pick(Bool, scheme_ok(scheme),
        Bool.pick(Bool, host_ok(host),
          Bool.pick(Bool, port_ok(port), tail_ok(tail), False{}),
          False{}),
        False{})

# ---------------------------------------------------------------------------
# MCP HTTP Bearer auth gate model (mirrors check_mcp_http_request).
#
# The server always runs with a configured token. A bad Origin wins with 403;
# otherwise a missing or non-matching exact `Bearer` token is 401; only a
# permitted Origin plus the exact token is 200 OK.
# ---------------------------------------------------------------------------

type OriginHeader is Data:
  OHValid{}
  OHInvalid{}
  OHAbsent{}

type PermittedOrigin is Data:
  PValid{}
  PAbsent{}

def origin_of(p: PermittedOrigin) -> OriginHeader:
  match p:
    case PValid{}:
      OHValid{}
    case PAbsent{}:
      OHAbsent{}

type AuthHeader is Data:
  AuthExact{}
  AuthWrong{}
  AuthMissing{}

type Gate is Data:
  GateAllow{}
  GateForbidden{}
  GateUnauthorized{}

def auth_gate(a: AuthHeader) -> Gate:
  match a:
    case AuthExact{}:
      GateAllow{}
    case AuthWrong{}:
      GateUnauthorized{}
    case AuthMissing{}:
      GateUnauthorized{}

# Origin is checked first: a rejected Origin is 403 even for a valid token.
def gate(o: OriginHeader, a: AuthHeader) -> Gate:
  match o:
    case OHInvalid{}:
      GateForbidden{}
    case OHValid{}:
      auth_gate(a)
    case OHAbsent{}:
      auth_gate(a)

def gate_status(g: Gate) -> Nat:
  match g:
    case GateAllow{}:
      200n
    case GateForbidden{}:
      403n
    case GateUnauthorized{}:
      401n

# ---------------------------------------------------------------------------
# Codemode Levenshtein suggestion model (mirrors codemode.rs __levenshtein /
# __suggest). Strings are the four-element model {"", "a", "b", "ab"}; lev is
# their exact edit distance. A suggestion is offered iff the best distance is
# at most three.
# ---------------------------------------------------------------------------

type Str is Data:
  SEmpty{}
  SA{}
  SB{}
  SAB{}

def lev(a: Str, b: Str) -> Nat:
  match a b:
    case SEmpty{} SEmpty{}:
      0n
    case SA{} SEmpty{}:
      1n
    case SB{} SEmpty{}:
      1n
    case SAB{} SEmpty{}:
      2n
    case SEmpty{} SA{}:
      1n
    case SA{} SA{}:
      0n
    case SB{} SA{}:
      1n
    case SAB{} SA{}:
      1n
    case SEmpty{} SB{}:
      1n
    case SA{} SB{}:
      1n
    case SB{} SB{}:
      0n
    case SAB{} SB{}:
      1n
    case SEmpty{} SAB{}:
      2n
    case SA{} SAB{}:
      1n
    case SB{} SAB{}:
      1n
    case SAB{} SAB{}:
      0n

def str_eq(a: Str, b: Str) -> Bool:
  match a b:
    case SEmpty{} SEmpty{}:
      True{}
    case SA{} SA{}:
      True{}
    case SB{} SB{}:
      True{}
    case SAB{} SAB{}:
      True{}
    case _ _:
      False{}

# Suggestion distances: a hint is offered iff the best distance is <= 3.
# `AtMostThree` is the 0..=3 slice of Nat as four constructors, so the
# acceptance band is proven for every member of 0n..=3n.
type AtMostThree is Data:
  T0{}
  T1{}
  T2{}
  T3{}

def rank_of(t: AtMostThree) -> Nat:
  match t:
    case T0{}:
      0n
    case T1{}:
      1n
    case T2{}:
      2n
    case T3{}:
      3n

# Defined directly on Nat: __suggest hands back a hint exactly while the best
# distance is at most three.
def suggests(n: Nat) -> Bool:
  Nat.is_le(n, 3n)
