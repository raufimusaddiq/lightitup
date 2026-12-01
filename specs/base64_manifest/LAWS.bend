import Base
import ./model.bend as M

# CLAIMS. Each law below is proven by a def of the same name in PROOF.bend.

law quantum_round_trip:
  for c: M.Chunk
  {M.decode_quad(M.encode_chunk(c)) == Some{c} : Maybe<M.Chunk>}

law padding_shape:
  for c: M.Chunk
  {M.pad_count(M.encode_chunk(c)) == M.expected_pads(c) : Nat}

law canonical_trailing_bits:
  for c: M.Chunk
  {M.canonical(M.encode_chunk(c)) == True{} : Bool}

law sextet_in_alphabet:
  for s: M.Sextet
  {Nat.is_lt(M.sextet_value(s), 64n) == True{} : Bool}

law encoded_length:
  for bs: List<M.Octet>
  {M.encoded_len(M.encode_bytes(bs)) == M.encoded_len_of_bytes(M.bytes_len(bs)) : Nat}

law encoded_length_formula:
  for n: Nat
  {M.encoded_len_of_bytes(n) == M.four_times(M.ceil3(n)) : Nat}

# A quantum decodes to None exactly when it is not canonical. This covers every
# trailing-bit combination and every pad position, and is stronger than the
# implication "non-canonical implies None".

# The tail decoders reject exactly when their canonicality check is False.
law finish_two_none:
  for s0: M.Sextet
  for s1: M.Sextet
  for s2: M.Sextet
  for ok: Bool
  {M.is_none(M.finish_two(s0, s1, s2, ok)) == Bool.not(ok) : Bool}

law finish_one_none:
  for s0: M.Sextet
  for s1: M.Sextet
  for ok: Bool
  {M.is_none(M.finish_one(s0, s1, ok)) == Bool.not(ok) : Bool}

law decode_none_iff_noncanonical:
  for q: M.Quantum
  {M.is_none(M.decode_quad(q)) == Bool.not(M.canonical(q)) : Bool}

# Right inverse: decoding then re-encoding returns the original quantum. For
# non-canonical quanta the decoder hands the quantum back, and
# decode_none_iff_noncanonical says those are exactly the ones it rejects, so
# every canonical quantum decodes successfully and re-encodes to itself.

law reencode_all_data:
  for s0: M.Sextet
  for s1: M.Sextet
  for s2: M.Sextet
  for s3: M.Sextet
  {M.reencode_or_self(M.Quad{M.SData{s0}, M.SData{s1}, M.SData{s2}, M.SData{s3}})
    == M.Quad{M.SData{s0}, M.SData{s1}, M.SData{s2}, M.SData{s3}} : M.Quantum}

law reencode_one_pad:
  for s0: M.Sextet
  for s1: M.Sextet
  for s2: M.Sextet
  {M.reencode_or_self(M.Quad{M.SData{s0}, M.SData{s1}, M.SData{s2}, M.Pad{}})
    == M.Quad{M.SData{s0}, M.SData{s1}, M.SData{s2}, M.Pad{}} : M.Quantum}

law reencode_two_pad:
  for s0: M.Sextet
  for s1: M.Sextet
  {M.reencode_or_self(M.Quad{M.SData{s0}, M.SData{s1}, M.Pad{}, M.Pad{}})
    == M.Quad{M.SData{s0}, M.SData{s1}, M.Pad{}, M.Pad{}} : M.Quantum}

law canonical_reencodes:
  for q: M.Quantum
  {M.reencode_or_self(q) == q : M.Quantum}

law pad_not_first:
  for s0: M.Sextet
  for s1: M.Sextet
  for s2: M.Sextet
  {M.decode_quad(M.Quad{M.Pad{}, M.SData{s0}, M.SData{s1}, M.SData{s2}}) == None{} : Maybe<M.Chunk>}

law pad_then_data_rejected:
  for s0: M.Sextet
  for s1: M.Sextet
  for s2: M.Sextet
  {M.decode_quad(M.Quad{M.SData{s0}, M.SData{s1}, M.Pad{}, M.SData{s2}}) == None{} : Maybe<M.Chunk>}

# A padded quantum anywhere but at the end of a stream is rejected, for every
# following quantum and every remaining tail.
law midstream_one_pad_rejected:
  for s0: M.Sextet
  for s1: M.Sextet
  for s2: M.Sextet
  for q2: M.Quantum
  for rest: List<M.Quantum>
  {M.stream_pads_ok(Con{M.Quad{M.SData{s0}, M.SData{s1}, M.SData{s2}, M.Pad{}},
                         Con{q2, rest}}) == False{} : Bool}

law midstream_two_pad_rejected:
  for s0: M.Sextet
  for s1: M.Sextet
  for q2: M.Quantum
  for rest: List<M.Quantum>
  {M.stream_pads_ok(Con{M.Quad{M.SData{s0}, M.SData{s1}, M.Pad{}, M.Pad{}},
                         Con{q2, rest}}) == False{} : Bool}

law final_pad_accepted:
  for a: M.Sextet
  for b: M.Sextet
  {M.stream_pads_ok([M.Quad{M.SData{a}, M.SData{b}, M.Pad{}, M.Pad{}}]) == True{} : Bool}

# --- Manifest laws --------------------------------------------------------
# A trimmed-blank id or entry classifies as Blank{}; a trimmed-non-blank one
# as NonBlank{}. A dimension classifies as DPositive{}, DZero{}, DNegative{}
# or DNotFinite{}, and only DPositive{} is valid. Each law is quantified over
# all five manifest fields, so it holds for every manifest, not one instance.

law invalid_width_rejected:
  for id: M.Ident
  for entry: M.Ident
  for w: M.Dim
  for h: M.Dim
  for top: Bool
  for hw: {M.dim_ok(w) == False{} : Bool}
  {M.validate(M.Manifest{id, entry, M.WinCfg{w, h}, top}) == False{} : Bool}

law invalid_height_rejected:
  for id: M.Ident
  for entry: M.Ident
  for w: M.Dim
  for h: M.Dim
  for top: Bool
  for hw: {M.dim_ok(w) == True{} : Bool}
  for hh: {M.dim_ok(h) == False{} : Bool}
  {M.validate(M.Manifest{id, entry, M.WinCfg{w, h}, top}) == False{} : Bool}

law invalid_id_rejected:
  for id: M.Ident
  for entry: M.Ident
  for w: M.Dim
  for h: M.Dim
  for top: Bool
  for hw: {M.dim_ok(w) == True{} : Bool}
  for hh: {M.dim_ok(h) == True{} : Bool}
  for hi: {M.ident_ok(id) == False{} : Bool}
  {M.validate(M.Manifest{id, entry, M.WinCfg{w, h}, top}) == False{} : Bool}

law invalid_entry_rejected:
  for id: M.Ident
  for entry: M.Ident
  for w: M.Dim
  for h: M.Dim
  for top: Bool
  for hw: {M.dim_ok(w) == True{} : Bool}
  for hh: {M.dim_ok(h) == True{} : Bool}
  for hi: {M.ident_ok(id) == True{} : Bool}
  for he: {M.ident_ok(entry) == False{} : Bool}
  {M.validate(M.Manifest{id, entry, M.WinCfg{w, h}, top}) == False{} : Bool}

law top_level_size_rejected:
  for id: M.Ident
  for entry: M.Ident
  for w: M.Dim
  for h: M.Dim
  for top: Bool
  for hw: {M.dim_ok(w) == True{} : Bool}
  for hh: {M.dim_ok(h) == True{} : Bool}
  for hi: {M.ident_ok(id) == True{} : Bool}
  for he: {M.ident_ok(entry) == True{} : Bool}
  for ht: {Bool.not(top) == False{} : Bool}
  {M.validate(M.Manifest{id, entry, M.WinCfg{w, h}, top}) == False{} : Bool}

law valid_manifest_accepted:
  for id: M.Ident
  for entry: M.Ident
  for w: M.Dim
  for h: M.Dim
  for top: Bool
  for hw: {M.dim_ok(w) == True{} : Bool}
  for hh: {M.dim_ok(h) == True{} : Bool}
  for hi: {M.ident_ok(id) == True{} : Bool}
  for he: {M.ident_ok(entry) == True{} : Bool}
  for ht: {Bool.not(top) == True{} : Bool}
  {M.validate(M.Manifest{id, entry, M.WinCfg{w, h}, top}) == True{} : Bool}
