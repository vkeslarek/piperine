# Annex A. Concepts (informative)

This annex is informative. It defines each entry of the four catalogues in one sentence, states the twelve contracts and the judgements behind the three merges of entries into one table, and says where each thing a device author has goes.

## A.1 The two organising ideas

**Idea 1. The solver keeps and the code computes; a shape lists where values are kept and what
computes, and nothing else.** A device has no memory, so every value that outlives a call is kept by
the solver. The shape has three groups of tables and needs no fourth: **pins** (three tables), **the
analog tables** (six) and **code** (two).

The asymmetry between the two sides follows from one fact. Digital code produces its results *in* pins:
a digital function writes a discrete pin, and a reaction commits to one. Analog code cannot do that,
because the net of a continuous pin is an unknown, which the solver solves and nobody assigns.
Everything analog code produces needs another place to go, and the six analog tables are those places.
That is also all the six have in common, and this specification claims no more for the group. The same fact
gives the two kinds of function: a function that writes pins is digital, and one that writes analog
tables is analog.

All code names what it touches in one way: an **aspect** and an index. Reading an aspect gives the
facet's state; writing it sets that state.

**Idea 2. Every table has a one-sentence contract.** The contract says what the solver MUST do for an
entry of the table. The contract of each table is normative in section 3.4; here are the twelve.

| Table | The contract |
| --- | --- |
| `continuous_pins` | Solve the pin's unknown, and give code its value. |
| `discrete_pins` | Hold the net's bytes; change them only at a microstep; say what changed. |
| `event_pins` | Mark the microsteps in which the net fires, and run the reactions it triggers. |
| (the field `linkage` of those three) | Put the pin on the net the linkage names. |
| `terms` | Add the value, through the term's operator, to the equation of one unknown and subtract it from another's. |
| `limits` | Hold an iterate between Newton iterations, and do not converge while it differs from the device's proposal. |
| `small_signal_sources` | Read as zero in every solve; in the source's small-signal analysis, inject the strength through the declared partials. |
| `crossings` | When the value goes from non-positive to positive between accepted solutions, locate the instant and fire an event. |
| `operating_point_variables` | At each accepted solution, store the value for the host to read by name. |
| `traces` | Deliver every record that an evaluation wrote, whatever becomes of the step. |
| `functions` | Call the code when its kind's schedule requires, and never otherwise. |
| `reactions` | Call the code when an event that triggers it fires, and queue its commits. |

Entries with different contracts are in different tables. That is why a crossing, an operating-point
variable and a trace are three tables although each is "a value that enters no equation", and why a
limit is apart from a small-signal source.

The converse is not a rule, and this specification does not claim one. In three places entries whose
contracts differ in more than a word share a table, by judgement, and here is the judgement.

| Merged | What differs under the one sentence | Why merged all the same |
| --- | --- | --- |
| the four term operators | what the solver keeps (nothing; a history of values and currents; a history of values; a history of values and the kernel's weights over it) and what can follow (nothing; a rejected step; a failed solve; a failed solve) | Every term ends in the same two equations with the same signs (6.1), and only what the solver keeps differs. The first three share every field but one tolerance each and every aspect but `TERM_DELAY`; `CONVOLUTION` adds two compaction tolerances and the four kernel aspects (6.1.1), which the other operators leave unused as they leave each other's tolerance. Split, they are four tables for one idea that every circuit simulator calls a contribution, and a convolution table would repeat every field of a term. |
| analog and digital functions | the caller, the schedule, the partials wanted, the statuses, the error report (7.2) | They share the struct, the frame, the entry point and the purity contract, and they are one table today. Split, a second entry point returns and a function index needs a table beside it. |
| the fourteen linkages | a port has a position, windows and absence; a parameter has host writes and the shadow; a session net is set by the owner | One question, "which net?", with one answer per pin. Split, they are three tables that can name a pin twice or not at all. |

---

## A.2 The concepts

The index gave the nine kinds of the core. This section defines each entry of the four catalogues in
one sentence; The normative chapters specify them.

**Packaging.** A **library** is a versioned collection of device types exported under the symbol
`piperine_abi_1`. A **device type** is a named kind of device: its four entry points and its *default
shape*, the shape of an instance created with no parameter value given, from which a host and a loader
learn about the device type without creating anything. An **instance** is one occurrence of a device
type in a circuit. A **shape** is the complete, immutable description of the structure of one instance.
A **layout** is a size, an alignment and fields over a closed set of scalars.

**The catalogue of pins.** A *net* is something of the circuit that instances share: an *unknown* of
the analog solver (a node potential or a branch flow), a store of bytes in the digital solver, or an
*event*. A **pin** is the instance's end of one net.

| Pin | Definition |
| --- | --- |
| **Continuous pin** | A pin on an unknown: one real number that the analog solver determines. |
| **Discrete pin** | A pin on a net that holds bytes of a layout, which change only at a microstep; one value, or an array of them. |
| **Event pin** | A pin on an event: a net that holds nothing and fires at a microstep. |

**The catalogue of linkages.** The **linkage** of a pin names its net.

| Linkage | The net |
| --- | --- |
| private | the instance's own; nothing else reaches it |
| **port** | the one the netlist connects, by position |
| **parameter** | one that the host writes under the pin's name |
| eleven **session nets** | one that the session provides for the whole design: the temperature, whether it was given, the time resolution, the five kinds of analysis, the events `START` and `SETTLE`, and a named *session parameter* |

**The catalogue of analog tables.**

| Analog table | Definition |
| --- | --- |
| **Term** | A real value added to the equation of one unknown and subtracted from that of another: directly, through a time derivative, after a delay, or convolved with a kernel over its history. |
| **Limit** | An iterate that the solver holds between Newton iterations for one nonlinear quantity. |
| **Small-signal source** | A source that is zero in every solution and that one small-signal analysis injects: a noise analysis (a *noise source*) or an AC analysis (a *stimulus source*). |
| **Crossing** | A real value whose passage from non-positive to positive fires an event, at a time the solver locates. |
| **Operating-point variable** | A named value that the solver stores at each accepted solution and the host reads. |
| **Trace** | A record that an evaluation writes and the host receives whatever becomes of the step. |

**Code.** A **function** is pure code with declared reads, writes and partial derivatives. One that
writes analog tables is an *analog function*, called by the analog solver when a solve needs a result
of it; one that writes pins is a *digital function*, called by the digital solver when something it
reads changed. A **reaction** is code called at a microstep in which an event that triggers it fired;
its only effect is *commits*, made through its **commit sites**. A commit is a write of bytes to a
discrete pin, or a firing of an event pin, that applies at a later instant.

**The catalogue of aspects.** An **aspect** is one facet of the entries of one table; with an index, it
is how code names anything it reads or writes. Twenty-one aspects belong to the tables (section 7.1
lists them), four of them the kernel of a convolution term. Eight belong to no table: the seven values of the **call environment**, which a call receives
(the time, the frequency, the two continuation values, whether the solve is an equilibrium, the tick
and the horizon), and the **step bound**, a result that caps the next transient step and needs no entry
to hold it.

A **where condition** is a boolean discrete pin, marked by a flag, that must hold after any host write
to a parameter or to a session net. It is the language's word and needs no table.

## A.3 Where does X go?

One place for every sort of datum and every operation a device needs. The left column is what an author
has in hand; the right is the one place it goes.

| What the author has | Where it goes |
| --- | --- |
| a port | a pin whose linkage is `PORT` |
| an internal node of an MSL body | a continuous pin whose linkage is `PORT`, which the circuit wires to a node of its own |
| the flow unknown of a potential branch | a continuous pin whose linkage is `PRIVATE` |
| the initial condition of a node (`= value`) | `hold_potential` of its continuous pin |
| the absolute tolerances of a nature | `potential_tolerance` and `flow_tolerance` of the continuous pin |
| a parameter; its default | a discrete pin whose linkage is `PARAMETER`; its `initial_value` |
| a parameter whose every change needs another structure | the same pin, flagged `STRUCTURAL` |
| a parameter value that this structure cannot take | the status `RESHAPE`, from a digital function of the parameter cone |
| a rule that a parameter must obey (`where`) | a digital function that computes a boolean discrete pin flagged `WHERE_CONDITION` |
| the temperature, a session parameter, the kind of analysis | a discrete pin linked to that session net |
| the time, the frequency, `gmin`, the source scale, the tick, the horizon | a read of that aspect of the call environment |
| setup code; what depends on the temperature or on parameters only | a digital function that reads those pins and writes a private discrete pin |
| device memory; a piece of state; a register | a private discrete pin, written by commits |
| an array or a memory | a discrete pin with an `element_count` |
| a timer; a breakpoint; "wake me at" | a commit with a delay to a private event pin |
| a current; a charge; a delayed value | a term with operator `DIRECT`; `TIME_DERIVATIVE`; `DELAY` |
| the rate of a `ddt`, the value of a `delay` or of a `last_accepted`, read in the model | the output of a term that names no pin (`TERM_OUTPUT`, 6.1.3) |
| a value convolved with a kernel over its history (`convolve`) | a term with operator `CONVOLUTION`, and three functions that write its kernel's second integral, steady gain and frequency response (6.1.1) |
| the tolerances of the history of a `convolve` | `compaction_relative_tolerance` and `compaction_absolute_tolerance` of the term: discrete pins holding a real, or `SESSION_DEFAULT` |
| the tolerance of a `ddt`; the bound of a `delay`; the tolerances of a `cross` | a discrete pin holding a real, computed by a digital function and named by the term or the crossing |
| junction limiting | a limit |
| `noise(…)`; `ac_stim(…)` | a small-signal source of kind `NOISE`; `STIMULUS` |
