//! Fused evaluation against the event engine (design.md §8.7): every design of the digital corpus (`tests/digital`, `tests/events`, `tests/explicit`, `tests/control`, `tests/aggregates`), the designs written for fusion in this directory and the bench's cases at their small sizes run with each fused domain placed as one device and with every instance its own device, under a sink that states the host's interest. What each run observed (every change of a net, every record, in order), the records decoded, the accepted steps and the error are compared byte for byte; a difference is a defect of fusion and is never loosened away. Commits drawn at random are held to a model of §12.1 in `random_commits`. The fused state under a rejected analog step and the buck's DPWM are in `mixed`; the three modes of a domain (its rule's, `Full`, `Tracked`) are held to each other in `modes`. The fusion report and the circuit of four bench cases are pinned as text in `pinned` and `pinned_circuit`.
#![cfg(unix)]

mod cases;
mod differential;
mod mixed;
mod modes;
mod pinned;
mod pinned_circuit;
mod random_commits;
mod report;
