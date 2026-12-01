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

law single_byte_noncanonical_rejected:
  for s0: M.Sextet
  {M.decode_quad(M.Quad{M.SData{s0},
                        M.SData{M.Sextet{False{}, False{}, True{}, False{},
                                         False{}, False{}}},
                        M.Pad{}, M.Pad{}}) == None{} : Maybe<M.Chunk>}

law two_byte_noncanonical_rejected:
  for s0: M.Sextet
  for s1: M.Sextet
  {M.decode_quad(M.Quad{M.SData{s0}, M.SData{s1},
                        M.SData{M.Sextet{False{}, False{}, False{}, False{},
                                         True{}, False{}}},
                        M.Pad{}}) == None{} : Maybe<M.Chunk>}

law midstream_pad_rejected:
  for a: M.Sextet
  for b: M.Sextet
  for e: M.Sextet
  for f: M.Sextet
  for g: M.Sextet
  for h: M.Sextet
  {M.stream_pads_ok([M.Quad{M.SData{a}, M.SData{b}, M.Pad{}, M.Pad{}},
                     M.Quad{M.SData{e}, M.SData{f}, M.SData{g}, M.SData{h}}]) == False{} : Bool}

law final_pad_accepted:
  for a: M.Sextet
  for b: M.Sextet
  {M.stream_pads_ok([M.Quad{M.SData{a}, M.SData{b}, M.Pad{}, M.Pad{}}]) == True{} : Bool}

# --- Manifest laws --------------------------------------------------------
# A trimmed-blank id or entry is Blank{}; a trimmed-non-blank one is
# NonBlank{}. A window dimension is DPositive{}, DZero{}, DNegative{} or
# DNotFinite{}; only DPositive{} is valid.

law blank_id_rejected:
  {M.validate(M.Manifest{M.Blank{}, M.NonBlank{'e', Nil{}},
                         M.WinCfg{M.DPositive{1}, M.DPositive{1}}, False{}}) == False{} : Bool}

law blank_entry_rejected:
  {M.validate(M.Manifest{M.NonBlank{'i', Nil{}}, M.Blank{},
                         M.WinCfg{M.DPositive{1}, M.DPositive{1}}, False{}}) == False{} : Bool}

law zero_width_rejected:
  {M.validate(M.Manifest{M.NonBlank{'i', Nil{}}, M.NonBlank{'e', Nil{}},
                         M.WinCfg{M.DZero{}, M.DPositive{1}}, False{}}) == False{} : Bool}

law zero_height_rejected:
  {M.validate(M.Manifest{M.NonBlank{'i', Nil{}}, M.NonBlank{'e', Nil{}},
                         M.WinCfg{M.DPositive{1}, M.DZero{}}, False{}}) == False{} : Bool}

law negative_width_rejected:
  {M.validate(M.Manifest{M.NonBlank{'i', Nil{}}, M.NonBlank{'e', Nil{}},
                         M.WinCfg{M.DNegative{}, M.DPositive{1}}, False{}}) == False{} : Bool}

law negative_height_rejected:
  {M.validate(M.Manifest{M.NonBlank{'i', Nil{}}, M.NonBlank{'e', Nil{}},
                         M.WinCfg{M.DPositive{1}, M.DNegative{}}, False{}}) == False{} : Bool}

law nonfinite_width_rejected:
  {M.validate(M.Manifest{M.NonBlank{'i', Nil{}}, M.NonBlank{'e', Nil{}},
                         M.WinCfg{M.DNotFinite{}, M.DPositive{1}}, False{}}) == False{} : Bool}

law nonfinite_height_rejected:
  {M.validate(M.Manifest{M.NonBlank{'i', Nil{}}, M.NonBlank{'e', Nil{}},
                         M.WinCfg{M.DPositive{1}, M.DNotFinite{}}, False{}}) == False{} : Bool}

law top_level_size_rejected:
  {M.validate(M.Manifest{M.NonBlank{'i', Nil{}}, M.NonBlank{'e', Nil{}},
                         M.WinCfg{M.DPositive{1}, M.DPositive{1}}, True{}}) == False{} : Bool}

law good_manifest_accepted:
  {M.validate(M.good_manifest()) == True{} : Bool}
