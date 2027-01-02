# A wish for 0.6.0: gradients of `Option<f64>` params

Not a fault: §23.3 rule 6 gives a gradient to an `f64` param alone, and the request is `E0809` ("it is no `f64`").

**Who meets it.** 161 params of `Bsim4` are `Option<f64>`, `vth0`, `toxe` and `u0` among them: the ones a designer asks for
first. `delvto` and `mulu0` are the way round for two of them.

**What it would mean.** An `Option<f64>` param has a derivative where the instance gives it: `Some(x)` is a real leaf like any
other. A left-out one (`None`) has no value to move, and stays refused, by name: "give it to have its derivative". The value the
model then computes in its place (`vth0` from the doping) is not a param and is not differentiated.

**What it costs.** The dependency analysis of §21 already carries tangents through the payload of a composite for `let`s; the
work is on the param side: the leaf `param.Some.0` in the gradient reads, its seed, its place in the metadata (a param is
`Available` when given, and the metadata is per instance, so this is known), and `is_some()` read as a selection. No rule of the
events changes. Structural `Option` params stay excluded.

**To decide.** The wording of §23.3 rule 6; whether `sens` takes them too (it should, it is the same request); the column name
(the param path, with no `.Some`).
