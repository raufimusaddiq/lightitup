import Base
import ./LAWS.bend as Laws
import ./model.bend as M

def Laws.quantum_round_trip(c):
  match c:
    case M.One{a}:
      match a:
        case M.Octet{b0, b1, b2, b3, b4, b5, b6, b7}:
          {==}
    case M.Two{a, b}:
      match a:
        case M.Octet{a0, a1, a2, a3, a4, a5, a6, a7}:
          match b:
            case M.Octet{b0, b1, b2, b3, b4, b5, b6, b7}:
              {==}
    case M.Three{a, b, c}:
      match a:
        case M.Octet{a0, a1, a2, a3, a4, a5, a6, a7}:
          match b:
            case M.Octet{b0, b1, b2, b3, b4, b5, b6, b7}:
              match c:
                case M.Octet{c0, c1, c2, c3, c4, c5, c6, c7}:
                  {==}

def Laws.padding_shape(c):
  match c:
    case M.One{a}:
      match a:
        case M.Octet{b0, b1, b2, b3, b4, b5, b6, b7}:
          {==}
    case M.Two{a, b}:
      match a:
        case M.Octet{a0, a1, a2, a3, a4, a5, a6, a7}:
          match b:
            case M.Octet{b0, b1, b2, b3, b4, b5, b6, b7}:
              {==}
    case M.Three{a, b, c}:
      match a:
        case M.Octet{a0, a1, a2, a3, a4, a5, a6, a7}:
          match b:
            case M.Octet{b0, b1, b2, b3, b4, b5, b6, b7}:
              match c:
                case M.Octet{c0, c1, c2, c3, c4, c5, c6, c7}:
                  {==}

def Laws.canonical_trailing_bits(c):
  match c:
    case M.One{a}:
      match a:
        case M.Octet{b0, b1, b2, b3, b4, b5, b6, b7}:
          {==}
    case M.Two{a, b}:
      match a:
        case M.Octet{a0, a1, a2, a3, a4, a5, a6, a7}:
          match b:
            case M.Octet{b0, b1, b2, b3, b4, b5, b6, b7}:
              {==}
    case M.Three{a, b, c}:
      match a:
        case M.Octet{a0, a1, a2, a3, a4, a5, a6, a7}:
          match b:
            case M.Octet{b0, b1, b2, b3, b4, b5, b6, b7}:
              match c:
                case M.Octet{c0, c1, c2, c3, c4, c5, c6, c7}:
                  {==}

def Laws.sextet_in_alphabet(s):
  match s:
    case M.Sextet{False{}, False{}, False{}, False{}, False{}, False{}}:
      {==}
    case M.Sextet{False{}, False{}, False{}, False{}, False{}, True{}}:
      {==}
    case M.Sextet{False{}, False{}, False{}, False{}, True{}, False{}}:
      {==}
    case M.Sextet{False{}, False{}, False{}, False{}, True{}, True{}}:
      {==}
    case M.Sextet{False{}, False{}, False{}, True{}, False{}, False{}}:
      {==}
    case M.Sextet{False{}, False{}, False{}, True{}, False{}, True{}}:
      {==}
    case M.Sextet{False{}, False{}, False{}, True{}, True{}, False{}}:
      {==}
    case M.Sextet{False{}, False{}, False{}, True{}, True{}, True{}}:
      {==}
    case M.Sextet{False{}, False{}, True{}, False{}, False{}, False{}}:
      {==}
    case M.Sextet{False{}, False{}, True{}, False{}, False{}, True{}}:
      {==}
    case M.Sextet{False{}, False{}, True{}, False{}, True{}, False{}}:
      {==}
    case M.Sextet{False{}, False{}, True{}, False{}, True{}, True{}}:
      {==}
    case M.Sextet{False{}, False{}, True{}, True{}, False{}, False{}}:
      {==}
    case M.Sextet{False{}, False{}, True{}, True{}, False{}, True{}}:
      {==}
    case M.Sextet{False{}, False{}, True{}, True{}, True{}, False{}}:
      {==}
    case M.Sextet{False{}, False{}, True{}, True{}, True{}, True{}}:
      {==}
    case M.Sextet{False{}, True{}, False{}, False{}, False{}, False{}}:
      {==}
    case M.Sextet{False{}, True{}, False{}, False{}, False{}, True{}}:
      {==}
    case M.Sextet{False{}, True{}, False{}, False{}, True{}, False{}}:
      {==}
    case M.Sextet{False{}, True{}, False{}, False{}, True{}, True{}}:
      {==}
    case M.Sextet{False{}, True{}, False{}, True{}, False{}, False{}}:
      {==}
    case M.Sextet{False{}, True{}, False{}, True{}, False{}, True{}}:
      {==}
    case M.Sextet{False{}, True{}, False{}, True{}, True{}, False{}}:
      {==}
    case M.Sextet{False{}, True{}, False{}, True{}, True{}, True{}}:
      {==}
    case M.Sextet{False{}, True{}, True{}, False{}, False{}, False{}}:
      {==}
    case M.Sextet{False{}, True{}, True{}, False{}, False{}, True{}}:
      {==}
    case M.Sextet{False{}, True{}, True{}, False{}, True{}, False{}}:
      {==}
    case M.Sextet{False{}, True{}, True{}, False{}, True{}, True{}}:
      {==}
    case M.Sextet{False{}, True{}, True{}, True{}, False{}, False{}}:
      {==}
    case M.Sextet{False{}, True{}, True{}, True{}, False{}, True{}}:
      {==}
    case M.Sextet{False{}, True{}, True{}, True{}, True{}, False{}}:
      {==}
    case M.Sextet{False{}, True{}, True{}, True{}, True{}, True{}}:
      {==}
    case M.Sextet{True{}, False{}, False{}, False{}, False{}, False{}}:
      {==}
    case M.Sextet{True{}, False{}, False{}, False{}, False{}, True{}}:
      {==}
    case M.Sextet{True{}, False{}, False{}, False{}, True{}, False{}}:
      {==}
    case M.Sextet{True{}, False{}, False{}, False{}, True{}, True{}}:
      {==}
    case M.Sextet{True{}, False{}, False{}, True{}, False{}, False{}}:
      {==}
    case M.Sextet{True{}, False{}, False{}, True{}, False{}, True{}}:
      {==}
    case M.Sextet{True{}, False{}, False{}, True{}, True{}, False{}}:
      {==}
    case M.Sextet{True{}, False{}, False{}, True{}, True{}, True{}}:
      {==}
    case M.Sextet{True{}, False{}, True{}, False{}, False{}, False{}}:
      {==}
    case M.Sextet{True{}, False{}, True{}, False{}, False{}, True{}}:
      {==}
    case M.Sextet{True{}, False{}, True{}, False{}, True{}, False{}}:
      {==}
    case M.Sextet{True{}, False{}, True{}, False{}, True{}, True{}}:
      {==}
    case M.Sextet{True{}, False{}, True{}, True{}, False{}, False{}}:
      {==}
    case M.Sextet{True{}, False{}, True{}, True{}, False{}, True{}}:
      {==}
    case M.Sextet{True{}, False{}, True{}, True{}, True{}, False{}}:
      {==}
    case M.Sextet{True{}, False{}, True{}, True{}, True{}, True{}}:
      {==}
    case M.Sextet{True{}, True{}, False{}, False{}, False{}, False{}}:
      {==}
    case M.Sextet{True{}, True{}, False{}, False{}, False{}, True{}}:
      {==}
    case M.Sextet{True{}, True{}, False{}, False{}, True{}, False{}}:
      {==}
    case M.Sextet{True{}, True{}, False{}, False{}, True{}, True{}}:
      {==}
    case M.Sextet{True{}, True{}, False{}, True{}, False{}, False{}}:
      {==}
    case M.Sextet{True{}, True{}, False{}, True{}, False{}, True{}}:
      {==}
    case M.Sextet{True{}, True{}, False{}, True{}, True{}, False{}}:
      {==}
    case M.Sextet{True{}, True{}, False{}, True{}, True{}, True{}}:
      {==}
    case M.Sextet{True{}, True{}, True{}, False{}, False{}, False{}}:
      {==}
    case M.Sextet{True{}, True{}, True{}, False{}, False{}, True{}}:
      {==}
    case M.Sextet{True{}, True{}, True{}, False{}, True{}, False{}}:
      {==}
    case M.Sextet{True{}, True{}, True{}, False{}, True{}, True{}}:
      {==}
    case M.Sextet{True{}, True{}, True{}, True{}, False{}, False{}}:
      {==}
    case M.Sextet{True{}, True{}, True{}, True{}, False{}, True{}}:
      {==}
    case M.Sextet{True{}, True{}, True{}, True{}, True{}, False{}}:
      {==}
    case M.Sextet{True{}, True{}, True{}, True{}, True{}, True{}}:
      {==}

def Laws.encoded_length(bs):
  match bs:
    case Nil{}:
      {==}
    case Con{a, r1}:
      match a:
        case M.Octet{a0, a1, a2, a3, a4, a5, a6, a7}:
          match r1:
            case Nil{}:
              {==}
            case Con{b, r2}:
              match b:
                case M.Octet{b0, b1, b2, b3, b4, b5, b6, b7}:
                  match r2:
                    case Nil{}:
                      {==}
                    case Con{c, r3}:
                      match c:
                        case M.Octet{c0, c1, c2, c3, c4, c5, c6, c7}:
                          %Laws.encoded_length(r3) : {Nat.add(4n, M.encoded_len(M.encode_bytes(r3))) == Nat.add(4n, _) : Nat}
                          {==}

def Laws.encoded_length_formula(n):
  match n:
    case 0n:
      {==}
    case 1n+p:
      match p:
        case 0n:
          {==}
        case 1n+q:
          match q:
            case 0n:
              {==}
            case 1n+r:
              %Laws.encoded_length_formula(r) : {Nat.add(4n, M.encoded_len_of_bytes(r)) == Nat.add(4n, _) : Nat}
              {==}

def Laws.pad_not_first(s0, s1, s2):
  {==}

def Laws.pad_then_data_rejected(s0, s1, s2):
  {==}

def Laws.single_byte_noncanonical_rejected(s0):
  {==}

def Laws.two_byte_noncanonical_rejected(s0, s1):
  {==}

def Laws.midstream_pad_rejected(a, b, e, f, g, h):
  {==}

def Laws.final_pad_accepted(a, b):
  {==}

def Laws.blank_id_rejected():
  {==}

def Laws.blank_entry_rejected():
  {==}

def Laws.zero_width_rejected():
  {==}

def Laws.zero_height_rejected():
  {==}

def Laws.negative_width_rejected():
  {==}

def Laws.negative_height_rejected():
  {==}

def Laws.nonfinite_width_rejected():
  {==}

def Laws.nonfinite_height_rejected():
  {==}

def Laws.top_level_size_rejected():
  {==}

def Laws.good_manifest_accepted():
  {==}
