import Base

# RFC 4648 base64, modelled at the bit level.
#
# An Octet is one 8-bit byte. A Sextet is one 6-bit base64 value, i.e. the
# index of one character in "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".
# A Symbol is a wire character: either a six-bit data value or a pad.
# A Quantum is exactly the four wire characters that RFC 4648 emits for a
# chunk of one, two or three bytes.

type Octet is Data:
  Octet{b0: Bool, b1: Bool, b2: Bool, b3: Bool,
        b4: Bool, b5: Bool, b6: Bool, b7: Bool}

type Sextet is Data:
  Sextet{b0: Bool, b1: Bool, b2: Bool, b3: Bool, b4: Bool, b5: Bool}

type Symbol is Data:
  SData{s: Sextet}
  Pad{}

type Quantum is Data:
  Quad{a: Symbol, b: Symbol, c: Symbol, d: Symbol}

type Chunk is Data:
  One{a: Octet}
  Two{a: Octet, b: Octet}
  Three{a: Octet, b: Octet, c: Octet}

# One byte (8 bits) -> two sextets plus two pad characters.
def encode_one(a: Octet) -> Quantum:
  match a:
    case Octet{b0, b1, b2, b3, b4, b5, b6, b7}:
      Quad{SData{Sextet{b0, b1, b2, b3, b4, b5}},
           SData{Sextet{b6, b7, False{}, False{}, False{}, False{}}},
           Pad{}, Pad{}}

# Two bytes (16 bits) -> three sextets plus one pad character.
def encode_two(a: Octet, b: Octet) -> Quantum:
  match a b:
    case Octet{a0, a1, a2, a3, a4, a5, a6, a7}
         Octet{b0, b1, b2, b3, b4, b5, b6, b7}:
      Quad{SData{Sextet{a0, a1, a2, a3, a4, a5}},
           SData{Sextet{a6, a7, b0, b1, b2, b3}},
           SData{Sextet{b4, b5, b6, b7, False{}, False{}}},
           Pad{}}

# Three bytes (24 bits) -> four sextets, no padding.
def encode_three(a: Octet, b: Octet, c: Octet) -> Quantum:
  match a b c:
    case Octet{a0, a1, a2, a3, a4, a5, a6, a7}
         Octet{b0, b1, b2, b3, b4, b5, b6, b7}
         Octet{c0, c1, c2, c3, c4, c5, c6, c7}:
      Quad{SData{Sextet{a0, a1, a2, a3, a4, a5}},
           SData{Sextet{a6, a7, b0, b1, b2, b3}},
           SData{Sextet{b4, b5, b6, b7, c0, c1}},
           SData{Sextet{c2, c3, c4, c5, c6, c7}}}

def encode_chunk(c: Chunk) -> Quantum:
  match c:
    case One{a}:
      encode_one(a)
    case Two{a, b}:
      encode_two(a, b)
    case Three{a, b, c}:
      encode_three(a, b, c)

# The two trailing bits of a 6-bit symbol that follows a 2-byte chunk.
def tail2_zero(s: Sextet) -> Bool:
  match s:
    case Sextet{b0, b1, b2, b3, b4, b5}:
      Bool.and(Bool.not(b4), Bool.not(b5))

# The four trailing bits of a 6-bit symbol that follows a 1-byte chunk.
def tail4_zero(s: Sextet) -> Bool:
  match s:
    case Sextet{b0, b1, b2, b3, b4, b5}:
      Bool.and(Bool.and(Bool.not(b2), Bool.not(b3)),
               Bool.and(Bool.not(b4), Bool.not(b5)))

def byte_a(s0: Sextet, s1: Sextet) -> Octet:
  match s0 s1:
    case Sextet{a0, a1, a2, a3, a4, a5} Sextet{b0, b1, b2, b3, b4, b5}:
      Octet{a0, a1, a2, a3, a4, a5, b0, b1}

def byte_b(s1: Sextet, s2: Sextet) -> Octet:
  match s1 s2:
    case Sextet{a0, a1, a2, a3, a4, a5} Sextet{b0, b1, b2, b3, b4, b5}:
      Octet{a2, a3, a4, a5, b0, b1, b2, b3}

def byte_c(s2: Sextet, s3: Sextet) -> Octet:
  match s2 s3:
    case Sextet{a0, a1, a2, a3, a4, a5} Sextet{b0, b1, b2, b3, b4, b5}:
      Octet{a4, a5, b0, b1, b2, b3, b4, b5}

# The canonical 2-byte tail check, split out so the match is on a parameter.
def finish_two(s0: Sextet, +s1: Sextet, s2: Sextet, ok: Bool) -> Maybe<Chunk>:
  match ok:
    case True{}:
      Some{Two{byte_a(s0, s1), byte_b(s1, s2)}}
    case False{}:
      None{}

def finish_one(s0: Sextet, s1: Sextet, ok: Bool) -> Maybe<Chunk>:
  match ok:
    case True{}:
      Some{One{byte_a(s0, s1)}}
    case False{}:
      None{}

# Strict RFC 4648 quantum decoder. Pads are only accepted in the trailing
# positions, and non-canonical trailing bits are rejected.
def decode_quad(q: Quantum) -> Maybe<Chunk>:
  match q:
    case Quad{SData{s0}, SData{+s1}, SData{+s2}, SData{s3}}:
      Some{Three{byte_a(s0, s1), byte_b(s1, s2), byte_c(s2, s3)}}
    case Quad{SData{s0}, SData{s1}, SData{s2}, Pad{}}:
      finish_two(s0, s1, s2, tail2_zero(s2))
    case Quad{SData{s0}, SData{s1}, Pad{}, Pad{}}:
      finish_one(s0, s1, tail4_zero(s1))
    case _:
      None{}

# Decode then re-encode when decodable, else hand the quantum back. This lets
# the right-inverse law be stated for every quantum, canonical or not.
def reencode_or_self_m(+q: Quantum, m: Maybe<Chunk>) -> Quantum:
  match m:
    case None{}:
      q
    case Some{c}:
      encode_chunk(c)

def reencode_or_self(+q: Quantum) -> Quantum:
  reencode_or_self_m(q, decode_quad(q))

def is_none(m: Maybe<Chunk>) -> Bool:
  match m:
    case None{}:
      True{}
    case Some{c}:
      False{}

def sym_pad(s: Symbol) -> Nat:  match s:
    case SData{s}:
      0n
    case Pad{}:
      1n

def pad_count(q: Quantum) -> Nat:
  match q:
    case Quad{a, b, c, d}:
      Nat.add(sym_pad(a), Nat.add(sym_pad(b), Nat.add(sym_pad(c), sym_pad(d))))

# Canonical wire check: a padded quantum must carry zero trailing bits.
def canonical(q: Quantum) -> Bool:
  match q:
    case Quad{SData{a}, SData{b}, SData{c}, SData{d}}:
      True{}
    case Quad{SData{a}, SData{b}, SData{c}, Pad{}}:
      tail2_zero(c)
    case Quad{SData{a}, SData{b}, Pad{}, Pad{}}:
      tail4_zero(b)
    case _:
      False{}

# Pads may only appear in the final quantum of a stream.
def stream_pads_ok(qs: List<Quantum>) -> Bool:
  match qs:
    case Nil{}:
      True{}
    case Con{q, rest}:
      match q:
        case Quad{SData{a}, SData{b}, SData{c}, SData{d}}:
          match rest:
            case Nil{}:
              True{}
            case Con{q2, r2}:
              stream_pads_ok(rest)
        case _:
          match rest:
            case Nil{}:
              True{}
            case Con{q2, r2}:
              False{}

def expected_pads(c: Chunk) -> Nat:
  match c:
    case One{a}:
      2n
    case Two{a, b}:
      1n
    case Three{a, b, c}:
      0n


# Bit value of one Bool.
def bit_val(b: Bool) -> Nat:
  match b:
    case False{}:
      0n
    case True{}:
      1n

# Numeric value of a sextet in [0, 63].
def sextet_value(s: Sextet) -> Nat:
  match s:
    case Sextet{b0, b1, b2, b3, b4, b5}:
      Nat.add(Nat.mul(32n, bit_val(b0)),
        Nat.add(Nat.mul(16n, bit_val(b1)),
          Nat.add(Nat.mul(8n, bit_val(b2)),
            Nat.add(Nat.mul(4n, bit_val(b3)),
              Nat.add(Nat.mul(2n, bit_val(b4)), bit_val(b5))))))

# Number of bytes covered by a list of octets.
def bytes_len(bs: List<Octet>) -> Nat:
  match bs:
    case Nil{}:
      0n
    case Con{Octet{b0, b1, b2, b3, b4, b5, b6, b7}, rest}:
      Nat.add(1n, bytes_len(rest))

# ceil(n / 3), by counting one quantum per completed or partial triple.
def ceil3(n: Nat) -> Nat:
  match n:
    case 0n:
      0n
    case 1n+p:
      match p:
        case 0n:
          1n
        case 1n+q:
          match q:
            case 0n:
              1n
            case 1n+r:
              Nat.add(1n, ceil3(r))

# Encode a byte list, three bytes at a time.
def encode_bytes(bs: List<Octet>) -> List<Quantum>:
  match bs:
    case Nil{}:
      Nil{}
    case Con{a, r1}:
      match r1:
        case Nil{}:
          Con{encode_one(a), Nil{}}
        case Con{b, r2}:
          match r2:
            case Nil{}:
              Con{encode_two(a, b), Nil{}}
            case Con{c, r3}:
              Con{encode_three(a, b, c), encode_bytes(r3)}

def encoded_len(qs: List<Quantum>) -> Nat:
  match qs:
    case Nil{}:
      0n
    case Con{q, rest}:
      Nat.add(4n, encoded_len(rest))

# Four characters per quantum, written as one structural recursion so proofs
# see the exact same shape as encode_bytes.
def encoded_len_of_bytes(n: Nat) -> Nat:
  match n:
    case 0n:
      0n
    case 1n+p:
      match p:
        case 0n:
          4n
        case 1n+q:
          match q:
            case 0n:
              4n
            case 1n+r:
              Nat.add(4n, encoded_len_of_bytes(r))

# Multiplication by four, as repeated addition over its argument.
def four_times(m: Nat) -> Nat:
  match m:
    case 0n:
      0n
    case 1n+p:
      Nat.add(4n, four_times(p))

# --- Manifest model -------------------------------------------------------

# An identifier whose view after trimming is either empty or non-empty.
type Ident is Data:
  Blank{}
  NonBlank{first: Char, rest: +List<Char>}

# A dimension classified by the checks Rust must enforce.
type Dim is Data:
  DPositive{value: U32}
  DZero{}
  DNegative{}
  DNotFinite{}

type WinCfg is Data:
  WinCfg{width: Dim, height: Dim}

type Manifest is Data:
  Manifest{id: Ident, entry: Ident, window: WinCfg, top_level_size: Bool}

def dim_ok(d: Dim) -> Bool:
  match d:
    case DPositive{value}:
      True{}
    case DZero{}:
      False{}
    case DNegative{}:
      False{}
    case DNotFinite{}:
      False{}

def ident_ok(i: Ident) -> Bool:
  match i:
    case Blank{}:
      False{}
    case NonBlank{first, rest}:
      True{}

# Short-circuiting conjunction of the five manifest checks. Matching one
# definite False in any position collapses the gate.
def gate5(a: Bool, b: Bool, c: Bool, d: Bool, e: Bool) -> Bool:
  match a:
    case False{}:
      False{}
    case True{}:
      match b:
        case False{}:
          False{}
        case True{}:
          match c:
            case False{}:
              False{}
            case True{}:
              match d:
                case False{}:
                  False{}
                case True{}:
                  e

def validate(m: Manifest) -> Bool:
  match m:
    case Manifest{id, entry, window, top_level_size}:
      match window:
        case WinCfg{width, height}:
          gate5(dim_ok(width), dim_ok(height), ident_ok(id),
                ident_ok(entry), Bool.not(top_level_size))
