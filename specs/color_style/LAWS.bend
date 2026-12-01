import model.bend as model

# --- StyleProps merge_styles monoid and precedence lattice ---------------

law merge_left_identity:
  for a: model.Style
  {model.merge(model.empty_style(), a) == a : model.Style}

law merge_right_identity:
  for a: model.Style
  {model.merge(a, model.empty_style()) == a : model.Style}

law merge_assoc:
  for a: model.Style
  for b: model.Style
  for c: model.Style
  {model.merge(model.merge(a, b), c) == model.merge(a, model.merge(b, c)) : model.Style}

law merge_idempotent:
  for a: model.Style
  {model.merge(a, a) == a : model.Style}

law merge_right_bias:
  for a: model.Style
  for n: Nat
  {model.merge(a, model.Style{model.SetN{n}}) == model.Style{model.SetN{n}} : model.Style}

law resolve_precedence:
  for c: model.Style
  for i: model.Style
  for h: model.Style
  for a: model.Style
  {model.resolve(c, i, h, a) == model.merge(model.merge(model.merge(c, i), h), a) : model.Style}

law resolve_active_wins:
  {model.resolve(model.Style{model.SetN{1n}}, model.Style{model.SetN{2n}}, model.Style{model.SetN{3n}}, model.Style{model.SetN{4n}}) == model.Style{model.SetN{4n}} : model.Style}

law resolve_hover_wins:
  {model.resolve(model.Style{model.SetN{1n}}, model.Style{model.SetN{2n}}, model.Style{model.SetN{3n}}, model.Style{model.Unset{}}) == model.Style{model.SetN{3n}} : model.Style}

law resolve_inline_wins:
  {model.resolve(model.Style{model.SetN{1n}}, model.Style{model.SetN{2n}}, model.Style{model.Unset{}}, model.Style{model.Unset{}}) == model.Style{model.SetN{2n}} : model.Style}

# --- Spacing scale laws ---------------------------------------------------

law p_all_sides:
  for n: Nat
  {model.apply_spacing(model.SAll{n}, model.empty_pad()) == model.Pad{model.scale4(n), model.scale4(n), model.scale4(n), model.scale4(n)} : model.Pad}

law px_sides:
  for n: Nat
  for t: Nat
  for r: Nat
  for b: Nat
  for l: Nat
  {model.apply_spacing(model.SX{n}, model.Pad{t, r, b, l}) == model.Pad{t, model.scale4(n), b, model.scale4(n)} : model.Pad}

law py_sides:
  for n: Nat
  for t: Nat
  for r: Nat
  for b: Nat
  for l: Nat
  {model.apply_spacing(model.SY{n}, model.Pad{t, r, b, l}) == model.Pad{model.scale4(n), r, model.scale4(n), l} : model.Pad}

law later_token_overrides:
  for n: Nat
  for m: Nat
  {model.apply_spacing(model.SAll{m}, model.apply_spacing(model.SAll{n}, model.empty_pad())) == model.apply_spacing(model.SAll{m}, model.empty_pad()) : model.Pad}

# --- Color / gradient / shadow bounds and equivalences --------------------

law chan_finite:
  for n: Nat
  {model.chan(model.NFin{n}) == Some{n} : Maybe<Nat>}

law chan_rejects_nan:
  {model.chan(model.NNaN{}) == None{} : Maybe<Nat>}

law chan_rejects_inf:
  {model.chan(model.NInf{}) == None{} : Maybe<Nat>}

law clamp_in_unit:
  for n: Nat
  {Nat.is_le(model.clamp255(n), 255n) == True{} : Bool}

law hex3_equiv:
  for r: Nat
  for g: Nat
  for b: Nat
  {model.expand3(r, g, b) == model.expand6(Nat.mul(17n, r), Nat.mul(17n, g), Nat.mul(17n, b)) : model.Rgba}

law hex4_equiv:
  for r: Nat
  for g: Nat
  for b: Nat
  for a: Nat
  {model.expand4(r, g, b, a) == model.expand8(Nat.mul(17n, r), Nat.mul(17n, g), Nat.mul(17n, b), Nat.mul(17n, a)) : model.Rgba}

law hex_case_insensitive:
  for l: model.HexLetter
  {model.canon_letter(model.lowercase_to_upper(l)) == model.canon_letter(l) : Nat}

law rgb_eq_rgba1:
  for r: Nat
  for g: Nat
  for b: Nat
  {model.form_rgba(model.Rgb3{r, g, b}) == model.form_rgba(model.Rgba4{r, g, b, 255n}) : model.Rgba}

law alpha_clamped:
  for c: model.Rgba
  for k: Nat
  {Nat.is_le(model.rgba_alpha(model.with_alpha(c, k)), 255n) == True{} : Bool}

law gradient_default_angle:
  {model.default_angle(None{}) == 180n : Nat}

law gradient_default_stops:
  {model.normalize2(None{}, None{}) == model.GOff{0n, 100n} : model.GradOffsets}

law shadow_valid_2token:
  for dx: Nat
  for dy: Nat
  {model.parse_shadow(model.ShadowIn{model.NFin{dx}, model.NFin{dy}, model.NFin{0n}, model.NFin{0n}, 2n, False{}}) == model.SomeShadow{dx, dy} : model.ShadowOut}

law shadow_valid_3token:
  for dx: Nat
  for dy: Nat
  for b: Nat
  {model.parse_shadow(model.ShadowIn{model.NFin{dx}, model.NFin{dy}, model.NFin{b}, model.NFin{0n}, 3n, False{}}) == model.SomeShadow{dx, dy} : model.ShadowOut}

law shadow_valid_4token:
  for dx: Nat
  for dy: Nat
  for b: Nat
  for s: Nat
  {model.parse_shadow(model.ShadowIn{model.NFin{dx}, model.NFin{dy}, model.NFin{b}, model.NFin{s}, 4n, False{}}) == model.SomeShadow{dx, dy} : model.ShadowOut}

law shadow_rejects_nan:
  {model.parse_shadow(model.ShadowIn{model.NNaN{}, model.NFin{1n}, model.NFin{0n}, model.NFin{0n}, 2n, False{}}) == model.NoShadow{} : model.ShadowOut}

law shadow_rejects_inf:
  {model.parse_shadow(model.ShadowIn{model.NInf{}, model.NFin{1n}, model.NFin{0n}, model.NFin{0n}, 2n, False{}}) == model.NoShadow{} : model.ShadowOut}

law shadow_rejects_garbage:
  {model.parse_shadow(model.ShadowIn{model.NFin{1n}, model.NFin{1n}, model.NFin{0n}, model.NFin{0n}, 2n, True{}}) == model.NoShadow{} : model.ShadowOut}

law shadow_rejects_5token:
  {model.parse_shadow(model.ShadowIn{model.NFin{1n}, model.NFin{1n}, model.NFin{1n}, model.NFin{1n}, 5n, False{}}) == model.NoShadow{} : model.ShadowOut}
