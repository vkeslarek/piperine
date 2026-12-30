//! The command line of the `piperine` binary, run as a child process: the usage and its errors, `piperine run` and its output options, the four analyses added by the host library, `piperine info`, the project commands (`check`, `build`, `test`, `new`, `clean`, `fmt`), the `py` submenu and the integrated package. Each former target is a module of this one.

mod abi_check;
mod analyses;
mod batches;
mod commands;
mod cosim;
mod external;
mod fast;
mod gradients;
mod info;
mod integrated;
mod interrupt;
mod options;
mod packages;
mod plot_png;
mod plot_terminal;
mod process;
mod project_directories;
mod py;
mod raw;
mod repl;
mod reproducible;
mod run;
mod usage;
