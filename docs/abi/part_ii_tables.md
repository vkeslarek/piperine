# Part II. Pins, linkage and the analog tables

This part is normative. The words MUST, MUST NOT, MAY and SHOULD are used as in RFC 2119. "The solver" means the three solver crates together; "the producer" is whoever built a library or a shape; "the caller" is the code that calls an entry point. A section is cited as `ABI §n.m`.

## 4. Pins

A **pin** is the instance's end of one net of the circuit. The three tables are the three sorts of net.

```rust
#[repr(C)] pub struct ContinuousPin {
    pub name: Str,                  // @0
    pub origin: Str,                // @16
    pub unit: Str,                  // @32
    pub linkage: Linkage,           // @48
    pub present: u32,               // @60
    pub hold_potential: f64,        // @64   optional 0
    pub potential_tolerance: f64,   // @72   optional 1
    pub flow_tolerance: f64,        // @80   optional 2      size 88
}

#[repr(C)] pub struct DiscretePin {
    pub name: Str,                  // @0
    pub origin: Str,                // @16
    pub unit: Str,                  // @32
    pub layout: Layout,             // @48
    pub linkage: Linkage,           // @80
    pub present: u32,               // @92
    pub flags: u32,                 // @96   discrete_pin_flag::*
    pub initial_value: Bytes,       // @104  optional 0
    pub element_count: u64,         // @120  optional 1      size 128
}

#[repr(C)] pub struct EventPin {
    pub name: Str,                  // @0
    pub origin: Str,                // @16
    pub linkage: Linkage,           // @32      size 48
}
```

**4.1 Continuous pin.** Its net is one unknown of the circuit: a node potential or a branch flow. It
has one equation, to which terms contribute (section 6.1).

- `hold_potential` is the value of the language's `= value` on a node: it is where Newton starts, and
  during the operating point of a transient the unknown is tied to that potential by a potential
  source to ground, the *hold*, which is removed as the first step begins
  ([the operating point of a transient](../spec/part_v_execution.md)).
- `potential_tolerance` is the absolute tolerance that applies when the pin is on a node, and
  `flow_tolerance` the one that applies when it is on a branch unknown. Each tightens the session's
  value and never loosens it. On a node shared by several instances the smallest applies. A private
  pin, and a port that the netlist leaves unconnected, is on a branch unknown of its own. A private
  pin is never a node: an internal node of a body is a `PORT` pin, wired by the netlist.

**4.2 Discrete pin.** Its net holds bytes of `layout`, which change only at a microstep. With
`element_count` present the net is an array of that many values of the layout, of which the solver
stores only those written; `element_count` MUST then be at least 1.

`initial_value` is what the net holds when an analysis starts from initial values; the owner commits it
at instant (0, 0). For an array it is one element, which every element starts with, or every element.

| `discrete_pin_flag::` | Bit | Meaning |
| --- | --- | --- |
| `UNTRACKED` | 1 | The store keeps no previous value and no change for the net. No function reads it. A commit to it never prolongs an instant. |
| `RECORD_STREAM` | 2 | Every commit to the net is delivered to the host as a record of the stream `<instance path>.<name>`, and the store tracks nothing for it. The flag is a strict superset of `UNTRACKED`: it does all that `UNTRACKED` does, and delivers records. |
| `RELAXED_LOOP_ALLOWED` | 4 | A dependency loop among digital functions MAY pass through the net and is solved by relaxation. |
| `STRUCTURAL` | 8 | The net refuses a host write during a run. On a parameter it states that every change selects a shape, and the owner re-creates the instances on each accepted write (9.3). |
| `WHERE_CONDITION` | 16 | The pin is a **where condition**: it MUST have a boolean at byte 0, and it *holds* when that byte is nonzero. Section 9.4 says when where conditions are read. |

The first four flags and the initial value describe the *net*. When several pins are on one net, the
net has a flag when any of them sets it, and takes its initial value from the first pin that has one
and is not a parameter. A pin on a run of the elements of an array net gives the initial value of
those elements alone, and they take it before the one of the whole array; of two such pins on one
element, the one of the later instance gives it.

**4.3 Event pin.** Its net holds no bytes. It *fires* at a microstep: whenever a commit to it applies
(a reaction's, the host's, or the one the solver makes for an accepted crossing), and whenever a
digital function writes a nonzero byte to it. An event pin has no options: it is always tracked, and no
dependency loop passes through it.

## 5. Linkage

```rust
#[repr(C)] pub struct Linkage {
    pub linkage_kind: u32,      // @0   linkage_kind::*
    pub port_position: u32,     // @4   PORT only
    pub flags: u32,             // @8   linkage_flag::OPTIONAL 1      size 12
}
```

The linkage of a pin names the net it is on. Fourteen nets can be named: one that belongs to the
instance, one that the netlist chooses, one that the host addresses by name, and the eleven that the
session provides for the whole design, which are the **session nets**.

| `linkage_kind::` | Value | The net | Allowed in |
| --- | --- | --- | --- |
| `PRIVATE` | 1 | a net of the instance's own, which no other instance and no host write reaches | the three pin tables |
| `PORT` | 2 | the net of the netlist's connection number `port_position`: a **port**. The netlist may wire a port to a node of its own, as it does for the internal node of an MSL body | the three pin tables |
| `PARAMETER` | 3 | a value that the host writes under the pin's name, one per instance: a **parameter**. The solver MAY keep the parameters of an instance in one net and one copy of the bytes for instances whose parameters are equal; no read can tell | `discrete_pins` |
| `TEMPERATURE` | 4 | the run's temperature | `discrete_pins` |
| `TEMPERATURE_GIVEN` | 5 | whether the run set its temperature | `discrete_pins` |
| `RESOLUTION` | 6 | the time resolution, in seconds | `discrete_pins` |
| `ANALYSIS_DC` | 7 | the analysis in course is a DC analysis | `discrete_pins` |
| `ANALYSIS_TRANSIENT` | 8 | … a transient | `discrete_pins` |
| `ANALYSIS_AC` | 9 | … an AC analysis | `discrete_pins` |
| `ANALYSIS_NOISE` | 10 | … a noise analysis | `discrete_pins` |
| `START` | 11 | fires once when an analysis starts from initial values | `event_pins` |
| `SETTLE` | 12 | fires in the settle phase of a time point | `event_pins` |
| `SESSION_PARAMETER` | 13 | the session parameter whose name is the pin's name | `discrete_pins` |
| `ANALYSIS_DC_SWEEP` | 14 | … a DC sweep: true at every point of it, beside `ANALYSIS_DC`, and false in an operating point that is not a point of a sweep | `discrete_pins` |

`Linkage` is a tagged union and is specified as one: `port_position` belongs to the kind `PORT` and
MUST be 0 under every other kind. Two kinds use the pin's `name` as data: `PARAMETER` and
`SESSION_PARAMETER`. Under every other kind the name is descriptive.

**5.1 Ports.** The values of `port_position` in a shape, over the three tables together, MUST be the
integers from 0 to one less than the number of ports, each once. The netlist binds its *i*-th
connection to the port of position *i*. It MAY bind a discrete port to a whole net, or to a window of
consecutive elements of an array net: one element for a single-valued pin, `element_count` elements for
an array pin. Bind refuses a window of another length and an array net of another element count. A port that the netlist leaves unconnected gets a net of its own.

**5.2 Parameters.** The parameter's name is the pin's name, its layout the pin's layout, and its
default the pin's initial value; a value the netlist or the host gives replaces the default. The host
writes a parameter by name; nothing else writes it. No two parameters of a shape have one name.

**5.3 Session nets.** Several pins, of one instance or of many, MAY be linked to one session net. The
layout of the pin MUST be one into which the owner can encode the net's value, and the owner encodes it in the
**first field** of the layout:

- a real for `TEMPERATURE` and `RESOLUTION`, of leaf `F64` or `F32`;
- a boolean for `TEMPERATURE_GIVEN` and for an `ANALYSIS_*` net, of leaf `BOOL` or `U8`, which the owner sets to
  true or to 1.0 (a real field of leaf `F64` or `F32` takes 1.0 for true and 0.0 for false); `TEMPERATURE_GIVEN`
  follows the rule of the `ANALYSIS_*` nets: true when the run set its temperature;
- for `SESSION_PARAMETER`, the value the session gave, in the first field, of the type the pin's layout gives it.

The first field of the layout of a `SESSION_PARAMETER` pin is the value; a second field of leaf `BOOL`, where the
layout has one, is set to 1 by the owner when the session gave the value, and left at 0 otherwise. The fields are read
by position, their names mean nothing, and on a pin of another kind a second field is an ordinary one. A `SESSION_PARAMETER` that the session does not provide is an error at bind,
unless the pin is `OPTIONAL` (5.4).

**5.4 `OPTIONAL`.** The flag says what happens when nothing provides the net: the pin is then
**absent**, and reads as zero bytes, in place of the outcome above (a net of its own for an unconnected
port; an error for a missing session parameter). Every other linkage always provides a net, and a
continuous pin is never absent, because an unconnected one is its own unknown; there the flag changes
nothing.

## 6. The analog tables

```rust
#[repr(C)] pub struct Term {
    pub name: Str,              // @0
    pub origin: Str,            // @16
    pub operator: u32,          // @32  term_operator::DIRECT 1 | TIME_DERIVATIVE 2 | DELAY 3 | CONVOLUTION 4 | LAST_ACCEPTED 5
    pub positive: u32,          // @36  a continuous pin, or GROUND
    pub negative: u32,          // @40  a continuous pin, or GROUND
    pub state_tolerance: u32,   // @44  a discrete pin holding a real at byte 0, or SESSION_DEFAULT
    pub maximum_delay: u32,     // @48  a discrete pin holding a real at byte 0, or SESSION_DEFAULT
    pub compaction_relative_tolerance: u32, // @52  a discrete pin holding a real at byte 0, or SESSION_DEFAULT
    pub compaction_absolute_tolerance: u32, // @56  a discrete pin holding a real at byte 0, or SESSION_DEFAULT
    pub interpolation: u32,     // @60  delay_interpolation::LINEAR 1 | QUADRATIC 2 | MIXED 3  size 64
}

#[repr(C)] pub struct Limit { pub name: Str /* @0 */, pub origin: Str /* @16 */ }   // size 32

#[repr(C)] pub struct SmallSignalSource {
    pub name: Str,                      // @0
    pub origin: Str,                    // @16
    pub small_signal_source_kind: u32,  // @32  small_signal_source_kind::NOISE 1 | STIMULUS 2      size 40
}

#[repr(C)] pub struct Crossing {
    pub name: Str,              // @0
    pub origin: Str,            // @16
    pub event_pin: u32,         // @32  index into event_pins
    pub time_tolerance: u32,    // @36  a discrete pin holding a real at byte 0, or SESSION_DEFAULT
    pub value_tolerance: u32,   // @40  a discrete pin holding a real at byte 0, or SESSION_DEFAULT      size 48
}

#[repr(C)] pub struct OperatingPointVariable {
    pub name: Str /* @0 */, pub origin: Str /* @16 */, pub layout: Layout /* @32 */ }   // size 64

#[repr(C)] pub struct Trace {
    pub name: Str /* @0 */, pub origin: Str /* @16 */, pub layout: Layout /* @32 */ }   // size 64
```

Two named values stand where an index is expected and there is none. `GROUND` is `u32::MAX` and stands
for the reference node, which has no equation. `SESSION_DEFAULT` is `u32::MAX − 1` and stands for the
session's own tolerance or bound. Neither can be mistaken for an index.

**6.1 Terms.** The equation of an unknown *x* is

> Σ (direct terms) + d/dt Σ (time-derivative terms) + Σ (delay terms) + Σ (convolution terms) + Σ (last-accepted terms) = 0

over every term of every instance that names a pin on *x*, each counted with a plus sign where it names
the pin as `positive` and a minus sign where it names it as `negative`.

| `term_operator::` | The solver does | Reads |
| --- | --- | --- |
| `DIRECT` | adds the value | — |
| `TIME_DERIVATIVE` | differentiates the value in time, keeps its history, and tests truncation against `state_tolerance` | `state_tolerance` |
| `DELAY` | uses the value as it was `TERM_DELAY` seconds earlier, from a history it keeps up to `maximum_delay`, read between accepted points by `interpolation`; while the value moves over the last `TERM_DELAY` by more than the step test accepts, the solver takes no step longer than the `TERM_DELAY` above 0 written at the accepted solution it starts from | `maximum_delay`, `interpolation` |
| `CONVOLUTION` | keeps the accepted history of the value and adds its convolution with the device's kernel | `compaction_relative_tolerance`, `compaction_absolute_tolerance` |
| `LAST_ACCEPTED` | uses the value the term's function wrote at the last accepted solution, kept from there on (6.1.2) | — |

The four index fields are validated whatever the operator, and each is read only by the operator that the
table gives; `LAST_ACCEPTED` reads none of them. A delay greater than `maximum_delay` fails the solve.
`interpolation` is one of `delay_interpolation::*`, whatever the operator, and is read by `DELAY` alone: at a
time between two accepted points, `LINEAR` reads the line through them, `QUADRATIC` the quadratic through them
and the point before them (the line where no point is before them), and `MIXED` the quadratic unless its value
leaves the range of the three values, the line then. A time inside the present step takes the last two accepted
points and the present value as the three; the weight of the present value is the partial the term carries.

**6.1.1 Convolution terms.** A `CONVOLUTION` term adds `y(t) = ∫₀^∞ k(τ)·x(t − τ) dτ`, where *x* is the
value the term's function writes (`TERM_VALUE`) and *k* is a kernel the device describes three ways,
each written by a function of its own for that term (7.3, condition 4):

| Aspect | What the device writes | Read by the solver in |
| --- | --- | --- |
| `TERM_KERNEL_VALUE` | `K(τ)` at the lag `TERM_KERNEL_LAG`, where `K'' = k`, `K` is continuous with `K(0) = 0` and `K'` is integrable at 0 (it may be unbounded there) | a transient step or a jump solve |
| `TERM_STEADY_GAIN` | `∫₀^∞ k = K'(∞)` | an equilibrium solve, and the history before the operating point |
| `TERM_RESPONSE` | the kernel's frequency response at `FREQUENCY`, as two reals: the real part, then the imaginary | a small-signal sweep |

The history is the accepted pairs (*tⱼ*, *xⱼ*) since the operating point; before it *x* is the
operating point's *x₀*. A transient step to *t*, of size *h* from the last accepted time, adds
*y = g·x₀ + Σⱼ wⱼ·(xⱼ − x₀) + (K(h)/h)·(x − x₀)*, where *g* is the steady gain, the sum runs over the
accepted samples, *x* is the present value, and *wⱼ* is the exact integral of the kernel against the
two linear pieces of the history that meet at sample *j*, which `K` at the lags to the sample and to
its two neighbours gives. The partials of the term are those of *x* times *K(h)/h*. An equilibrium
solve adds *g·x*, with the partials of *x* times *g*; a small-signal sweep adds the partials of *x*
times the response. A sample that lies within `compaction_relative_tolerance` and
`compaction_absolute_tolerance` of the line through its two neighbours MAY be dropped; the first is
never dropped. A convolution adds no time point.

**6.1.2 Last-accepted terms.** A `LAST_ACCEPTED` term adds to the equation, at each iteration of a solve,
the value `v` that the term's function wrote (`TERM_VALUE`) at the last accepted solution, and nothing
else; the solver keeps one real per instance of the term, and whether that real has been written, which the device cannot read. It contributes `0`
where no solution has been accepted, which the call environment tells (rule 2). **(contract)**

1. *Keeping the value.* At the acceptance of a solution, the solver stores the value the term's function
   wrote in that solution, one real per instance of the term. The operating point of a transient is a
   solution that is accepted: the first step reads its value. A solve that is not accepted (a Newton
   iteration, a rejected step, a retaken step, the internal stage of the integrator) stores nothing, and
   reading the term does not make a jump or restart the integrator.
2. *Where it is `None`.* The term adds its kept value in a transient step and nowhere else: an
   equilibrium solve, an operating point, an `ac`, `noise` or `sens` analysis and the operating point of
   a transient add `0`. The language's `last_accepted(x)` is `Some` of the term's value exactly in a
   transient step or jump solve, which the function reads as the session net `ANALYSIS_TRANSIENT` (5.3)
   true and `EQUILIBRIUM` (the aspect of `is_static()`) 0, and `None` otherwise: an equilibrium solve,
   and every solve of an `ac`, `noise` or `sens` analysis, where `is_static()` is false in the
   small-signal sweep. The front end writes that choice; the device reads no flag of presence.
3. *No dependence.* The contribution is a constant of the solve, so it has no partial against any pin of
   that solve, and the solver ignores a partial the function declares for the value it writes to this
   term.
4. *Who writes it.* The function that writes `TERM_VALUE` of a `LAST_ACCEPTED` term is an analog function
   (7.2) like any, and reads the same aspects (7.3); its value goes to `TERM_VALUE` and has one writer
   (V8, bind). A term of another operator is unchanged.
5. *Along a trajectory.* A solver that differentiates a transient against a param (MSL §23.3) gives the
   term of a `LAST_ACCEPTED` the sensitivity of the value it keeps: that of the term's function at the
   previous accepted solution, taken with the motion of that solution's time where it was an event. It
   keeps one real per instance of the term and per param, stored and restored with the value (rule 1).
   Rule 3 is unchanged: within one solve the term has no partial.

**6.1.3 Terms that name no pin.** A term whose `positive` and `negative` are both `GROUND` is in no equation of a
pin. It gives the operator's result as `TERM_OUTPUT`; for a `DIRECT` term that is its value. The output is an
unknown of the solve that the solver gives itself: its equation is `output - operator(value) = 0`. A function a solve
calls may read it, and declares a partial against that read; the solver then calls the term's function in that solve
and tests the truncation of its state. An output that no function of a solve reads is computed after a solution is
found and at every stage of an accepted step, changes no solution, step or time point, and its state is no part of the
truncation test. In a small-signal analysis the output is the operator's phasor. A term may read the output of
another. A term whose value reads its own output, directly or through others, is refused at bind.

> **Amendment.** (question 43, decided 2026-12-24 by delegation) Before, a term that names no pin kept its history and was tested
> against the truncation tolerance, and what it gave could be read only through an unknown of its own. *(PARA REVISÃO)*

> **Amendment.** (2026-12-27, the user's design of unknowns that define themselves) Before, a function of a solve read no
> output, and a definition a solve reads had a private pin, a `DIRECT` term and a term of its operator. *(PARA REVISÃO)*

**6.2 Limits.** A limit has four aspects (section 7): the value `x̂` held for the present iteration,
the value held before it, its age, and the proposed value `x`. A function that limits reads the
previous value and the age and writes the proposed value and the value. Every other function reads the
value, computes at `x̂`, and declares a partial *g* against it; the solver adds *g·(x − x̂)* to the term
and uses *g·∂x/∂unknowns* as the derivative. The solve has not converged while `|x̂ − x|` exceeds the
limiting tolerance. A function that limits may read the value of another limit and declares a partial
*p* of its proposed value against it: the solver calls it after the function that writes that limit, in
the same iteration, and carries *p·(x − x̂)* and *p·∂x/∂unknowns* of that limit into the ones it adds for
this one. Bind refuses functions that read each other's limits, and one that reads a limit it writes. A limit that no function wrote in an iteration is answered with the held value for
all three. In a small-signal analysis `x̂ = x`.

An analog function flagged `OWNS_LIMIT_CORRECTION` writes a limit and the terms that depend on it in
one call, declares no partial against that limit, and reports values already linearized; the solver
then applies only the convergence test. On a function that writes no limit the flag says nothing.

**6.3 Small-signal sources.** The value of a small-signal source reads as 0 in every solve. A function
adds it where the source acts and declares a partial against it. At most one function of the shape
writes its strength; bind refuses a second writer, as it refuses a second writer of a term's value. The
analysis that the kind names injects the strength through the declared partials. A function that limits
may declare one of its proposed value: the source then acts on every term that reads the limit, directly
or through other limits.

| `small_signal_source_kind::` | Value | The strength | Injected by |
| --- | --- | --- | --- |
| `NOISE` | 1 | one real: a spectral density. The source is a **noise source**. | a noise analysis, as one column per source; the report is keyed by `<instance path>.<name>` |
| `STIMULUS` | 2 | two reals: the real and the imaginary part of a phasor. The source is a **stimulus source**. | an AC analysis |

A strength that no function writes is 0.

**6.4 Crossings.** A crossing has a real value. When it goes from non-positive at one accepted
solution to positive at the next, the solver commits a firing of `event_pin` at microstep 0 of the
accepted tick, having located the crossing in time within `time_tolerance` and in value within
`value_tolerance`. A value that is not finite does not fire.

**6.5 Operating-point variables.** At each accepted solution the solver stores the value that the
variable's function wrote, and the host reads it by instance path and name.

**6.6 Traces.** A trace records evaluations, not solutions, and four rules follow from that.

1. Before every call of a function, the caller MUST zero the write buffer of each trace the function
   writes.
2. After the call, a buffer that is not all zero is a record. It is delivered to the host with the
   number of the Newton iteration. A producer SHOULD begin the layout with a boolean that it sets.
3. A trace record is not part of a checkpoint. A restore keeps it, and the host receives the records of
   rejected attempts too, once an acceptance reaches their time.
4. A trace beside another write never causes a call: the function is called because a solve needs that
   write. A function whose only writes are traces is called as one that writes nothing is: at most once
   per Newton iteration, when the bytes it reads differ from those of its last call (7.2).
