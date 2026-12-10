//! `NetWriters`: the writers of one net, the input of P1 (one writer per element). Each writer is held once, by a set
//! beside the list (the list keeps the order the writers were found in, which the error of P1 names them by); whether
//! two writers clash is first asked of a sweep over their windows sorted by first element, and only a design that
//! clashes pays the pairwise scan that names the first clashing pair.

use std::collections::HashSet;

use crate::plan::NetWriter;

/// One writer of a net, with the elements it writes when the net is an array and the pin is a window of it.
pub(crate) struct WriterEntry {
    /// Who writes.
    pub(crate) writer: NetWriter,
    /// The writer as the error of P1 names it.
    pub(crate) who: String,
    /// `(first, length)` of the elements the writing pin covers; `None` is the whole net.
    pub(crate) elements: Option<(u64, u64)>,
}

impl WriterEntry {
    /// Whether `first` and `second`, writers of an array net of `count` elements (0 for a scalar net), break P1. On an array
    /// net a reaction's statement names its element at run time, so it is never proved to share one with a function's window:
    /// the checker refuses that pair statically (a drive and a commit of one element, or of any element, are `E0221`,
    /// `E0220`) and the engine faults a commit that lands in a function's run (`Analysis::function_writes`); two
    /// functions, or two reactions, collide where their runs overlap.
    pub(crate) fn clash(count: u64, first: &WriterEntry, second: &WriterEntry) -> bool {
        if count == 0 {
            return true;
        }
        let mixed = matches!((first.writer, second.writer), (NetWriter::Function { .. }, NetWriter::Statements { .. }) | (NetWriter::Statements { .. }, NetWriter::Function { .. }));
        !mixed && first.collides(second)
    }

    /// Whether the two writers can write one element: always for a scalar net or a whole pin, and for windows when
    /// their runs overlap.
    pub(crate) fn collides(&self, other: &WriterEntry) -> bool {
        match (self.elements, other.elements) {
            (Some((first, length)), Some((other_first, other_length))) => first < other_first + other_length && other_first < first + length,
            _ => true,
        }
    }

    /// Whether a function writes (otherwise a reaction's statements do).
    fn is_function(&self) -> bool {
        matches!(self.writer, NetWriter::Function { .. })
    }
}

/// The writers of one net, each `(writer, elements)` once, in the order they were found.
#[derive(Default)]
pub(crate) struct NetWriters {
    /// The writers, in the order they were noted.
    entries: Vec<WriterEntry>,
    /// The `(writer, elements)` of each entry: what `note` asks before it keeps one.
    held: HashSet<(NetWriter, Option<(u64, u64)>)>,
}

impl NetWriters {
    /// Keeps `writer` of `elements`, named by `who`, unless it is held already. A writer is a function or a reaction's
    /// statements; the host is no entry.
    pub(crate) fn note(&mut self, writer: NetWriter, who: impl FnOnce() -> String, elements: Option<(u64, u64)>) {
        if self.held.insert((writer, elements)) {
            self.entries.push(WriterEntry { writer, who: who(), elements });
        }
    }

    /// The writers, in the order they were noted.
    pub(crate) fn entries(&self) -> &[WriterEntry] {
        &self.entries
    }

    /// The first two writers of a net of `count` elements that break P1: the first writer, in order, that clashes with
    /// a later one, and the first later one it clashes with; `None` when no two do.
    pub(crate) fn first_clash(&self, count: u64) -> Option<(&WriterEntry, &WriterEntry)> {
        if !self.may_clash(count) {
            return None;
        }
        self.entries.iter().enumerate().find_map(|(index, first)| {
            self.entries[index + 1..].iter().find(|second| first.writer != second.writer && WriterEntry::clash(count, first, second)).map(|second| (first, second))
        })
    }

    /// Whether two writers may break P1: `false` only when no two do. A scalar net, or a group (the functions, or the
    /// statements) that holds a whole pin, clashes when two writers write it; windows clash when two of different
    /// writers overlap. A window of no element is left to the pairwise scan (`true`).
    fn may_clash(&self, count: u64) -> bool {
        if count == 0 {
            return WindowSweep::writers_differ(self.entries.iter());
        }
        let functions = self.entries.iter().filter(|entry| entry.is_function());
        let statements = self.entries.iter().filter(|entry| !entry.is_function());
        WindowSweep::group_may_clash(functions) || WindowSweep::group_may_clash(statements)
    }
}

/// The sweep over the windows of one group of writers, sorted by their first element: the two furthest ends seen so
/// far, of two different writers.
#[derive(Default)]
struct WindowSweep {
    /// The furthest end seen and its writer.
    reach: Option<(u64, NetWriter)>,
    /// The furthest end seen of a writer other than `reach`'s.
    other: Option<u64>,
}

impl WindowSweep {
    /// Whether the entries hold two different writers.
    fn writers_differ<'a>(mut entries: impl Iterator<Item = &'a WriterEntry>) -> bool {
        let Some(first) = entries.next() else { return false };
        entries.any(|entry| entry.writer != first.writer)
    }

    /// Whether two writers of one group (no statement beside a function) may write one element.
    fn group_may_clash<'a>(entries: impl Iterator<Item = &'a WriterEntry> + Clone) -> bool {
        let mut windows = Vec::new();
        for entry in entries.clone() {
            match entry.elements {
                None => return WindowSweep::writers_differ(entries),
                Some((_, 0)) => return true,
                Some((first, length)) => windows.push((first, first + length, entry.writer)),
            }
        }
        windows.sort_unstable_by_key(|&(first, _, _)| first);
        let mut sweep = WindowSweep::default();
        for (first, end, writer) in windows {
            if sweep.overlaps(first, writer) {
                return true;
            }
            sweep.extend(end, writer);
        }
        false
    }

    /// Whether a window seen before, of a writer other than `writer`, runs past `first`: each one seen starts at or
    /// before it, and is no empty window.
    fn overlaps(&self, first: u64, writer: NetWriter) -> bool {
        match self.reach {
            Some((end, held)) if held != writer => end > first,
            Some(_) => self.other.is_some_and(|end| end > first),
            None => false,
        }
    }

    /// Notes a window of `writer` that ends at `end`.
    fn extend(&mut self, end: u64, writer: NetWriter) {
        match self.reach {
            None => self.reach = Some((end, writer)),
            Some((held_end, held)) if held == writer => self.reach = Some((held_end.max(end), held)),
            Some((held_end, _)) if end > held_end => {
                self.other = Some(held_end);
                self.reach = Some((end, writer));
            }
            Some(_) => self.other = Some(self.other.map_or(end, |other| other.max(end))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NetWriters, WriterEntry};
    use crate::plan::NetWriter;

    /// The writers of a net as `find_writers` held them before `NetWriters`: a list searched per writer, and the
    /// pairwise scan for the first clash.
    struct WriterScan {
        /// The writers, each `(writer, elements)` once, in order.
        entries: Vec<WriterEntry>,
    }

    impl WriterScan {
        /// Keeps `writer` of `elements` unless the list holds it.
        fn note(&mut self, writer: NetWriter, elements: Option<(u64, u64)>) {
            if !self.entries.iter().any(|entry| entry.writer == writer && entry.elements == elements) {
                self.entries.push(WriterEntry { writer, who: format!("{}", self.entries.len()), elements });
            }
        }

        /// The positions of the first clashing pair, as the scan found it.
        fn first_clash(&self, count: u64) -> Option<(usize, usize)> {
            self.entries.iter().enumerate().find_map(|(a, first)| {
                self.entries[a + 1..].iter().position(|second| first.writer != second.writer && WriterEntry::clash(count, first, second)).map(|b| (a, a + 1 + b))
            })
        }
    }

    /// A deterministic sequence of small numbers (a linear congruential generator).
    struct Draws {
        /// The state.
        state: u64,
    }

    impl Draws {
        /// The next number below `bound`.
        fn below(&mut self, bound: u64) -> u64 {
            self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.state >> 33) % bound
        }

        /// A writer: one of two functions of two instances, or the statements of two instances.
        fn writer(&mut self) -> NetWriter {
            match self.below(4) {
                0 => NetWriter::Function { instance: 0, function_index: 0 },
                1 => NetWriter::Function { instance: 1, function_index: 0 },
                2 => NetWriter::Statements { instance: 0 },
                _ => NetWriter::Statements { instance: 1 },
            }
        }

        /// The elements of a pin: the whole net, or a window of up to three elements (an empty one too) of the first ten.
        fn elements(&mut self) -> Option<(u64, u64)> {
            if self.below(6) == 0 { None } else { Some((self.below(10), self.below(4))) }
        }
    }

    /// The position of `entry` in `writers`.
    struct Position;

    impl Position {
        /// Where `entry` sits among the entries of `writers`.
        fn of(writers: &NetWriters, entry: &WriterEntry) -> usize {
            writers.entries().iter().position(|held| std::ptr::eq(held, entry)).unwrap_or(usize::MAX)
        }
    }

    #[test]
    fn the_writers_and_their_first_clash_are_what_the_scan_finds() {
        let mut draws = Draws { state: 7 };
        let mut clashes = 0;
        for case in 0..20_000 {
            let count = if case % 5 == 0 { 0 } else { 12 };
            let (mut writers, mut scan) = (NetWriters::default(), WriterScan { entries: Vec::new() });
            for _ in 0..draws.below(7) {
                let (writer, elements) = (draws.writer(), draws.elements());
                writers.note(writer, || String::new(), elements);
                scan.note(writer, elements);
            }
            let held: Vec<_> = writers.entries().iter().map(|entry| (entry.writer, entry.elements)).collect();
            let scanned: Vec<_> = scan.entries.iter().map(|entry| (entry.writer, entry.elements)).collect();
            assert_eq!(held, scanned, "case {case}");
            let found = writers.first_clash(count).map(|(first, second)| (Position::of(&writers, first), Position::of(&writers, second)));
            assert_eq!(found, scan.first_clash(count), "case {case}: {held:?} of {count} elements");
            clashes += usize::from(found.is_some());
        }
        assert!(clashes > 1_000 && clashes < 19_000, "the cases hold clashes and designs without one: {clashes}");
    }

    #[test]
    fn a_hundred_thousand_element_writers_of_one_array_net_clash_only_where_two_share_an_element() {
        let mut writers = NetWriters::default();
        for element in 0..100_000u32 {
            writers.note(NetWriter::Function { instance: element, function_index: 0 }, || format!("t{element}.q"), Some((u64::from(element), 1)));
        }
        writers.note(NetWriter::Function { instance: 0, function_index: 0 }, || "again".to_string(), Some((0, 1)));
        assert_eq!(writers.entries().len(), 100_000);
        assert!(writers.first_clash(100_000).is_none());
        writers.note(NetWriter::Function { instance: 7, function_index: 1 }, || "t7.other".to_string(), Some((0, 1)));
        let (first, second) = writers.first_clash(100_000).expect("the last writer shares element 0");
        assert_eq!((first.who.as_str(), second.who.as_str()), ("t0.q", "t7.other"));
    }
}
