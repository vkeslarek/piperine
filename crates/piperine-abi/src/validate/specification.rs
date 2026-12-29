//! The validator of the specification (ABI §10): rules V1 to V7 and V9 over a [`RawShape`], each rule one pass
//! over every entry, the passes in the order of the rules, so that no list is walked before it is known to be
//! readable and no constant is interpreted before it is known. V8, the access table, is the pass of `access.rs`, which
//! runs between V7 and V9.

use std::collections::HashSet;

use super::access::AccessCheck;
use super::aspect_facts::{AspectBytes, AspectFacts};
use super::entries::{AspectUse, Entry};
use super::{ValidationRefusal, Rule};
use crate::raw::{
    RawLinkage, RawShape, NO_LEAST_DELAY, SESSION_DEFAULT, ShapeField, ShapeLayout, WHOLE_ARRAY, GROUND, commit_site_flag, discrete_pin_flag, function_flag,
    delay_interpolation, leaf, linkage_flag, linkage_kind, reaction_flag, small_signal_source_kind, term_operator,
};

/// The validator: checks one shape against every rule of ABI §10 that needs no net.
#[derive(Debug)]
pub struct Validator<'s> {
    /// The shape every pass reads.
    pub(super) shape: &'s RawShape<'s>,
}

impl<'s> Validator<'s> {
    /// Checks `shape` against V1 to V9 in order; the first rule broken is the refusal.
    pub fn check(shape: &'s RawShape<'s>) -> Result<(), ValidationRefusal> {
        let validator = Validator { shape };
        validator.short_descriptor()?;
        validator.unreadable_lists()?;
        validator.undefined_constants()?;
        validator.indices_out_of_range()?;
        validator.fields_that_must_be_zero()?;
        validator.linkage_not_allowed()?;
        validator.linkage_repeated()?;
        validator.values_not_as_required()?;
        AccessCheck::over(shape).run()?;
        validator.limit_correction_check()
    }

    /// Every entry of the shape, in table order.
    pub(super) fn entries(&self) -> Vec<Entry<'s>> {
        Entry::all(self.shape)
    }

    /// The refusal of a list of the shape itself.
    fn refuse_list(rule: Rule, list: &'static str, detail: String) -> ValidationRefusal {
        ValidationRefusal { rule, table: "shape", name: list.to_string(), origin: String::new(), detail }
    }

    /// The number of elements of a discrete pin: none for a single value.
    pub(super) fn element_count(pin: &crate::raw::RawDiscretePin<'_>) -> Option<u64> {
        (pin.present & 2 != 0).then_some(pin.element_count)
    }

    // ─── V1 ────────────────────────────────────────────────────────────────

    /// Before V1's lists: a descriptor whose `size` is under the one read here has no tables to walk, so it is
    /// refused as unreadable.
    fn short_descriptor(&self) -> Result<(), ValidationRefusal> {
        let read = size_of::<RawShape<'_>>();
        if (self.shape.size as usize) < read {
            return Err(Self::refuse_list(Rule::UnreadableList, "size", format!("the shape's size {} is under the {read} bytes this reader knows", self.shape.size)));
        }
        Ok(())
    }

    /// V1: every list of the shape can be read.
    fn unreadable_lists(&self) -> Result<(), ValidationRefusal> {
        let shape = self.shape;
        let tables = [
            ("continuous_pins", shape.continuous_pins.is_readable()),
            ("discrete_pins", shape.discrete_pins.is_readable()),
            ("event_pins", shape.event_pins.is_readable()),
            ("terms", shape.terms.is_readable()),
            ("limits", shape.limits.is_readable()),
            ("small_signal_sources", shape.small_signal_sources.is_readable()),
            ("crossings", shape.crossings.is_readable()),
            ("operating_point_variables", shape.operating_point_variables.is_readable()),
            ("traces", shape.traces.is_readable()),
            ("functions", shape.functions.is_readable()),
            ("reactions", shape.reactions.is_readable()),
        ];
        if let Some((name, _)) = tables.iter().find(|(_, readable)| !readable) {
            return Err(Self::refuse_list(Rule::UnreadableList, name, "its stride or pointer does not fit its element".into()));
        }
        for entry in self.entries() {
            if let Some(list) = entry.unreadable_list() {
                return Err(entry.refuse(Rule::UnreadableList, format!("the list `{list}` has a stride or pointer that does not fit its element")));
            }
        }
        Ok(())
    }

    // ─── V2 ────────────────────────────────────────────────────────────────

    /// V2: every constant is in its group, every flag and presence bit is defined.
    fn undefined_constants(&self) -> Result<(), ValidationRefusal> {
        for entry in self.entries() {
            if let Some(detail) = self.undefined_in(&entry) {
                return Err(entry.refuse(Rule::UnrecognizedConstant, detail));
            }
        }
        Ok(())
    }

    /// The first constant of `entry` that is not defined.
    fn undefined_in(&self, entry: &Entry<'s>) -> Option<String> {
        let own = match entry {
            Entry::Continuous(pin) => Self::unknown_bits("present", pin.present, 0b111),
            Entry::Discrete(pin) => Self::unknown_bits("present", pin.present, 0b11)
                .or_else(|| Self::unknown_bits("flags", pin.flags, Self::all_discrete_pin_flags())),
            Entry::Term(term) => Self::unknown_value("operator", term.operator, term_operator::DIRECT, term_operator::LAST_ACCEPTED)
                .or_else(|| Self::unknown_value("interpolation", term.interpolation, delay_interpolation::LINEAR, delay_interpolation::MIXED)),
            Entry::Source(source) => Self::unknown_value(
                "small_signal_source_kind",
                source.small_signal_source_kind,
                small_signal_source_kind::NOISE,
                small_signal_source_kind::STIMULUS,
            ),
            Entry::Function(function) => Self::unknown_bits("flags", function.flags, function_flag::OWNS_LIMIT_CORRECTION),
            Entry::Reaction(reaction) => self.unknown_reaction_constant(reaction),
            _ => None,
        };
        own.or_else(|| entry.linkage().and_then(Self::unknown_linkage))
            .or_else(|| entry.layout().and_then(Self::unknown_leaf))
            .or_else(|| Self::unknown_aspect(entry))
    }

    /// The bits of every defined `discrete_pin_flag`.
    fn all_discrete_pin_flags() -> u32 {
        discrete_pin_flag::UNTRACKED
            | discrete_pin_flag::RECORD_STREAM
            | discrete_pin_flag::RELAXED_LOOP_ALLOWED
            | discrete_pin_flag::STRUCTURAL
            | discrete_pin_flag::WHERE_CONDITION
    }

    /// An undefined flag of a reaction or of one of its commit sites.
    fn unknown_reaction_constant(&self, reaction: &crate::raw::RawReaction<'_>) -> Option<String> {
        Self::unknown_bits("flags", reaction.flags, reaction_flag::IRREVERSIBLE).or_else(|| {
            reaction
                .commit_sites
                .iter()
                .enumerate()
                .find_map(|(at, site)| Self::unknown_bits(&format!("commit site {at} flags"), site.flags, commit_site_flag::REPLACES_PENDING))
        })
    }

    /// An undefined kind or flag of a linkage.
    fn unknown_linkage(linkage: &RawLinkage) -> Option<String> {
        Self::unknown_value("linkage_kind", linkage.linkage_kind, linkage_kind::PRIVATE, linkage_kind::ANALYSIS_DC_SWEEP)
            .or_else(|| Self::unknown_bits("linkage flags", linkage.flags, linkage_flag::OPTIONAL))
    }

    /// An undefined leaf in the fields of a layout.
    fn unknown_leaf(layout: &ShapeLayout<'_>) -> Option<String> {
        layout.fields.iter().find(|field| ShapeField::leaf_size(field.leaf).is_none()).map(|field| format!("leaf {} of field {}", field.leaf, field.name.as_str()))
    }

    /// An undefined aspect among the reads, writes and commit targets of `entry`.
    fn unknown_aspect(entry: &Entry<'s>) -> Option<String> {
        entry.uses().iter().find(|used| !AspectFacts::is_defined(used.aspect)).map(|used| format!("{} names aspect {}", used.what, used.aspect))
    }

    /// `what` when `value` is outside `first..=last`.
    fn unknown_value(what: &str, value: u32, first: u32, last: u32) -> Option<String> {
        (!(first..=last).contains(&value)).then(|| format!("{what} {value}"))
    }

    /// `what` when `value` sets a bit outside `defined`.
    fn unknown_bits(what: &str, value: u32, defined: u32) -> Option<String> {
        (value & !defined != 0).then(|| format!("{what} {value:#x} sets a bit that is not defined"))
    }

    // ─── V3 ────────────────────────────────────────────────────────────────

    /// V3: every index is inside what it indexes.
    fn indices_out_of_range(&self) -> Result<(), ValidationRefusal> {
        for entry in self.entries() {
            if let Some(detail) = self.out_of_range_in(&entry) {
                return Err(entry.refuse(Rule::IndexOutOfRange, detail));
            }
        }
        Ok(())
    }

    /// The first index of `entry` that is past its end.
    fn out_of_range_in(&self, entry: &Entry<'s>) -> Option<String> {
        let own = match entry {
            Entry::Term(term) => self.term_index_out_of_range(term),
            Entry::Crossing(crossing) => Self::beyond("event_pin", crossing.event_pin, self.shape.event_pins.len())
                .or_else(|| self.tolerance_out_of_range("time_tolerance", crossing.time_tolerance))
                .or_else(|| self.tolerance_out_of_range("value_tolerance", crossing.value_tolerance)),
            Entry::Function(function) => self.partial_out_of_range(function),
            Entry::Reaction(reaction) => self.reaction_out_of_range(reaction),
            _ => None,
        };
        own.or_else(|| entry.layout().and_then(Self::field_out_of_range)).or_else(|| self.use_out_of_range(entry))
    }

    /// `what` when `index` is not below `length`.
    fn beyond(what: &str, index: u32, length: usize) -> Option<String> {
        (index as usize >= length).then(|| format!("{what} {index} of {length}"))
    }

    /// A pin index of `GROUND` or into `continuous_pins`.
    fn continuous_or_ground(&self, what: &str, index: u32) -> Option<String> {
        if index == GROUND { None } else { Self::beyond(what, index, self.shape.continuous_pins.len()) }
    }

    /// A tolerance or bound index of `SESSION_DEFAULT` or into `discrete_pins`.
    fn tolerance_out_of_range(&self, what: &str, index: u32) -> Option<String> {
        if index == SESSION_DEFAULT { None } else { Self::beyond(what, index, self.shape.discrete_pins.len()) }
    }

    /// An index of a term that is past its table. The two bound indices are checked whatever the operator.
    fn term_index_out_of_range(&self, term: &crate::raw::RawTerm<'_>) -> Option<String> {
        self.continuous_or_ground("positive", term.positive)
            .or_else(|| self.continuous_or_ground("negative", term.negative))
            .or_else(|| self.tolerance_out_of_range("state_tolerance", term.state_tolerance))
            .or_else(|| self.tolerance_out_of_range("maximum_delay", term.maximum_delay))
            .or_else(|| self.tolerance_out_of_range("compaction_relative_tolerance", term.compaction_relative_tolerance))
            .or_else(|| self.tolerance_out_of_range("compaction_absolute_tolerance", term.compaction_absolute_tolerance))
    }

    /// A partial of `function` whose write or read is not one of the function's.
    fn partial_out_of_range(&self, function: &crate::raw::RawFunction<'_>) -> Option<String> {
        function.partials.iter().enumerate().find_map(|(at, partial)| {
            Self::beyond(&format!("partial {at} write"), partial.write, function.writes.len())
                .or_else(|| Self::beyond(&format!("partial {at} read"), partial.read, function.reads.len()))
        })
    }

    /// A triggering event of `reaction` that is not an event pin, or a commit site range outside its target.
    fn reaction_out_of_range(&self, reaction: &crate::raw::RawReaction<'_>) -> Option<String> {
        let events = reaction.triggering_events.iter().enumerate().find_map(|(at, event)| Self::beyond(&format!("triggering event {at}"), *event, self.shape.event_pins.len()));
        events.or_else(|| self.site_range_out_of_range(reaction)).or_else(|| self.least_delay_out_of_range(reaction))
    }

    /// A commit site whose least delay is neither `NO_LEAST_DELAY` nor a discrete pin.
    fn least_delay_out_of_range(&self, reaction: &crate::raw::RawReaction<'_>) -> Option<String> {
        let pins = self.shape.discrete_pins.len();
        reaction.commit_sites.iter().enumerate().find_map(|(at, site)| {
            if site.minimum_delay == NO_LEAST_DELAY { None } else { Self::beyond(&format!("commit site {at} minimum_delay"), site.minimum_delay, pins) }
        })
    }

    /// A commit site whose byte range is not inside the bytes of its target.
    fn site_range_out_of_range(&self, reaction: &crate::raw::RawReaction<'_>) -> Option<String> {
        reaction.commit_sites.iter().enumerate().find_map(|(at, site)| {
            let bytes = self.target_bytes(site.target.aspect, site.target.index)?;
            let end = u64::from(site.offset) + u64::from(site.length);
            (end > bytes).then(|| format!("commit site {at} range {}..{end} of the {bytes} bytes of its target", site.offset))
        })
    }

    /// The number of bytes of a commit target; none when the target is not one that the rule can measure.
    fn target_bytes(&self, aspect: u32, index: u32) -> Option<u64> {
        match aspect {
            crate::raw::aspect::DISCRETE_PIN_VALUE => self.shape.discrete_pins.get(index as usize).map(|pin| u64::from(pin.layout.size)),
            crate::raw::aspect::EVENT_PIN_FIRED => ((index as usize) < self.shape.event_pins.len()).then_some(0),
            _ => None,
        }
    }

    /// A field of `layout` whose bytes run past the layout's size, or a text index that is not one value (§1.7).
    fn field_out_of_range(layout: &ShapeLayout<'_>) -> Option<String> {
        layout.fields.iter().find_map(|field| {
            if field.leaf == leaf::TEXT_INDEX && field.count != 1 {
                return Some(format!("field {} is a text index of count {}, not 1", field.name.as_str(), field.count));
            }
            let end = u64::from(field.offset) + ShapeField::leaf_size(field.leaf)? as u64 * u64::from(field.count);
            (end > u64::from(layout.size)).then(|| format!("field {} ends at byte {end} of {}", field.name.as_str(), layout.size))
        })
    }

    /// The first use of `entry` whose index or element is out of range.
    fn use_out_of_range(&self, entry: &Entry<'s>) -> Option<String> {
        entry.uses().iter().find_map(|used| self.index_of_use_out_of_range(used).or_else(|| self.element_of_use_out_of_range(used)))
    }

    /// The index of a use that is past the table its aspect names; an aspect with no table is V4's.
    fn index_of_use_out_of_range(&self, used: &AspectUse) -> Option<String> {
        let table = AspectFacts::table(used.aspect)?;
        Self::beyond(&format!("{} index", used.what), used.index, table.length(self.shape))
    }

    /// The element of a use of a discrete pin that is not one of its elements; `WHOLE_ARRAY` on a single value counts.
    fn element_of_use_out_of_range(&self, used: &AspectUse) -> Option<String> {
        if !AspectFacts::takes_element(used.aspect) {
            return None;
        }
        let pin = self.shape.discrete_pins.get(used.index as usize)?;
        let in_range = match (used.element, Self::element_count(pin)) {
            (0, _) => true,
            (WHOLE_ARRAY, count) => count.is_some(),
            (element, count) => count.is_some_and(|count| element < count),
        };
        (!in_range).then(|| format!("{} element {} of pin {}", used.what, used.element, pin.name.as_str()))
    }

    // ─── V4 ────────────────────────────────────────────────────────────────

    /// V4: everything the listings say MUST be zero is zero.
    fn fields_that_must_be_zero(&self) -> Result<(), ValidationRefusal> {
        for entry in self.entries() {
            if let Some(detail) = Self::set_where_zero_is_required(&entry) {
                return Err(entry.refuse(Rule::NotApplicable, detail));
            }
        }
        Ok(())
    }

    /// The first field of `entry` that is set where it must be zero.
    fn set_where_zero_is_required(entry: &Entry<'s>) -> Option<String> {
        let own = match entry {
            Entry::Continuous(pin) => Self::absent_continuous_field_set(pin),
            Entry::Discrete(pin) => Self::absent_discrete_field_set(pin),
            _ => None,
        };
        own.or_else(|| entry.linkage().and_then(Self::position_without_port)).or_else(|| Self::use_where_zero_is_required(entry))
    }

    /// An optional field of a continuous pin whose presence bit is clear and which is not zero.
    fn absent_continuous_field_set(pin: &crate::raw::RawContinuousPin<'_>) -> Option<String> {
        let fields = [
            (0, "hold_potential", pin.hold_potential),
            (1, "potential_tolerance", pin.potential_tolerance),
            (2, "flow_tolerance", pin.flow_tolerance),
        ];
        fields.iter().find(|(bit, _, value)| pin.present & (1 << bit) == 0 && value.to_bits() != 0).map(|(_, name, _)| format!("{name} is set and its presence bit is clear"))
    }

    /// An optional field of a discrete pin whose presence bit is clear and which is not zero.
    fn absent_discrete_field_set(pin: &crate::raw::RawDiscretePin<'_>) -> Option<String> {
        if pin.present & 1 == 0 && !pin.initial_value.is_empty() {
            return Some("initial_value is set and its presence bit is clear".into());
        }
        (pin.present & 2 == 0 && pin.element_count != 0).then(|| "element_count is set and its presence bit is clear".into())
    }

    /// A `port_position` on a linkage that is not `PORT`.
    fn position_without_port(linkage: &RawLinkage) -> Option<String> {
        (linkage.linkage_kind != linkage_kind::PORT && linkage.port_position != 0).then(|| format!("port_position {} on a linkage that is not PORT", linkage.port_position))
    }

    /// A use that gives an element to an aspect that takes none, or an index to an aspect with no table.
    fn use_where_zero_is_required(entry: &Entry<'s>) -> Option<String> {
        entry.uses().iter().find_map(|used| {
            if used.element == WHOLE_ARRAY && used.aspect == crate::raw::aspect::DISCRETE_PIN_CHANGED {
                return Some(format!("{} asks for `WHOLE_ARRAY` of a discrete pin's change, which the view of its value answers", used.what));
            }
            if used.element != 0 && !AspectFacts::takes_element(used.aspect) {
                return Some(format!("{} gives an element to an aspect of no discrete pin", used.what));
            }
            (used.index != 0 && AspectFacts::table(used.aspect).is_none()).then(|| format!("{} gives an index to an aspect that names no table", used.what))
        })
    }

    // ─── V5 ────────────────────────────────────────────────────────────────

    /// V5: every linkage kind is used only in the tables that ABI §5 gives it.
    fn linkage_not_allowed(&self) -> Result<(), ValidationRefusal> {
        for entry in self.entries() {
            let Some(linkage) = entry.linkage() else { continue };
            if !Self::allowed_in(&entry, linkage.linkage_kind) {
                return Err(entry.refuse(Rule::LinkageNotAllowed, format!("linkage kind {} is not allowed in {}", linkage.linkage_kind, entry.table())));
            }
        }
        Ok(())
    }

    /// Whether the table of `entry` may hold a pin of linkage `kind`.
    fn allowed_in(entry: &Entry<'s>, kind: u32) -> bool {
        let anywhere = matches!(kind, linkage_kind::PRIVATE | linkage_kind::PORT);
        match entry {
            Entry::Discrete(_) => !matches!(kind, linkage_kind::START | linkage_kind::SETTLE),
            Entry::Event(_) => anywhere || matches!(kind, linkage_kind::START | linkage_kind::SETTLE),
            _ => anywhere,
        }
    }

    // ─── V6 ────────────────────────────────────────────────────────────────

    /// V6: the ports are numbered from 0, each once, and no two parameters share a name.
    fn linkage_repeated(&self) -> Result<(), ValidationRefusal> {
        self.port_positions_repeated()?;
        self.parameter_names_repeated()
    }

    /// The pins of every table whose linkage is `kind`, in table order.
    fn pins_linked(&self, kind: u32) -> Vec<(Entry<'s>, u32)> {
        let pins = self.entries().into_iter().filter(|entry| matches!(entry, Entry::Continuous(_) | Entry::Discrete(_) | Entry::Event(_)));
        pins.filter_map(|entry| entry.linkage().filter(|linkage| linkage.linkage_kind == kind).map(|linkage| (entry, linkage.port_position))).collect()
    }

    /// The positions of the ports are exactly 0 to one less than their number.
    fn port_positions_repeated(&self) -> Result<(), ValidationRefusal> {
        let ports = self.pins_linked(linkage_kind::PORT);
        let mut seen = vec![false; ports.len()];
        for (entry, position) in &ports {
            let slot = seen.get_mut(*position as usize);
            match slot {
                Some(taken) if !*taken => *taken = true,
                _ => return Err(entry.refuse(Rule::LinkageRepeated, format!("port position {position} is out of the 0 to {} or is repeated", ports.len().saturating_sub(1)))),
            }
        }
        Ok(())
    }

    /// No two parameters have the same name.
    fn parameter_names_repeated(&self) -> Result<(), ValidationRefusal> {
        let mut names = HashSet::new();
        for (entry, _) in self.pins_linked(linkage_kind::PARAMETER) {
            if !names.insert(entry.name()) {
                return Err(entry.refuse(Rule::LinkageRepeated, "another parameter has this name".into()));
            }
        }
        Ok(())
    }

    // ─── V7 ────────────────────────────────────────────────────────────────

    /// V7: bytes have the form their use requires.
    fn values_not_as_required(&self) -> Result<(), ValidationRefusal> {
        for entry in self.entries() {
            if let Some(detail) = self.value_not_as_required_in(&entry) {
                return Err(entry.refuse(Rule::ValueNotAsRequired, detail));
            }
        }
        Ok(())
    }

    /// The first value of `entry` that does not have the form its use requires.
    fn value_not_as_required_in(&self, entry: &Entry<'s>) -> Option<String> {
        match entry {
            Entry::Discrete(pin) => Self::discrete_pin_value_wrong(pin),
            Entry::Term(term) => self
                .bound_not_real("state_tolerance", term.state_tolerance)
                .or_else(|| self.bound_not_real("maximum_delay", term.maximum_delay))
                .or_else(|| self.bound_not_real("compaction_relative_tolerance", term.compaction_relative_tolerance))
                .or_else(|| self.bound_not_real("compaction_absolute_tolerance", term.compaction_absolute_tolerance)),
            Entry::Crossing(crossing) => self.bound_not_real("time_tolerance", crossing.time_tolerance).or_else(|| self.bound_not_real("value_tolerance", crossing.value_tolerance)),
            Entry::Function(function) => self.partial_not_real(function),
            Entry::Reaction(reaction) => reaction.commit_sites.iter().enumerate().find_map(|(at, site)| self.bound_not_real(&format!("commit site {at} minimum_delay"), site.minimum_delay)),
            _ => None,
        }
    }

    /// Whether `layout` has a field of `leaf` at byte 0.
    fn leaf_at_start(layout: &ShapeLayout<'_>, leaf: u32) -> bool {
        layout.fields.iter().any(|field| field.leaf == leaf && field.offset == 0 && field.count >= 1)
    }

    /// A tolerance or bound that names a discrete pin without a real at byte 0.
    fn bound_not_real(&self, what: &str, index: u32) -> Option<String> {
        let pin = self.shape.discrete_pins.get(index as usize)?;
        (!Self::leaf_at_start(&pin.layout, leaf::F64)).then(|| format!("{what} names pin {}, which holds no real at byte 0", pin.name.as_str()))
    }

    /// A where condition without a boolean at byte 0, an initial value of the wrong length, or an element count of 0.
    fn discrete_pin_value_wrong(pin: &crate::raw::RawDiscretePin<'_>) -> Option<String> {
        if pin.flags & discrete_pin_flag::WHERE_CONDITION != 0 && !Self::leaf_at_start(&pin.layout, leaf::BOOL) {
            return Some("a where condition holds no boolean at byte 0".into());
        }
        let Some(count) = Self::element_count(pin) else {
            return Self::initial_value_of_one_element_wrong(pin);
        };
        if count == 0 {
            return Some("element_count is 0".into());
        }
        Self::initial_value_length_wrong(pin, count)
    }

    /// An initial value of a single-valued pin that is not its layout long.
    fn initial_value_of_one_element_wrong(pin: &crate::raw::RawDiscretePin<'_>) -> Option<String> {
        let length = pin.initial_value.len();
        (pin.present & 1 != 0 && length != pin.layout.size as usize).then(|| format!("initial_value of {length} bytes is not one element of {} bytes", pin.layout.size))
    }

    /// An initial value of an array that is neither one element nor every element long.
    fn initial_value_length_wrong(pin: &crate::raw::RawDiscretePin<'_>, count: u64) -> Option<String> {
        let length = pin.initial_value.len() as u128;
        let element = u128::from(pin.layout.size);
        let absent = pin.present & 1 == 0;
        (!absent && length != element && length != element * u128::from(count)).then(|| format!("initial_value of {length} bytes is neither one element nor {count} elements"))
    }

    /// A partial of `function` whose write or read byte is not the start of a real.
    fn partial_not_real(&self, function: &crate::raw::RawFunction<'_>) -> Option<String> {
        function.partials.iter().enumerate().find_map(|(at, partial)| {
            let write = function.writes.get(partial.write as usize)?;
            let read = function.reads.get(partial.read as usize)?;
            let written = AspectFacts::bytes(self.shape, write.aspect, write.index, false);
            let read_bytes = AspectFacts::bytes(self.shape, read.aspect, read.index, read.element == WHOLE_ARRAY);
            Self::byte_not_real(at, "write", written, partial.write_offset).or_else(|| Self::byte_not_real(at, "read", read_bytes, partial.read_offset))
        })
    }

    /// `side` of partial `at` at `offset` of `bytes`, when no real starts there.
    fn byte_not_real(at: usize, side: &str, bytes: AspectBytes<'_>, offset: u32) -> Option<String> {
        (!bytes.real_at(offset)).then(|| format!("partial {at} {side} byte {offset} is not the start of a real"))
    }

    // ─── V9 ────────────────────────────────────────────────────────────────

    /// V9: a function that writes a limit and a term owns the correction.
    fn limit_correction_check(&self) -> Result<(), ValidationRefusal> {
        for entry in self.entries() {
            let Entry::Function(function) = entry else { continue };
            if let Some(detail) = Self::limit_correction_wrong(function) {
                return Err(entry.refuse(Rule::LimitCorrection, detail));
            }
        }
        Ok(())
    }

    /// The way `function` breaks V9, if it does.
    fn limit_correction_wrong(function: &crate::raw::RawFunction<'_>) -> Option<String> {
        use crate::raw::aspect;
        let limits: Vec<u32> = function.writes.iter().filter(|write| matches!(write.aspect, aspect::LIMIT_VALUE | aspect::LIMIT_PROPOSED)).map(|write| write.index).collect();
        let writes_term = function.writes.iter().any(|write| matches!(write.aspect, aspect::TERM_VALUE | aspect::TERM_DELAY));
        if limits.is_empty() || !writes_term {
            return None;
        }
        if function.flags & function_flag::OWNS_LIMIT_CORRECTION == 0 {
            return Some("writes a limit and a term without OWNS_LIMIT_CORRECTION".into());
        }
        let against = function.partials.iter().any(|partial| {
            function.reads.get(partial.read as usize).is_some_and(|read| AspectFacts::is_of_limit(read.aspect) && limits.contains(&read.index))
        });
        against.then(|| "OWNS_LIMIT_CORRECTION with a partial against the limit it writes".into())
    }
}
