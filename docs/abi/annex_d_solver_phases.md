# Annex D. How each phase of the solver uses the ABI (informative)

This annex is informative. It states what each phase of the solver does, so that the reader can check that each phase finds what it needs.

**Load.** The loader calls `piperine_abi_1`, checks `Library.size` and `Library.minor`, and reads the
device types. For a compiled design, the transpiler compares the default shape of every device type
with the shape its own plan computed, entry by entry, and refuses the library on the first difference. A host reads the parameters of a default shape to learn each one's name,
layout and initial value, and encodes the values it was given.

**Create and bind.** The owner calls `create` once per instance. Bind validates the shape and reads it
by group. From the *linkage* of each pin it finds the pin's net: a port's by its position, a
parameter's is a run of bytes of the instance's parameter block, which starts at the pins' initial values with the given values written over them, a session net's by its
kind; a private pin gets a net of its own. From the *analog tables* the analog solver resolves every
term to two equations and builds the sparsity pattern from the partials of the analog functions,
directly and through the partials of a limit's proposed value; the pattern depends on declarations
only and is fixed here. Each analog function is classified, by the aspects it writes, into the solves
that need it. From the digital functions and the reactions the digital solver derives the one writer
of every net, orders the digital functions, computes the **parameter cone** (the digital functions
whose inputs derive only from parameters and session nets), and refuses the bind, naming the instance
and the site, when the pin of a commit site's least delay is not a parameter net, a session net, a net
such a function writes, or a net nothing writes and no `PORT` links (ABI §7.5). Then the analog solver checks that every discrete pin read by a function that writes
`TERM_KERNEL_VALUE`, `TERM_STEADY_GAIN` or `TERM_RESPONSE` is a parameter, a session net, or written
by a function of the parameter cone (ABI §7.3, condition 4), and refuses the bind naming the function
when one is not: a kernel is constant during an analysis.

**The least delay of a commit.** The solver keeps no copy of a promise: it reads the pin from the store
when it checks a commit, and, when a pin of a least delay has changed (a write, a restore or a rewind of
the store), it works out again which reactions can touch the analog side.

**A DC solve.** Each Newton iteration calls `evaluate` on the analog functions in two passes per instance: first the
functions that write a limit, then those that write terms. A function is called only when the bytes it
reads differ from those of its last call. Reads come from the solution vector, the analog copy, the
limit memory and the call environment (`EQUILIBRIUM` is 1). A term with operator `DIRECT` is stamped in
Norton form with the limit correction; one with `TIME_DERIVATIVE` contributes nothing; one with `DELAY`
contributes its value; one with `CONVOLUTION` contributes its value times the steady gain, which the
function that writes `TERM_STEADY_GAIN` gives. The solve has not converged while a limit's value and its proposed value differ
beyond the limiting tolerance. Under homotopy the device sees only `MINIMUM_CONDUCTANCE` and
`SOURCE_SCALE` move. At the accepted solution the solver evaluates the functions that write
operating-point variables, crossings or step bounds. A trace is recorded whenever a function that
writes one is called, and never causes a call. The same evaluation serves the analyses built on
the linearized operating point: transfer function, pole-zero, S-parameters, sensitivity and
periodic steady state.

**Gradients.** With gradients asked (MSL §23.3), the solver converges, tests and accepts each step as
without them, and only then assembles each stage at its solution, asks every partial, factors the matrix
and solves one right-hand side for each param. It writes only its own state, so no value, step size or
iteration count of the run moves. The sensitivities of a point are kept and restored with its checkpoint,
and only the live ones are kept.

**The mixed operating point.** The digital solver starts: it writes every initial value, fires `START`
and runs the digital functions once. The analog solver solves the equilibrium; while it does, every
continuous pin that has a hold is tied to its hold potential. Crossings that fired are committed
to their events; the digital solver runs the instant; changed discrete pins that analog functions
read for more than an operating-point variable (the pins of a landing, below) are delivered, and the round repeats, at most 20
times. The rounds are one instant: each goes on
at the microstep after the last one run, and the settle phase that follows them runs at the last. What
the settle phase changes is delivered only when a time point or a sweep point follows, so an analysis
that linearizes the operating point reads the state its last round was solved with.

**A transient step.** The owner takes a checkpoint of both sub-solvers and of the observation buffer.
The analog solver proposes the end of the step (step control, step bounds, the stop time, the next due
commit). The digital solver runs the instants due before it, and stops before a **landing**: an instant
that changes a discrete pin that an analog function reads for a term, a limit, a small-signal source, a crossing, a step
bound, a trace or its own fault, or that gives a tolerance or the maximum delay of a term or a crossing, or fires a reaction
that reads a continuous pin, or fires an `IRREVERSIBLE` reaction or a host watch. A function whose only writes are
`OPERATING_POINT_VARIABLE_VALUE` is evaluated for the host: a pin that only such functions read makes no landing and no restart
when it changes, and the variable takes its value at the next accepted solution. In a circuit with no unknown and nothing else
to report, a step ends where such a pin changes, so that the host can read the variable; that instant is no time point. A
crossing heard only under a guard over the values of discrete pins is not located when the guard is false at the instant it
lies in. The analog solver attempts the step on
the values from before the instant. A rejection restores the checkpoint. On acceptance the instant
runs, its changes are delivered with a restart mode, and the observations are flushed. The device is
called by the two sub-solvers only, and is never told of a checkpoint, a rejection or a restore.
A `LAST_ACCEPTED` term contributes the real it kept at the last acceptance; at acceptance the solver
replaces it with the value its function wrote in the accepted solution (6.1.2).

**A convolution in a transient step.** At the operating point the history of a `CONVOLUTION` term
holds one sample, the operating point's value. Before the Newton iterations of a step of size *h*,
the analog solver calls the term's kernel function at the lag to every sample of the history and at
*h*, writing each lag to `TERM_KERNEL_LAG`, and sums the history once (ABI §6.1.1); each iteration
then adds that sum and *K(h)/h* times the present value, with the partials of the value times
*K(h)/h* on the pattern built at bind. At acceptance the value is appended to the history and the
samples that lie on the line through their neighbours within the term's tolerances are dropped; a
rejection restores the history with the checkpoint. A jump keeps the history. In a step that reads
a jump of the design, a term's value is still taken as moving in a line from its last sample unless that value
itself jumps: it changed over the step by more than the term's compaction tolerances allow a sample to move, and by more
than ten times what the last piece of the history that has a width gives for the time of the step. The solver
decides it from the converged solution of a stage, and makes the solve of that stage again when it finds a value that
jumped, until it finds no other. For a value that jumps, the step takes it as constant since the last sample, from which it
jumped, weighted by `K'(h)`, the response to a unit step *h* ago, and at
acceptance the history keeps the jump as two samples at the last sample's time; the slope of `K` over such a
piece of no width is `K'` at its lag, which the solver takes by a central difference of `K` around the lag.

**Crossings.** After an attempt converges, the analog solver evaluates the functions that write
crossing values at the attempted point and compares each with its crossing reference. A crossing that
went from non-positive to positive is located by secant with the Illinois rule, within the crossing's
time and value tolerances; an unlocated one shortens the step. At acceptance its event is committed at
microstep 0 of the accepted tick.

**Horizon and irreversible reactions.** A reaction that reads the aspect `HORIZON` receives the last
tick through which nothing that triggers it or that it reads can change. When another reaction's commit
comes due earlier, the digital solver lowers the horizon and calls the reaction again; only the last
call's commits stand. An `IRREVERSIBLE` reaction is never run ahead and receives an exact horizon.

**The zero-width solve and the retake.** When a discrete pin whose change makes a landing held a
value at the end of one microstep and lost it later in the same instant, the owner delivers those
passing values and asks for a solve of zero width at the instant's time. When the step that arrived
read a jump and a crossing it produced changed what analog functions read, the owner retakes the step.
An instant that ran to its end can be reopened at its next or its last microstep for this.

**AC and noise.** No instant runs. With every limit at its proposed value, each term contributes its
partials times the response of its operator (1, jω, e^(−jω·delay), and for `CONVOLUTION` the response
its function wrote at the frequency). In AC, a partial of a term against
a stimulus source's value injects the phasor that a function wrote. In noise, each noise source is an
injection column with the density a function wrote; the report is keyed by the source's name. Only
functions that read `FREQUENCY` are called again per frequency.

**Outputs of terms.** A term that names no pin and whose output a solve reads is solved with the circuit, as
a row of its own that holds 1 for that output (6.1.3). A solver may remove the row and the output from the
system it factorises, by substitution, and recover the output from the solution: what a device reads is the same.

**Host actions.** A host write to a parameter net or to a session net is first tried on the shadow
store: the parameter cone runs, and then every where condition of every instance is read. If any is
false the write is refused and nothing changes. If a digital function of the cone answers `RESHAPE`,
the write is refused inside a transient; between analyses the owner destroys, re-creates and re-binds
the instances. A write to a `STRUCTURAL` parameter re-creates on every accepted write and is refused
during a run. A host write may address a byte offset inside a net, and may be tried without being made.
A host drive of any other net is an ordinary commit by the host. A host watch on an event, a discrete net or a record stream treats the
instant that fires it as an `IRREVERSIBLE` reaction would. `HORIZON` ends before the tick the host waits for or stops at, and is the instant
itself while a watch on a net, a record or a crossing is armed.

**Observation.** One sink receives changes of discrete nets, commits with the reaction and commit site
that made them, crossings, records and traces. What the digital side observed is buffered until the
step is accepted, and a rejection discards it. Trace records are kept through a rejection and delivered
once an acceptance reaches their time. The host can also read
operating-point variables, term values, the limits still active and the noise of each source by name.
