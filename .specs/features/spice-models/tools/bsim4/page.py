#!/usr/bin/env python3
"""Writes the BSIM4 sections of interface/bsim.md (T118) between the markers, from the rows bsim4_params.py rendered."""
import re, sys
from pathlib import Path
HERE = Path(sys.argv[2]) if len(sys.argv) > 2 else Path(__file__).resolve().parent
page_path = Path(sys.argv[1])
BEGIN = '<!-- bsim4 sections: begin (T118) -->'
END = '<!-- bsim4 sections: end (T118) -->'

def rows(name):
    return (HERE / f'{name}.md').read_text().rstrip('\n').split('\n')

def keyed(name):
    return {re.match(r'\| `([^`]+)`', r).group(1): r for r in rows(name)}

HEADER = ['| Param | ngspice | Type and default | Unit | Meaning | Given-ness | `where` |', '| --- | --- | --- | --- | --- | --- | --- |']
POLARITY = '| `polarity` | `nmos`, `pmos` | `MosfetPolarity = MosfetPolarity::Nmos` | — | The type keyword of the model card: `nmos`, `pmos`. | default (ngspice: `nmos` when the card names neither, `b4set.c` 74) | none |'

out = [BEGIN, '', '## `Bsim4(d, g, s, b)`', '',
 'ngspice: element `M`, `.model ... nmos|pmos level=14` or `level=54` with no `version`, or `version=4.8`, `4.8.1`, `4.8.2`, `4.8.3` (`bsim4/`, BSIM4.8.3 of 2025-05-19). '
 'The Berkeley short-channel model of version 4.8: the threshold with short-channel, narrow-width, DIBL and pocket-implant terms; the mobility of `mobmod` 0 to 6; velocity saturation and the source-end velocity limit; the output resistance (CLM, DIBL, DITS, SCBE); the bias-dependent source and drain resistances of `rdsmod`; impact ionization; GIDL and GISL; the gate tunnelling currents of `igcmod` and `igbmod`; the gate resistance network of `rgatemod` and the body network of `rbodymod`; the charges of `capmod` 0, 1, 2 with the charge-deficit NQS of `trnqsmod` and `acnqsmod`; the junction diodes of `diomod` with trap-assisted tunnelling; the layout-dependent stress and well-proximity terms; thermal noise of `tnoimod` 0, 1, 2 and flicker noise of `fnoimod` 0, 1. '
 'Internal nodes (signals): `drain` and `source` behind the series resistances, `gate` and `midgate` of the gate network, `dbody`, `body`, `sbody` of the body network, and `charge`, the NQS node; each exists in ngspice under the condition of the usage rules below, and here is a short when it does not (design 5.1).',
 '', *HEADER, POLARITY, *rows('bsim4'), '',
 '### Usage rules of `Bsim4`', '',
 '1. **The selectors** (`i32`) and the values ngspice accepts: `mobmod` 0 to 6, `capmod` 0 to 2, `diomod` 0 to 2, `rdsmod` 0 and 1, `rbodymod` 0 to 2, `rgatemod` 0 to 3, `permod` 0 and 1, `fnoimod` 0 and 1, `tnoimod` 0 to 2, `trnqsmod` 0 and 1, `acnqsmod` 0 and 1, `mtrlmod` 0 and 1, `mtrlcompatmod` 0 and 1, `igcmod` 0 to 2, `igbmod` 0 and 1, `tempmod` 0 to 3, `wpemod` 0 and 1, `gidlmod` 0 and 1, `binunit` 1 (lengths in µm in the binning) or any other value (metres), `paramchk` 1 (the checks of `b4check.c` below `paramchk`) or any other value. Another value is replaced by the default with a warning in ngspice (`b4set.c` 74-202, 2378-2412), and here by the same replacement in a body `let` (design 3.5 rule 2); `geomod` outside 0 to 10 is no refusal: `b4geo.c` warns and leaves the areas, perimeters and diffusion resistances zero (150-151, 259-260), and the module does the same.',
 '2. **The internal nodes** (`b4set.c` 2433-2580): `drain` and `source` exist when `rdsmod` is 1, or when `tnoimod` is 1 in a run that has a noise analysis, or when `rsh > 0` and `nrd` (`nrs`) is given and positive, or `nrd` (`nrs`) is left out and `rgeomod` is not 0 and the resistance of `b4geo.c` is positive; `gate` when `rgatemod > 0`; `midgate` when `rgatemod` is 3; `dbody`, `body`, `sbody` when `rbodymod` is 1 or 2; `charge` when `trnqsmod` is 1.',
 '3. **`rgatemod` 2 or 3 with `trnqsmod` or `acnqsmod` 1** is accepted with a warning (`b4check.c` 74): both are modelled.',
 '4. **The stress terms** (`saref`, `sbref`, `ku0`, `kvth0`, `stk2`, `steta0`, ...) apply when `sa > 0`, `sb > 0` and `nf` is 1, or `nf > 1` and `sd > 0` (`b4temp.c` 1630); **the well-proximity terms** when `wpemod` is 1, from `sca`, `scb`, `scc`, or, when none of the three is given, from `sc` (`b4temp.c` 1690).',
 '5. **`k1` and `k2`** given (either) replace the derivation from `nsub`, `xt`, `vbx`, `gamma1`, `gamma2` (`b4temp.c` 1425); **`vth0`** given makes `vfb` follow from it, and left out it follows from `vfb` (`b4temp.c` 1475-1500).',
 '6. **`toxe`, `toxp`, `dtox`** (with `mtrlmod` 0): two of the three give the third (`b4temp.c` 113-140); **`eot`, `toxp`, `dtox`** play the same part with `mtrlmod` 1 and `mtrlcompatmod` 1; with `mtrlmod` 1 and `mtrlcompatmod` 0, `toxp` is computed from `eot` at `vddeot` and `tempeot` (`b4temp.c` 2272-2395).',
 '7. **The SOA limits** `vgs_max` ... `vbdr_max` are read by the safe-operating-area check (`b4soachk.c`), a reaction that writes a warning record (design section 4, `DEVsoaCheck`); they change no current.',
 '',
 '### Fatal checks of `Bsim4`', '',
 'The checks of `b4check.c` and `b4temp.c` that stop ngspice are the `where`s of the table: the one-param checks on their param, the body resistances on `rbdby0`, and the size-dependent checks (the binned values, the effective dimensions, the oxide thicknesses after their defaulting) on `vbdr_max`, the last param (design 3.5 rule 3). The other checks of `b4check.c` are warnings, and the model continues with the value (design 3.5 rule 2). Two fatal checks read the temperature of the run and so are no `where`: `u0temp <= 0` and `vsattemp <= 0` (`b4check.c` 223, 236); decision 9 below says how the module refuses them.',
 '']

def version_section(key, module, title, ngspice_dir, selectors, notes):
    base, mine = keyed('bsim4'), keyed(key)
    removed = [n for n in base if n not in mine]
    added = [mine[n] for n in mine if n not in base]
    changed = [mine[n] for n in mine if n in base and mine[n] != base[n]]
    text = [f'## `{module}(d, g, s, b)`', '', title, '',
            f'The params of `Bsim4` above, with these differences (from `models/bsim.md`, the section `{key}`, and the setup of `{ngspice_dir}/`):', '',
            f'- **Not params of `{module}`** ({len(removed)}): ' + (', '.join(f'`{n}`' for n in removed) if removed else 'none') + '.', '']
    if added:
        text += [f'- **Params `{module}` has and `Bsim4` does not** ({len(added)}):', '', *HEADER, *added, '']
    text += [f'- **Params whose declaration or default differs** ({len(changed)}):', '', *HEADER, *changed, '',
             f'- **Selectors**: {selectors}', *[f'- {n}' for n in notes], '']
    return text

out += version_section('bsim4v7', 'Bsim4V7', 'ngspice: element `M`, `level=14` or `54` with `version=4.7` (`bsim4v7/`, BSIM4.7.0). Its equations are those of `Bsim4` but for the changes 4.8 brought, which the module task (T124) lists from the difference of the two directories.', 'bsim4v7',
    '`mobmod` 0 to 3, `diomod`, `capmod` 0 to 2, `rdsmod`, `permod`, `rgeomod` 0 and 1, `fnoimod`, `acnqsmod`, `mtrlmod`, `mtrlcompatmod`, `wpemod` 0 and 1, `rbodymod` 0 to 2, `rgatemod` 0 to 3, `tnoimod` 0 to 2, `igcmod` 0 to 2, `igbmod` 0 and 1, `tempmod` 0 to 3 (`b4v7set.c`).',
    ['`fgidl` defaults to 0, not 1, and `gidlmod`, `gidlclamp`, `idovvds`, `ketac` with its binning are 4.8 parameters `Bsim4V7` does not have.'])
out += version_section('bsim4v6', 'Bsim4V6', 'ngspice: element `M`, `level=14` or `54` with `version=4.6` (`bsim4v6/`, BSIM4.6.5).', 'bsim4v6',
    '`mobmod` 0 to 3, `diomod`, `capmod` 0 to 2, `rdsmod`, `permod`, `rgeomod` 0 and 1, `fnoimod`, `tnoimod` 0 and 1, `trnqsmod`, `acnqsmod`, `wpemod` 0 and 1, `rbodymod` 0 to 2, `rgatemod` 0 to 3, `igcmod` 0 to 2, `igbmod` 0 and 1, `tempmod` 0 to 3 (`b4v6set.c`).',
    ['No `mtrlcompatmod` and none of the 4.7 additions (the new GIDL/GISL parameters, `tnfactor`, `teta0`, `tvoffcv`, `dvtp2` to `dvtp5`, ...): the list above names each.'])
out += version_section('bsim4v5', 'Bsim4V5', 'ngspice: element `M`, `level=14` or `54` with `version=4.5` (`bsim4v5/`, BSIM4.5.0).', 'bsim4v5',
    '`mobmod` 0 to 2, `diomod`, `capmod` 0 to 2, `rdsmod`, `permod`, `rgeomod` 0 and 1, `fnoimod`, `tnoimod` 0 and 1, `trnqsmod`, `acnqsmod`, `wpemod` 0 and 1, `rbodymod` 0 to 2, `rgatemod` 0 to 3, `igcmod` 0 to 2, `igbmod` 0 and 1, `tempmod` 0 to 2 (`b4v5set.c`).',
    ['`ud` defaults to 1e14 (the mobility parameter of 4.5), not 0; there is no material model (`mtrlmod`, `eot`, `phig`, ...).'])

out += ['## Ngspice parameters of BSIM4 with no param', '', '| ngspice | Device | Row of design section 3.9 |', '| --- | --- | --- |']
for d in ('bsim4', 'bsim4v7', 'bsim4v6', 'bsim4v5'):
    out += [f'| `version` | {d} | `level-version`: the module |', f'| `nmos`, `pmos` | {d} | `type-keyword`: the param `polarity` |']
    if d == 'bsim4':
        out += [f'| `ic` (the vector of initial conditions) | {d} | `ic-vector`: the scalar params `icvds`, `icvgs`, `icvbs` |']
    out += [f'| `sens_*` | {d} | `sens` |']
out += ['', '## Decisions taken (BSIM4)', '']
DEC = [
 "**The module is the version.** `Bsim4` is BSIM4.8.3, what ngspice-47 runs for `level=14` or `54` with no `version` and for any `version` that starts with `4.8`; `version` is no param (design 3.1 rule 1). The branches of 4.8.0 in the sources (`b4set.c` 358, `b4temp.c` 1375, `b4noi.c` 369, 421, 448) are dead: `b4set.c` 207 tests `!strncmp(version, \"4.8\", 3)` first, so every `4.8*` string runs as 4.8.3 (measured: `version` 4.8.0, 4.8.1, 4.8.2, 4.8.3, 4.80 and none give the same `v(d)` and `onoise_total`; 4.9 is refused). A 4.8.0 card is placed on `Bsim4` with ngspice's own answer (deviations.md, BSIM4-7; corrected in fix round 1, review sm-e).",
 "**One param for a name in both tables** (design 3.2 rule 3): `rbdb`, `rbsb`, `rbpb`, `rbps`, `rbpd`, `xgw`, `ngcon`, `trnqsmod`, `acnqsmod`, `rbodymod`, `rgatemod`, `geomod` (and `rgeomod` in the earlier versions). ngspice's instance value replaces the model's; here the placement replaces what the card bound, the same effect. Their given-ness in the map is that copy and nothing else, so they are `f64 = default` and `i32 = default`.",
 "**A selector outside its values** is replaced by the default, in a body `let`, as ngspice's setup does with a warning (design 3.5 rule 2). For the instance selectors ngspice falls back to the model's value; with one param that value is the default. `geomod` outside 0 to 10 is not replaced: ngspice warns and continues with zero areas, perimeters and diffusion resistances (`b4geo.c` 150-151, 259-260), and the module computes the same zeros (corrected in fix round 1, review sm-e finding 17).",
 "**Temperature.** BSIM4 has no instance `temp` in ngspice, so the module has none (name fidelity, design 6.4); its temperature is the run's, `device_kelvin(None, 0.0)`. ngspice-47 accepts `dtemp` and no equation of BSIM4 reads it (`b4set.c` 2374 defaults it, `b4par.c` 169 stores it, `b4ask.c` returns it; `b4temp.c` 96, `b4ld.c` 1133 and `b4noi.c` 536-538 read `ckt->CKTtemp`; the same in `bsim4v7`, `bsim4v6`, `bsim4v5`): the module keeps `dtemp` as a param, says so in its `///`, and reads the run temperature, the noise's included (measured: `dtemp` 0 and 80 give the same `i(vd)`).",
 "**`m`** is `Option<f64>`: left out `multiplicity()`, else 1 (design 3.7 rule 4); `mult_i`, `mult_q`, `mult_fn` are the variability factors of the current, the charge and the flicker noise, `mult_fn` left out `mult_i`.",
 "**The unit of a binning param** (`l...`, `w...`, `p...` of 160 parameters) is the unit of its base times µm (`l`, `w`) or µm² (`p`): `binunit` 1, the default, bins over `1e-6 / leff`. With `binunit` 0 the factor is m or m².",
 "**`given-ness read` and `computed default` rows are `Option`**, resolved in the body in ngspice's order (`b4set.c`, then `b4temp.c`); the one exception is the instance copy of decision 2. The binned `aigs`, `aigd`, `bigs`, ... are `f64 = 0.0`: `b4set.c` 650-700 replaces them by the binned `aigsd` (`bigsd`, `cigsd`) unless `aigsd` is left out and `aigs` or `aigd` is given, and the body makes that replacement.",
 "**`wnflag`** is a param read by no equation: ngspice reads it to choose a bin by `w / nf` (`inp2m.c`), which in MSL is the binning function of the card (design 3.6 rule 4); the module carries it so that the function can read it. `wnflag`, `lmin`, `lmax`, `wmin` and `wmax` are read only by binning, by no equation of the module; the `wnflag` cells hold a binning function over two aliases `Card1`, `Card2`, not the module.",
 "**The two fatal checks that read the run's temperature** (`u0temp <= 0`, `vsattemp <= 0`, `b4check.c` 223, 236) are not `where`s: the module refuses them where the run's temperature is known. ngspice refuses the instance before the operating point; the module's refusal is the run's (`P0001`-class is for forms; this is a value), written by the model task (T119) with the form the language gives for a refusal at the start of a run, and reported if it has none.",
 "**`tnoimod` 1 and the noise analysis.** ngspice creates the `drain` and `source` nodes for `tnoimod` 1 only when the deck holds a noise analysis (`b4set.c` 2436), and then, with no resistance, stamps 1e3 S (`b4temp.c` 2065). The module has the two signals always; their branch is that conductance under `analysis(Analysis::Noise)` with `tnoimod` 1, and a short otherwise.",
 "**The SOA limits** keep ngspice's declarations; the `given-ness read` ones are `Option`, and the check (T122) places its warning only for a limit that is given, as `b4soachk.c` does.",
 "**The fatal checks** are the `where`s of the table; the size-dependent ones are one `where` on the last param, `vbdr_max`, through the function `bsim4_size_checks_pass` of the model file, which restates the effective dimensions and the binning of `b4temp.c` (design 3.5 rules 1, 3, 4).",
 "**Doping given in 1/m^3.** The model setters of every version multiply `ndep` and its bins above 1e20, and `nsd`, `ngate` and their bins above 1e23, by 1e-6 (`b4mpar.c` 283-300, 1560-1578, 2184-2202, 2808-2826; `b4v7mpar.c` 279-294, `b4v6mpar.c` 270-285, `b4v5mpar.c` 198-213 and their bins), except that before 4.8 the base `nsd` and `ngate` are rescaled only above 1.000001e24 (`b4v7mpar.c` 286, 292, `b4v6mpar.c` 277, 283, `b4v5mpar.c` 205, 211; cells `doping_nsd_below_old_limit`, `doping_ngate_below_old_limit`): the module reads each through `doping_per_cubic_centimetre`, in the body and in the size check of the `where` (design 3.5).",
 "**`rgeomod` in the earlier versions is the instance's.** `Bsim4V7`, `Bsim4V6` and `Bsim4V5` read `rgeomod` as the instance param: a value other than 0 and 1 takes the model's value, 0 when the card does not give one (`b4v7set.c` 2285-2291, `b4v6set.c` 2134-2140, `b4v5set.c` 1780-1786). A card that gives an invalid model `rgeomod` (which ngspice makes 1, `b4v7set.c` 142-147) is not expressed by the one param; the twins place `rgeomod` on the instance.",
]
for i, d in enumerate(DEC, 1):
    out.append(f'{i}. {d}')
out += ['', END]
block = '\n'.join(out) + '\n'
if page_path.exists():
    text = page_path.read_text()
    if BEGIN in text:
        text = text[:text.index(BEGIN)] + block + text[text.index(END) + len(END) + 1:]
    else:
        text = text.rstrip('\n') + '\n\n' + block
else:
    text = '# Interface page: bsim (`std::spice::bsim`)\n\nThe page of the family `bsim`: one section per module, one row per param. The BSIM4 sections are written by T118 from design 3, `interface-review.md` 10.3, `models/bsim.md` and the ngspice-47 setup, temperature, check and parameter files of `bsim4/`, `bsim4v7/`, `bsim4v6/`, `bsim4v5/`; units from the BSIM4.8 manual (Appendix A). Columns as in `passive.md`: *Param* is the MSL name, *ngspice* the ngspice name, *Unit* is `—` for a pure number.\n\n' + block
page_path.write_text(text)
print(len(block.split('\n')))
