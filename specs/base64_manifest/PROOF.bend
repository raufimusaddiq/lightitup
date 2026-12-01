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

def Laws.finish_two_none(s0, s1, s2, ok):
  match ok:
    case False{}:
      {==}
    case True{}:
      {==}

def Laws.finish_one_none(s0, s1, ok):
  match ok:
    case False{}:
      {==}
    case True{}:
      {==}

def Laws.reencode_all_data(s0, s1, s2, s3):
  match s0:
    case M.Sextet{a0, a1, a2, a3, a4, a5}:
      match s1:
        case M.Sextet{b0, b1, b2, b3, b4, b5}:
          match s2:
            case M.Sextet{c0, c1, c2, c3, c4, c5}:
              match s3:
                case M.Sextet{d0, d1, d2, d3, d4, d5}:
                  {==}

def Laws.reencode_one_pad(s0, s1, s2):
  match s0:
    case M.Sextet{a0, a1, a2, a3, a4, a5}:
      match s1:
        case M.Sextet{b0, b1, b2, b3, b4, b5}:
          match s2:
            case M.Sextet{c0, c1, c2, c3, False{}, False{}}:
              {==}
            case M.Sextet{c0, c1, c2, c3, False{}, True{}}:
              {==}
            case M.Sextet{c0, c1, c2, c3, True{}, False{}}:
              {==}
            case M.Sextet{c0, c1, c2, c3, True{}, True{}}:
              {==}

def Laws.reencode_two_pad(s0, s1):
  match s0:
    case M.Sextet{a0, a1, a2, a3, a4, a5}:
      match s1:
        case M.Sextet{b0, b1, False{}, False{}, False{}, False{}}:
          {==}
        case M.Sextet{b0, b1, False{}, False{}, False{}, True{}}:
          {==}
        case M.Sextet{b0, b1, False{}, False{}, True{}, False{}}:
          {==}
        case M.Sextet{b0, b1, False{}, False{}, True{}, True{}}:
          {==}
        case M.Sextet{b0, b1, False{}, True{}, False{}, False{}}:
          {==}
        case M.Sextet{b0, b1, False{}, True{}, False{}, True{}}:
          {==}
        case M.Sextet{b0, b1, False{}, True{}, True{}, False{}}:
          {==}
        case M.Sextet{b0, b1, False{}, True{}, True{}, True{}}:
          {==}
        case M.Sextet{b0, b1, True{}, False{}, False{}, False{}}:
          {==}
        case M.Sextet{b0, b1, True{}, False{}, False{}, True{}}:
          {==}
        case M.Sextet{b0, b1, True{}, False{}, True{}, False{}}:
          {==}
        case M.Sextet{b0, b1, True{}, False{}, True{}, True{}}:
          {==}
        case M.Sextet{b0, b1, True{}, True{}, False{}, False{}}:
          {==}
        case M.Sextet{b0, b1, True{}, True{}, False{}, True{}}:
          {==}
        case M.Sextet{b0, b1, True{}, True{}, True{}, False{}}:
          {==}
        case M.Sextet{b0, b1, True{}, True{}, True{}, True{}}:
          {==}

def Laws.decode_none_iff_noncanonical(q):
  match q:
    case M.Quad{M.SData{+s0}, M.SData{+s1}, M.SData{+s2}, M.SData{+s3}}:
      {==}
    case M.Quad{M.SData{+s0}, M.SData{+s1}, M.SData{+s2}, M.Pad{}}:
      Laws.finish_two_none(s0, s1, s2, M.tail2_zero(s2))
    case M.Quad{M.SData{+s0}, M.SData{+s1}, M.Pad{}, M.Pad{}}:
      Laws.finish_one_none(s0, s1, M.tail4_zero(s1))
    case M.Quad{M.Pad{}, M.Pad{}, M.Pad{}, M.Pad{}}:
      {==}
    case M.Quad{M.Pad{}, M.Pad{}, M.Pad{}, M.SData{+s0}}:
      {==}
    case M.Quad{M.Pad{}, M.Pad{}, M.SData{+s0}, M.Pad{}}:
      {==}
    case M.Quad{M.Pad{}, M.Pad{}, M.SData{+s0}, M.SData{+s1}}:
      {==}
    case M.Quad{M.Pad{}, M.SData{+s0}, M.Pad{}, M.Pad{}}:
      {==}
    case M.Quad{M.Pad{}, M.SData{+s0}, M.Pad{}, M.SData{+s1}}:
      {==}
    case M.Quad{M.Pad{}, M.SData{+s0}, M.SData{+s1}, M.Pad{}}:
      {==}
    case M.Quad{M.Pad{}, M.SData{+s0}, M.SData{+s1}, M.SData{+s2}}:
      {==}
    case M.Quad{M.SData{+s0}, M.Pad{}, M.Pad{}, M.Pad{}}:
      {==}
    case M.Quad{M.SData{+s0}, M.Pad{}, M.Pad{}, M.SData{+s1}}:
      {==}
    case M.Quad{M.SData{+s0}, M.Pad{}, M.SData{+s1}, M.Pad{}}:
      {==}
    case M.Quad{M.SData{+s0}, M.Pad{}, M.SData{+s1}, M.SData{+s2}}:
      {==}
    case M.Quad{M.SData{+s0}, M.SData{+s1}, M.Pad{}, M.SData{+s2}}:
      {==}

def Laws.canonical_reencodes(q):
  match q:
    case M.Quad{M.SData{+s0}, M.SData{+s1}, M.SData{+s2}, M.SData{+s3}}:
      Laws.reencode_all_data(s0, s1, s2, s3)
    case M.Quad{M.SData{+s0}, M.SData{+s1}, M.SData{+s2}, M.Pad{}}:
      Laws.reencode_one_pad(s0, s1, s2)
    case M.Quad{M.SData{+s0}, M.SData{+s1}, M.Pad{}, M.Pad{}}:
      Laws.reencode_two_pad(s0, s1)
    case M.Quad{M.Pad{}, M.Pad{}, M.Pad{}, M.Pad{}}:
      {==}
    case M.Quad{M.Pad{}, M.Pad{}, M.Pad{}, M.SData{+s0}}:
      {==}
    case M.Quad{M.Pad{}, M.Pad{}, M.SData{+s0}, M.Pad{}}:
      {==}
    case M.Quad{M.Pad{}, M.Pad{}, M.SData{+s0}, M.SData{+s1}}:
      {==}
    case M.Quad{M.Pad{}, M.SData{+s0}, M.Pad{}, M.Pad{}}:
      {==}
    case M.Quad{M.Pad{}, M.SData{+s0}, M.Pad{}, M.SData{+s1}}:
      {==}
    case M.Quad{M.Pad{}, M.SData{+s0}, M.SData{+s1}, M.Pad{}}:
      {==}
    case M.Quad{M.Pad{}, M.SData{+s0}, M.SData{+s1}, M.SData{+s2}}:
      {==}
    case M.Quad{M.SData{+s0}, M.Pad{}, M.Pad{}, M.Pad{}}:
      {==}
    case M.Quad{M.SData{+s0}, M.Pad{}, M.Pad{}, M.SData{+s1}}:
      {==}
    case M.Quad{M.SData{+s0}, M.Pad{}, M.SData{+s1}, M.Pad{}}:
      {==}
    case M.Quad{M.SData{+s0}, M.Pad{}, M.SData{+s1}, M.SData{+s2}}:
      {==}
    case M.Quad{M.SData{+s0}, M.SData{+s1}, M.Pad{}, M.SData{+s2}}:
      {==}
def Laws.midstream_one_pad_rejected(s0, s1, s2, q2, rest):
  {==}

def Laws.midstream_two_pad_rejected(s0, s1, q2, rest):
  {==}

def Laws.final_pad_accepted(a, b):
  {==}

def Laws.invalid_width_rejected(id, entry, w, h, top, hw):
  %Equal.sym(Bool, M.dim_ok(w), False{}, hw) : {M.gate5(_, M.dim_ok(h), M.ident_ok(id), M.ident_ok(entry), Bool.not(top)) == False{} : Bool}
  {==}

def Laws.invalid_height_rejected(id, entry, w, h, top, hw, hh):
  %Equal.sym(Bool, M.dim_ok(w), True{}, hw) : {M.gate5(_, M.dim_ok(h), M.ident_ok(id), M.ident_ok(entry), Bool.not(top)) == False{} : Bool}
  %Equal.sym(Bool, M.dim_ok(h), False{}, hh) : {M.gate5(True{}, _, M.ident_ok(id), M.ident_ok(entry), Bool.not(top)) == False{} : Bool}
  {==}

def Laws.invalid_id_rejected(id, entry, w, h, top, hw, hh, hi):
  %Equal.sym(Bool, M.dim_ok(w), True{}, hw) : {M.gate5(_, M.dim_ok(h), M.ident_ok(id), M.ident_ok(entry), Bool.not(top)) == False{} : Bool}
  %Equal.sym(Bool, M.dim_ok(h), True{}, hh) : {M.gate5(True{}, _, M.ident_ok(id), M.ident_ok(entry), Bool.not(top)) == False{} : Bool}
  %Equal.sym(Bool, M.ident_ok(id), False{}, hi) : {M.gate5(True{}, True{}, _, M.ident_ok(entry), Bool.not(top)) == False{} : Bool}
  {==}

def Laws.invalid_entry_rejected(id, entry, w, h, top, hw, hh, hi, he):
  %Equal.sym(Bool, M.dim_ok(w), True{}, hw) : {M.gate5(_, M.dim_ok(h), M.ident_ok(id), M.ident_ok(entry), Bool.not(top)) == False{} : Bool}
  %Equal.sym(Bool, M.dim_ok(h), True{}, hh) : {M.gate5(True{}, _, M.ident_ok(id), M.ident_ok(entry), Bool.not(top)) == False{} : Bool}
  %Equal.sym(Bool, M.ident_ok(id), True{}, hi) : {M.gate5(True{}, True{}, _, M.ident_ok(entry), Bool.not(top)) == False{} : Bool}
  %Equal.sym(Bool, M.ident_ok(entry), False{}, he) : {M.gate5(True{}, True{}, True{}, _, Bool.not(top)) == False{} : Bool}
  {==}

def Laws.top_level_size_rejected(id, entry, w, h, top, hw, hh, hi, he, ht):
  %Equal.sym(Bool, M.dim_ok(w), True{}, hw) : {M.gate5(_, M.dim_ok(h), M.ident_ok(id), M.ident_ok(entry), Bool.not(top)) == False{} : Bool}
  %Equal.sym(Bool, M.dim_ok(h), True{}, hh) : {M.gate5(True{}, _, M.ident_ok(id), M.ident_ok(entry), Bool.not(top)) == False{} : Bool}
  %Equal.sym(Bool, M.ident_ok(id), True{}, hi) : {M.gate5(True{}, True{}, _, M.ident_ok(entry), Bool.not(top)) == False{} : Bool}
  %Equal.sym(Bool, M.ident_ok(entry), True{}, he) : {M.gate5(True{}, True{}, True{}, _, Bool.not(top)) == False{} : Bool}
  %Equal.sym(Bool, Bool.not(top), False{}, ht) : {M.gate5(True{}, True{}, True{}, True{}, _) == False{} : Bool}
  {==}

def Laws.valid_manifest_accepted(id, entry, w, h, top, hw, hh, hi, he, ht):
  %Equal.sym(Bool, M.dim_ok(w), True{}, hw) : {M.gate5(_, M.dim_ok(h), M.ident_ok(id), M.ident_ok(entry), Bool.not(top)) == True{} : Bool}
  %Equal.sym(Bool, M.dim_ok(h), True{}, hh) : {M.gate5(True{}, _, M.ident_ok(id), M.ident_ok(entry), Bool.not(top)) == True{} : Bool}
  %Equal.sym(Bool, M.ident_ok(id), True{}, hi) : {M.gate5(True{}, True{}, _, M.ident_ok(entry), Bool.not(top)) == True{} : Bool}
  %Equal.sym(Bool, M.ident_ok(entry), True{}, he) : {M.gate5(True{}, True{}, True{}, _, Bool.not(top)) == True{} : Bool}
  %Equal.sym(Bool, Bool.not(top), True{}, ht) : {M.gate5(True{}, True{}, True{}, True{}, _) == True{} : Bool}
  {==}
