# Annex C. Run-time data areas (informative)

This annex is informative. The sentence "the device has no memory" can only be checked against a complete list of where memory is. This is that list. For a device author three columns matter: who writes the area, whether a restore puts it back, and whether its declaration is per instance or folded over every pin on a net.

| Area | Holds | Owner | Declared by | Written by | Restored |
| --- | --- | --- | --- | --- | --- |
| Solution vector | one real per continuous pin | analog solver | `continuous_pins`; a node's tolerance is the smallest over the instances on it | the solver | yes |
| Discrete store | per discrete pin: bytes, previous bytes, last change; sparse for arrays | digital solver | `discrete_pins`; the flags `UNTRACKED`, `RECORD_STREAM`, `RELAXED_LOOP_ALLOWED` and `STRUCTURAL` and the initial value are folded over the pins on the net | applied commits, digital functions, the host | yes |
| Parameter nets | the store entries behind the parameters, one per instance or one shared by a model card | digital solver | a linkage of kind `PARAMETER` | the host only | yes |
| Session nets | temperature, analysis kind, resolution, named session parameters, `START`, `SETTLE` | digital solver | a linkage to a session net | the owner and the host | yes |
| Host initial writes | the host's accepted writes between analyses, replayed at the start of each | owner | — | the host | not part of a step |
| Shadow store | a copy of the discrete store on which a host write is tried | digital solver | — | the parameter cone | discarded |
| Event marks | whether each event fired in the present microstep | digital solver | `event_pins` | commits, digital functions, crossings | yes |
| Commit queue | pending commits, each with the instant it was made and the instant it is due | digital solver | `commit_sites` | `commit`, the host, the owner for crossings | yes |
| Held settle commits | commits of a settle phase, due at the next time point | digital solver | the same | `commit` in a settle phase | yes |
| Analog copy | the bytes and previous bytes of every discrete pin an analog function reads | analog solver | reads of analog functions | the owner's delivery | yes |
| Term histories | for time-derivative terms, past values and currents; for delay terms, past values; for convolution terms, the accepted samples of the value since the operating point, compacted under the term's tolerances, and the operating point's value; for last-accepted terms, one `f64` per instance: the value written at the last accepted solution, the operating point's included, read only in a transient step or jump solve (6.1.2) | analog solver | `terms` | acceptance of a solution | yes |
| Limit memory | held iterate, proposed value, previous iterate, age | analog solver | `limits` | each iteration; acceptance | yes |
| Accepted values | per crossing, its value at the last accepted solution and the locator's bracket; per operating-point variable, its bytes at the last accepted solution | analog solver | `crossings`, `operating_point_variables` | acceptance | yes |
| Function results | the last read bytes, writes and partials of each analog function. It is the memo, and it is also where the solver reads term values and the strengths of small-signal sources from | analog solver | the analog `functions` | each call | no: recomputed from the restored reads, because a function is pure |
| Observation buffer | observations of the digital side since the last accepted step | owner | — | the digital solver | truncated |
| Trace records | the records that evaluations wrote and no acceptance has reached yet | owner | `traces` | every evaluation that writes one | **no: a restore keeps them** |
| Passing values | the first value each analog-read net lost within the instant | digital solver | — | the microstep loop | within the instant |
| Protocol statistics | what ended each step | owner | — | the protocol | no |
| **Instance** | nothing observable | the device | — | the device | no, and it must not need to be |

The tolerances of time-derivative terms, the bounds of delay terms, the compaction tolerances of convolution terms and the tolerances of crossings are
not an area of their own. Each is a discrete pin of the store that a digital function computes
from parameters.

The restore puts the kept real of a last-accepted term back with the history. A rejected step and the internal stage of the integrator do not reach it.

A device type whose instances keep observable state outside these areas (a co-simulated foreign
process) marks the reactions that touch it `IRREVERSIBLE` and pays the price described in annex D.
