import Base
import ./LAWS.bend as Laws
import ./model.bend as M

# ===========================================================================
# Proofs for T-6.
# ===========================================================================

# ---------------------------------------------------------------------------
# 1. TopicBus
# ---------------------------------------------------------------------------

def Laws.bus_get_data_matches_snapshot(s, t):
  match s:
    case M.Bus{l, d, m}:
      match l:
        case M.Entries{la, lb, lc}:
          match m:
            case M.Entries{ma, mb, mc}:
              match t:
                case M.TA{}:
                  {==}
                case M.TB{}:
                  {==}
                case M.TC{}:
                  {==}

def Laws.bus_mock_shadows_live(s, t, v):
  match s:
    case M.Bus{l, d, m}:
      match m:
        case M.Entries{ma, mb, mc}:
          match t:
            case M.TA{}:
              {==}
            case M.TB{}:
              {==}
            case M.TC{}:
              {==}

def Laws.bus_mock_preserves_live(s, t, v):
  match s:
    case M.Bus{l, d, m}:
      match t:
        case M.TA{}:
          {==}
        case M.TB{}:
          {==}
        case M.TC{}:
          {==}

def Laws.bus_clear_mock_restores_live(s, t):
  match s:
    case M.Bus{l, d, m}:
      match m:
        case M.Entries{ma, mb, mc}:
          match t:
            case M.TA{}:
              {==}
            case M.TB{}:
              {==}
            case M.TC{}:
              {==}

def Laws.bus_publish_clears_ttl(s, t, v):
  match s:
    case M.Bus{l, d, m}:
      match d:
        case M.Entries{da, db, dc}:
          match t:
            case M.TA{}:
              {==}
            case M.TB{}:
              {==}
            case M.TC{}:
              {==}

def Laws.bus_publish_survives_prune(s, t, v, now):
  match s:
    case M.Bus{l, d, m}:
      match l:
        case M.Entries{la, lb, lc}:
          match d:
            case M.Entries{da, db, dc}:
              match t:
                case M.TA{}:
                  {==}
                case M.TB{}:
                  {==}
                case M.TC{}:
                  {==}

def Laws.bus_publish_with_ttl_zero_clears(s, t, v, now):
  match s:
    case M.Bus{l, d, m}:
      match d:
        case M.Entries{da, db, dc}:
          match t:
            case M.TA{}:
              {==}
            case M.TB{}:
              {==}
            case M.TC{}:
              {==}

def Laws.bus_publish_with_ttl_none_clears(s, t, v, now):
  match s:
    case M.Bus{l, d, m}:
      match d:
        case M.Entries{da, db, dc}:
          match t:
            case M.TA{}:
              {==}
            case M.TB{}:
              {==}
            case M.TC{}:
              {==}

def Laws.bus_prune_only_expired_live(s, now, t):
  match s:
    case M.Bus{l, d, m}:
      match l:
        case M.Entries{la, lb, lc}:
          match d:
            case M.Entries{da, db, dc}:
              match t:
                case M.TA{}:
                  {==}
                case M.TB{}:
                  {==}
                case M.TC{}:
                  {==}

def Laws.bus_prune_never_touches_mocks(s, now, t):
  match s:
    case M.Bus{l, d, m}:
      {==}

def Laws.bus_publish_isolates_live(s, p, v):
  match s:
    case M.Bus{l, d, m}:
      match l:
        case M.Entries{la, lb, lc}:
          match p:
            case M.PAB{}:
              {==}
            case M.PBA{}:
              {==}
            case M.PAC{}:
              {==}
            case M.PCA{}:
              {==}
            case M.PBC{}:
              {==}
            case M.PCB{}:
              {==}

def Laws.bus_publish_isolates_ttl(s, p, v):
  match s:
    case M.Bus{l, d, m}:
      match d:
        case M.Entries{da, db, dc}:
          match p:
            case M.PAB{}:
              {==}
            case M.PBA{}:
              {==}
            case M.PAC{}:
              {==}
            case M.PCA{}:
              {==}
            case M.PBC{}:
              {==}
            case M.PCB{}:
              {==}

def Laws.bus_publish_isolates_mock(s, p, v):
  match s:
    case M.Bus{l, d, m}:
      match m:
        case M.Entries{ma, mb, mc}:
          match p:
            case M.PAB{}:
              {==}
            case M.PBA{}:
              {==}
            case M.PAC{}:
              {==}
            case M.PCA{}:
              {==}
            case M.PBC{}:
              {==}
            case M.PCB{}:
              {==}

def Laws.bus_set_mock_isolates_live(s, p, v):
  match s:
    case M.Bus{l, d, m}:
      match p:
        case M.PAB{}:
          {==}
        case M.PBA{}:
          {==}
        case M.PAC{}:
          {==}
        case M.PCA{}:
          {==}
        case M.PBC{}:
          {==}
        case M.PCB{}:
          {==}

def Laws.bus_set_mock_isolates_mock(s, p, v):
  match s:
    case M.Bus{l, d, m}:
      match m:
        case M.Entries{ma, mb, mc}:
          match p:
            case M.PAB{}:
              {==}
            case M.PBA{}:
              {==}
            case M.PAC{}:
              {==}
            case M.PCA{}:
              {==}
            case M.PBC{}:
              {==}
            case M.PCB{}:
              {==}

def Laws.bus_clear_mock_isolates_live(s, p):
  match s:
    case M.Bus{l, d, m}:
      match p:
        case M.PAB{}:
          {==}
        case M.PBA{}:
          {==}
        case M.PAC{}:
          {==}
        case M.PCA{}:
          {==}
        case M.PBC{}:
          {==}
        case M.PCB{}:
          {==}

def Laws.bus_clear_mock_isolates_mock(s, p):
  match s:
    case M.Bus{l, d, m}:
      match m:
        case M.Entries{ma, mb, mc}:
          match p:
            case M.PAB{}:
              {==}
            case M.PBA{}:
              {==}
            case M.PAC{}:
              {==}
            case M.PCA{}:
              {==}
            case M.PBC{}:
              {==}
            case M.PCB{}:
              {==}


# ---------------------------------------------------------------------------
# Markdown helpers
# ---------------------------------------------------------------------------

def add_succ_right(+a: Nat, +b: Nat) ->
  {Nat.add(a, 1n+b) == 1n+Nat.add(a, b) : Nat}:
  match a:
    case 0n:
      {==}
    case 1n+p:
      %add_succ_right(p, b) : {1n+Nat.add(p, 1n+b) == 1n+_ : Nat}
      {==}

def scan_step_len(
  +p: M.Parsed, +line: Nat, +checked: Bool, +text: Nat,
  h: {M.parsed_total(p) == M.item_len(M.parsed_items(p)) : Nat}
) -> {M.parsed_total(M.scan_step(p, line, checked, text))
       == M.item_len(M.parsed_items(M.scan_step(p, line, checked, text))) : Nat}:
  match p:
    case M.Parsed{+items, +total, +completed, +remaining}:
      match checked:
        case True{}:
          %h : {1n+total == 1n+_ : Nat}
          {==}
        case False{}:
          %h : {1n+total == 1n+_ : Nat}
          {==}

def scan_len(+xs: List<&2, M.RawLine>, +line: Nat) ->
  {M.parsed_total(M.scan(xs, line))
     == M.item_len(M.parsed_items(M.scan(xs, line))) : Nat}:
  match xs:
    case Nil{}:
      {==}
    case Con{h, t}:
      match h:
        case M.RPlain{tag}:
          scan_len(t, 1n+line)
        case M.RTask{indent, bullet, checked, text}:
          scan_step_len(M.scan(t, 1n+line), line, checked, text,
            scan_len(t, 1n+line))

def Laws.md_total_equals_len(xs):
  scan_len(xs, 1n)

def scan_step_split(
  +p: M.Parsed, +line: Nat, +checked: Bool, +text: Nat,
  h: {M.parsed_total(p)
       == Nat.add(M.parsed_completed(p), M.parsed_remaining(p)) : Nat}
) -> {M.parsed_total(M.scan_step(p, line, checked, text))
       == Nat.add(M.parsed_completed(M.scan_step(p, line, checked, text)),
                  M.parsed_remaining(M.scan_step(p, line, checked, text))) : Nat}:
  match p:
    case M.Parsed{+items, +total, +completed, +remaining}:
      match checked:
        case True{}:
          %h : {1n+total == 1n+_ : Nat}
          {==}
        case False{}:
          %Equal.sym(Nat, Nat.add(completed, 1n+remaining),
            1n+Nat.add(completed, remaining),
            add_succ_right(completed, remaining))
            : {1n+total == _ : Nat}
          %h : {1n+total == 1n+_ : Nat}
          {==}

def scan_split(+xs: List<&2, M.RawLine>, +line: Nat) ->
  {M.parsed_total(M.scan(xs, line))
     == Nat.add(M.parsed_completed(M.scan(xs, line)),
                M.parsed_remaining(M.scan(xs, line))) : Nat}:
  match xs:
    case Nil{}:
      {==}
    case Con{h, t}:
      match h:
        case M.RPlain{tag}:
          scan_split(t, 1n+line)
        case M.RTask{indent, bullet, checked, text}:
          scan_step_split(M.scan(t, 1n+line), line, checked, text,
            scan_split(t, 1n+line))

def Laws.md_total_equals_completed_plus_remaining(xs):
  scan_split(xs, 1n)

def le_refl(n: Nat) -> M.le_rel(n, n):
  match n:
    case 0n:
      Unit{}
    case 1n+p:
      le_refl(p)

def le_trans(a: Nat, b: Nat, c: Nat,
  h1: M.le_rel(a, b), h2: M.le_rel(b, c)) -> M.le_rel(a, c):
  match a b c:
    case 0n _ _:
      Unit{}
    case 1n+ap 0n _:
      match h1:
    case 1n+ap 1n+bp 0n:
      match h2:
    case 1n+ap 1n+bp 1n+cp:
      le_trans(ap, bp, cp, h1, h2)

def le_succ_r(+n: Nat) -> M.le_rel(n, 1n+n):
  match n:
    case 0n:
      Unit{}
    case 1n+p:
      le_succ_r(p)

def le_add_r(+a: Nat, +b: Nat) -> M.le_rel(a, Nat.add(a, b)):
  match a:
    case 0n:
      Unit{}
    case 1n+p:
      le_add_r(p, b)

def le_add_l(+a: Nat, +b: Nat) -> M.le_rel(b, Nat.add(a, b)):
  match a:
    case 0n:
      le_refl(b)
    case 1n+p:
      le_trans(b, Nat.add(p, b), Nat.add(1n+p, b),
        le_add_l(p, b), le_succ_r(Nat.add(p, b)))

def le_add_same(+c: Nat, +x: Nat, +y: Nat,
  h: M.le_rel(x, y)) -> M.le_rel(Nat.add(c, x), Nat.add(c, y)):
  match c:
    case 0n:
      h
    case 1n+cp:
      le_add_same(cp, x, y, h)

def le_add_add(+a: Nat, +b: Nat, +c: Nat, +d: Nat,
  h1: M.le_rel(a, b), h2: M.le_rel(c, d)) ->
  M.le_rel(Nat.add(a, c), Nat.add(b, d)):
  match a b:
    case 0n _:
      le_trans(c, d, Nat.add(b, d), h2, le_add_l(b, d))
    case 1n+ap 0n:
      match h1:
    case 1n+ap 1n+bp:
      le_add_add(ap, bp, c, d, h1, h2)

def inc_weaken(+a: Nat, +b: Nat, +xs: List<&2, M.Item>,
  hab: M.le_rel(a, b), h: M.inc_below(b, xs)) -> M.inc_below(a, xs):
  match xs:
    case Nil{}:
      Unit{}
    case Con{hd, tl}:
      match hd:
        case M.Item{line, checked, text}:
          (pl, pt) = h
          (le_trans(a, b, line, hab, pl), pt)

def scan_step_inc(
  +p: M.Parsed, +line: Nat, +checked: Bool, +text: Nat,
  h: M.inc_below(1n+line, M.parsed_items(p))
) -> M.inc_below(line, M.parsed_items(M.scan_step(p, line, checked, text))):
  match p:
    case M.Parsed{+items, +total, +completed, +remaining}:
      match checked:
        case True{}:
          (le_refl(line), h)
        case False{}:
          (le_refl(line), h)

def scan_inc(+xs: List<&2, M.RawLine>, +line: Nat) ->
  M.inc_below(line, M.parsed_items(M.scan(xs, line))):
  match xs:
    case Nil{}:
      Unit{}
    case Con{h, t}:
      match h:
        case M.RPlain{tag}:
          inc_weaken(line, 1n+line, M.parsed_items(M.scan(t, 1n+line)),
            le_succ_r(line), scan_inc(t, 1n+line))
        case M.RTask{indent, bullet, checked, text}:
          scan_step_inc(M.scan(t, 1n+line), line, checked, text,
            scan_inc(t, 1n+line))

def Laws.md_line_numbers_strictly_increasing(xs):
  scan_inc(xs, 1n)

# ---------------------------------------------------------------------------
# Markdown toggle
# ---------------------------------------------------------------------------

def not_not(b: Bool) -> {Bool.not(Bool.not(b)) == b : Bool}:
  match b:
    case False{}:
      {==}
    case True{}:
      {==}

def flip_involution(l: M.Line) ->
  {M.flip_line(M.flip_line(l)) == l : M.Line}:
  match l:
    case M.Task{indent, bullet, checked, text}:
      %not_not(checked) : {M.Task{indent, bullet, Bool.not(Bool.not(checked)), text}
        == M.Task{indent, bullet, _, text} : M.Line}
      {==}
    case M.Plain{tag}:
      {==}

def toggle_inv(+n: Nat, +xs: List<&2, M.Line>) ->
  {M.toggle_at(n, M.toggle_at(n, xs)) == xs : List<&2, M.Line>}:
  match n:
    case 0n:
      match xs:
        case Nil{}:
          {==}
        case Con{h, t}:
          match h:
            case M.Task{indent, bullet, checked, text}:
              %not_not(checked) : {M.Task{indent, bullet, Bool.not(Bool.not(checked)), text} <> t
                == M.Task{indent, bullet, _, text} <> t : List<&2, M.Line>}
              {==}
            case M.Plain{tag}:
              {==}
    case 1n+p:
      match xs:
        case Nil{}:
          {==}
        case Con{h, t}:
          %toggle_inv(p, t) : {h <> M.toggle_at(p, M.toggle_at(p, t)) == h <> _ : List<&2, M.Line>}
          {==}

def Laws.md_toggle_involution(n, xs):
  toggle_inv(n, xs)

def toggle_len(+n: Nat, +xs: List<&2, M.Line>) ->
  {M.line_len(M.toggle_at(n, xs)) == M.line_len(xs) : Nat}:
  match n:
    case 0n:
      match xs:
        case Nil{}:
          {==}
        case Con{h, t}:
          {==}
    case 1n+p:
      match xs:
        case Nil{}:
          {==}
        case Con{h, t}:
          %toggle_len(p, t) : {1n+M.line_len(M.toggle_at(p, t)) == 1n+_ : Nat}
          {==}

def Laws.md_toggle_preserves_length(n, xs):
  toggle_len(n, xs)

def toggle_indent(+n: Nat, +xs: List<&2, M.Line>) ->
  {M.indent_at(n, M.toggle_at(n, xs)) == M.indent_at(n, xs) : Maybe<&2, Nat>}:
  match n:
    case 0n:
      match xs:
        case Nil{}:
          {==}
        case Con{h, t}:
          match h:
            case M.Task{indent, bullet, checked, text}:
              {==}
            case M.Plain{tag}:
              {==}
    case 1n+p:
      match xs:
        case Nil{}:
          {==}
        case Con{h, t}:
          toggle_indent(p, t)

def Laws.md_toggle_preserves_indent(n, xs):
  toggle_indent(n, xs)

def toggle_text(+n: Nat, +xs: List<&2, M.Line>) ->
  {M.text_at(n, M.toggle_at(n, xs)) == M.text_at(n, xs) : Maybe<&2, Nat>}:
  match n:
    case 0n:
      match xs:
        case Nil{}:
          {==}
        case Con{h, t}:
          match h:
            case M.Task{indent, bullet, checked, text}:
              {==}
            case M.Plain{tag}:
              {==}
    case 1n+p:
      match xs:
        case Nil{}:
          {==}
        case Con{h, t}:
          toggle_text(p, t)

def Laws.md_toggle_preserves_text(n, xs):
  toggle_text(n, xs)

def Laws.md_toggle_split_involution(s):
  match s:
    case M.Split{+pre, target, +post}:
      match target:
        case M.Task{indent, bullet, checked, text}:
          %not_not(checked) : {M.Split{pre, M.Task{indent, bullet, Bool.not(Bool.not(checked)), text}, post}
            == M.Split{pre, M.Task{indent, bullet, _, text}, post} : M.Split}
          {==}
        case M.Plain{tag}:
          {==}

def Laws.md_toggle_split_preserves_pre(s):
  match s:
    case M.Split{+pre, +target, +post}:
      {==}

def Laws.md_toggle_split_preserves_post(s):
  match s:
    case M.Split{+pre, +target, +post}:
      {==}

def Laws.md_toggle_split_preserves_indent(s):
  match s:
    case M.Split{+pre, target, +post}:
      match target:
        case M.Task{indent, bullet, checked, text}:
          {==}
        case M.Plain{tag}:
          {==}

def Laws.md_toggle_unchecked_raises_completed(pre, post, indent, bullet, text):
  {==}

def Laws.md_toggle_checked_lowers_completed(pre, post, indent, bullet, text):
  {==}

# ---------------------------------------------------------------------------
# Interpolation
# ---------------------------------------------------------------------------

def sappend_nil(+a: M.Str) -> {M.sappend(a, M.TNil{}) == a : M.Str}:
  match a:
    case M.TNil{}:
      {==}
    case M.TCons{c, t}:
      %sappend_nil(t) : {M.TCons{c, M.sappend(t, M.TNil{})} == M.TCons{c, _} : M.Str}
      {==}

def Laws.interp_identity_literal(s, e):
  %sappend_nil(s) : {Some{M.sappend(s, M.TNil{})} == Some{_} : Maybe<&2, M.Str>}
  {==}

def Laws.interp_concatenates_literals(a, b, e):
  %sappend_nil(b) : {Some{M.sappend(a, M.sappend(b, M.TNil{}))}
    == Some{M.sappend(a, _)} : Maybe<&2, M.Str>}
  {==}

def Laws.interp_param_inserted_verbatim(v, p2, s1, s2):
  %sappend_nil(v) : {Some{M.sappend(v, M.TNil{})} == Some{_} : Maybe<&2, M.Str>}
  {==}

def Laws.interp_secret_inserted_verbatim(v, p1, p2, s2):
  %sappend_nil(v) : {Some{M.sappend(v, M.TNil{})} == Some{_} : Maybe<&2, M.Str>}
  {==}

def Laws.interp_missing_param_is_none(k):
  match k:
    case M.K1{}:
      {==}
    case M.K2{}:
      {==}

def Laws.interp_missing_secret_is_none(k):
  match k:
    case M.K1{}:
      {==}
    case M.K2{}:
      {==}

def Laws.interp_literal_then_missing_is_none(s):
  {==}

# ---------------------------------------------------------------------------
# FFT helpers
# ---------------------------------------------------------------------------

def nmax_le_l(+a: Nat, +b: Nat) -> M.le_rel(a, M.nmax(a, b)):
  match a b:
    case 0n _:
      Unit{}
    case 1n+ap 0n:
      le_refl(a)
    case 1n+ap 1n+bp:
      nmax_le_l(ap, bp)

def nmax_le_r(+a: Nat, +b: Nat) -> M.le_rel(b, M.nmax(a, b)):
  match a b:
    case 0n _:
      le_refl(b)
    case 1n+ap 0n:
      Unit{}
    case 1n+ap 1n+bp:
      nmax_le_r(ap, bp)

def nmax_le(+a: Nat, +b: Nat, +c: Nat,
  ha: M.le_rel(a, c), hb: M.le_rel(b, c)) -> M.le_rel(M.nmax(a, b), c):
  match a b c:
    case 0n _ _:
      hb
    case 1n+ap 0n _:
      ha
    case 1n+ap 1n+bp 0n:
      match ha:
    case 1n+ap 1n+bp 1n+cp:
      nmax_le(ap, bp, cp, ha, hb)

def peak_le(+b: Nat, +xs: List<&2, Nat>, h: M.all_le(b, xs)) ->
  M.le_rel(M.peak(xs), b):
  match xs:
    case Nil{}:
      Unit{}
    case Con{hd, tl}:
      (ph, pt) = h
      nmax_le(hd, M.peak(tl), b, ph, peak_le(b, tl, pt))

def all_le_mono(+a: Nat, +b: Nat, +xs: List<&2, Nat>,
  +hab: M.le_rel(a, b), h: M.all_le(a, xs)) -> M.all_le(b, xs):
  match xs:
    case Nil{}:
      Unit{}
    case Con{hd, tl}:
      (ph, pt) = h
      (le_trans(hd, a, b, ph, hab), all_le_mono(a, b, tl, hab, pt))

def all_le_peak(+xs: List<&2, Nat>) -> M.all_le(M.peak_sq(xs), xs):
  match xs:
    case Nil{}:
      Unit{}
    case Con{hd, tl}:
      (nmax_le_l(hd, M.peak_sq(tl)),
       all_le_mono(M.peak_sq(tl), M.nmax(hd, M.peak_sq(tl)), tl,
         nmax_le_r(hd, M.peak_sq(tl)), all_le_peak(tl)))

def sum_sq_bounded(+xs: List<&2, Nat>, +b: Nat, h: M.all_le(b, xs)) ->
  M.le_rel(M.sum_sq(xs), Nat.mul(M.nlen(xs), b)):
  match xs:
    case Nil{}:
      Unit{}
    case Con{hd, tl}:
      (ph, pt) = h
      le_add_add(hd, b, M.sum_sq(tl), Nat.mul(M.nlen(tl), b),
        ph, sum_sq_bounded(tl, b, pt))

def peak_is_zero(+xs: List<&2, Nat>, h: M.all_zero(xs)) ->
  M.is_zero(M.peak(xs)):
  match xs:
    case Nil{}:
      Unit{}
    case Con{hd, tl}:
      match hd:
        case 0n:
          (hz, tz) = h
          peak_is_zero(tl, tz)
        case 1n+p:
          (hz, tz) = h
          match hz:

def bands_tail_len(+n: Nat) -> {M.nlen(M.bands_tail(n)) == n : Nat}:
  match n:
    case 0n:
      {==}
    case 1n+p:
      %bands_tail_len(p) : {1n+M.nlen(M.bands_tail(p)) == 1n+_ : Nat}
      {==}

def Laws.fft_bands_length(mags, n):
  match n:
    case 0n:
      {==}
    case 1n+p:
      %bands_tail_len(p) : {1n+M.nlen(M.bands_tail(p)) == 1n+_ : Nat}
      {==}

def bands_tail_le(+b: Nat, +n: Nat) -> M.all_le(b, M.bands_tail(n)):

  match n:
    case 0n:
      Unit{}
    case 1n+p:
      (Unit{}, bands_tail_le(b, p))

def Laws.fft_bands_in_range(mags, n, h):
  match n:
    case 0n:
      (peak_le(1000n, mags, h), Unit{})
    case 1n+p:
      (peak_le(1000n, mags, h), bands_tail_le(1000n, p))

def bands_tail_zero(+n: Nat) -> M.all_zero(M.bands_tail(n)):
  match n:
    case 0n:
      Unit{}
    case 1n+p:
      (Unit{}, bands_tail_zero(p))

def Laws.fft_silence_yields_zero_bands(mags, n, h):
  match n:
    case 0n:
      (peak_is_zero(mags, h), Unit{})
    case 1n+p:
      (peak_is_zero(mags, h), bands_tail_zero(p))

def Laws.fft_empty_magnitudes_are_silent(n):
  Laws.fft_silence_yields_zero_bands(Nil{}, n, Unit{})

def Laws.fft_band_zero_contains_lowest_bin(m, rest, n):
  match n:
    case 0n:
      nmax_le_l(m, M.peak(rest))
    case 1n+p:
      nmax_le_l(m, M.peak(rest))

def Laws.fft_rms_le_peak(xs):
  sum_sq_bounded(xs, M.peak_sq(xs), all_le_peak(xs))
