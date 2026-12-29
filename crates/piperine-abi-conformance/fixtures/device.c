/*
 * A device library in C, written from `docs/abi/` alone: the type `comparing_resistor`, a resistor between the ports `p` and `n` whose third port says
 * whether its voltage is over a threshold. It holds an analog function with a term and three partials, one with two crossings, a digital function that
 * computes a where condition, and a reaction that commits to a discrete port.
 *
 * Built with no switch it keeps the ABI. Each switch breaks one section and no other:
 *
 *   BREAK_SYMBOL     2.1    the library exports another symbol than `piperine_abi_1`
 *   BREAK_SIZE       11.3   `Library.size` stops before the device types
 *   BREAK_MINOR      11.3   `Library.minor` is one no loader knows
 *   BREAK_REVISION   11.5   the library is built against the commit site of an older revision and names none
 *   BREAK_CONSTANT   2.2    the default shape breaks rule V2 of section 10: the term's `interpolation` is left at 0, which no enumeration has
 *   BREAK_ENTRY      2.3    `react` is null
 *   BREAK_SHAPE      3.2    `destroy` spoils the shape every instance has, the living ones too
 *   BREAK_PARAMETER  3.3    the shape `create` returns has no parameter `threshold`: its pin is a private one
 *   BREAK_CREATE     8.2    `create` answers OK with a null instance
 *   BREAK_VALUES     8.2    `create` keeps a pointer into the values it was given, and `current` reads the conductance there
 *   BREAK_MESSAGE    8.1.4  the text `current` leaves with a FAULT is not UTF-8
 *   BREAK_LENGTH     8.1.4  the `length` `current` leaves with a FAULT is 249, one more than `text` holds
 *   BREAK_SUCCESS    8.1.4  `current` leaves a message with OK
 *   BREAK_CREATED    8.1.4  `create` leaves a message with OK
 *   BREAK_PURITY     8.4    `current` uses the voltage the last call of `margins` left in the instance
 *   BREAK_PARTIAL    8.4    the partial of the current against `n` has the wrong sign
 *   BREAK_BUFFER     8.1.3  `current` changes the byte after its write buffer
 *   BREAK_COMMIT     8.5    the reaction commits one byte past the range of its site
 *
 * and one ends the process, for the host that must say where:
 *
 *   BREAK_PROCESS    8.1.1  `current` calls `abort`
 *
 * One more switch breaks nothing and leaves nothing to check, for the host that must not call that a pass:
 *
 *   NO_DEVICE_TYPE          the library lists no device type
 */

#include <math.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* 1.6: the primitive views. `List` is one struct for every element type: its pointer has none. */

struct Str { const char *pointer; size_t length; };
struct Bytes { const void *pointer; size_t length; };
struct List { const void *pointer; size_t length; size_t stride; };
struct Field { struct Str name; uint32_t leaf, offset, count; };
struct Layout { uint32_t size, alignment; struct List fields; };

/* 2: the library and the device type. */

struct Instance;
struct DeviceType;
struct FunctionFrame;
struct ReactionFrame;
struct ParameterValue { uint32_t discrete_pin; struct Bytes bytes; };
struct Created { uint32_t status; struct Instance *instance; const struct Shape *shape; };
struct FailureMessage { uint32_t code, length; char text[248]; };

typedef struct Created CreateFunction(const struct DeviceType *, struct List, struct FailureMessage *);
typedef void DestroyFunction(struct Instance *);
typedef uint32_t EvaluateFunction(struct Instance *, uint32_t, const struct FunctionFrame *);
typedef uint32_t ReactFunction(struct Instance *, uint32_t, const struct ReactionFrame *);

struct DeviceType {
    struct Str name;
    const struct Shape *default_shape;
    const void *data;
    CreateFunction *create;
    DestroyFunction *destroy;
    EvaluateFunction *evaluate;
    ReactFunction *react;
};
struct Library { uint32_t size, minor; struct Str name, build; struct List device_types; };

/* 3: the shape. */

struct Shape {
    uint32_t size;
    struct List continuous_pins, discrete_pins, event_pins;
    struct List terms, limits, small_signal_sources, crossings, operating_point_variables, traces;
    struct List functions, reactions;
};

/* 4 and 5: the pins and their linkage. */

struct Linkage { uint32_t linkage_kind, port_position, flags; };
struct ContinuousPin {
    struct Str name, origin, unit;
    struct Linkage linkage;
    uint32_t present;
    double hold_potential, potential_tolerance, flow_tolerance;
};
struct DiscretePin {
    struct Str name, origin, unit;
    struct Layout layout;
    struct Linkage linkage;
    uint32_t present, flags;
    struct Bytes initial_value;
    uint64_t element_count;
};
struct EventPin { struct Str name, origin; struct Linkage linkage; };

/* 6: the analog tables. The four this device leaves empty are here for their sizes, which their lists give as strides. */

struct Term {
    struct Str name, origin;
    uint32_t operator, positive, negative, state_tolerance, maximum_delay;
    uint32_t compaction_relative_tolerance, compaction_absolute_tolerance, interpolation;
};
struct Limit { struct Str name, origin; };
struct SmallSignalSource { struct Str name, origin; uint32_t small_signal_source_kind; };
struct Crossing { struct Str name, origin; uint32_t event_pin, time_tolerance, value_tolerance; };
struct OperatingPointVariable { struct Str name, origin; struct Layout layout; };
struct Trace { struct Str name, origin; struct Layout layout; };

/* 7: code. */

struct Read { uint32_t aspect, index; uint64_t element; };
struct Write { uint32_t aspect, index; };
struct Partial { uint32_t write, write_offset, read, read_offset; };
struct Function { struct Str name, origin; uint32_t flags; struct List reads, writes, partials; };
#ifdef BREAK_REVISION
/* The header before revision 4: the least delay was seconds, at byte 24 of an element of 32. */
struct CommitSite { struct Write target; uint32_t offset, length, flags; double minimum_delay; };
#define BUILD "a C compiler"
#define PROMISES_NOTHING 0.0
#else
struct CommitSite { struct Write target; uint32_t offset, length, flags, minimum_delay; };
#define BUILD "piperine-abi r5"
#define PROMISES_NOTHING NO_LEAST_DELAY
#endif
struct Reaction { struct Str name, origin; uint32_t flags; struct List triggering_events, reads, commit_sites; };

/* 8: the frames. */

typedef uint32_t CommitFunction(void *, uint32_t, uint64_t, uint32_t, uint32_t, const uint8_t *, double);
struct CommitQueue { uint32_t size; CommitFunction *commit; };
struct FunctionFrame {
    uint32_t size;
    const uint8_t *const *reads;
    uint8_t *const *writes;
    const uint8_t *wanted;
    double *partials;
    struct FailureMessage *message;
};
struct ReactionFrame {
    uint32_t size;
    const uint8_t *const *reads;
    const struct CommitQueue *commit_queue;
    void *commit_queue_context;
    struct FailureMessage *message;
};

/* The sizes and offsets the text gives, held at compile time: the last field of each struct and the ones padding could move. */

#define SIZE(type, size) _Static_assert(sizeof(struct type) == (size), "the size of " #type)
#define OFFSET(type, field, offset) _Static_assert(offsetof(struct type, field) == (offset), "the offset of " #type "." #field)

SIZE(Str, 16);
SIZE(Bytes, 16);
SIZE(List, 24);
OFFSET(List, stride, 16);
SIZE(Layout, 32);
OFFSET(Layout, fields, 8);
SIZE(Field, 32);
OFFSET(Field, count, 24);
SIZE(Library, 64);
OFFSET(Library, name, 8);
OFFSET(Library, device_types, 40);
SIZE(DeviceType, 64);
OFFSET(DeviceType, default_shape, 16);
OFFSET(DeviceType, create, 32);
OFFSET(DeviceType, react, 56);
SIZE(ParameterValue, 24);
OFFSET(ParameterValue, bytes, 8);
SIZE(Created, 24);
OFFSET(Created, shape, 16);
SIZE(FailureMessage, 256);
OFFSET(FailureMessage, text, 8);
SIZE(Shape, 272);
OFFSET(Shape, continuous_pins, 8);
OFFSET(Shape, terms, 80);
OFFSET(Shape, functions, 224);
OFFSET(Shape, reactions, 248);
SIZE(Linkage, 12);
SIZE(ContinuousPin, 88);
OFFSET(ContinuousPin, linkage, 48);
OFFSET(ContinuousPin, present, 60);
OFFSET(ContinuousPin, flow_tolerance, 80);
SIZE(DiscretePin, 128);
OFFSET(DiscretePin, layout, 48);
OFFSET(DiscretePin, linkage, 80);
OFFSET(DiscretePin, present, 92);
OFFSET(DiscretePin, flags, 96);
OFFSET(DiscretePin, initial_value, 104);
OFFSET(DiscretePin, element_count, 120);
SIZE(EventPin, 48);
OFFSET(EventPin, linkage, 32);
SIZE(Term, 64);
OFFSET(Term, operator, 32);
OFFSET(Term, interpolation, 60);
SIZE(Limit, 32);
SIZE(SmallSignalSource, 40);
SIZE(Crossing, 48);
OFFSET(Crossing, value_tolerance, 40);
SIZE(OperatingPointVariable, 64);
SIZE(Trace, 64);
SIZE(Read, 16);
OFFSET(Read, element, 8);
SIZE(Write, 8);
SIZE(Partial, 16);
SIZE(Function, 112);
OFFSET(Function, reads, 40);
OFFSET(Function, partials, 88);
SIZE(Reaction, 112);
OFFSET(Reaction, triggering_events, 40);
OFFSET(Reaction, commit_sites, 88);
OFFSET(CommitSite, offset, 8);
OFFSET(CommitSite, flags, 16);
#ifndef BREAK_REVISION
SIZE(CommitSite, 24);
OFFSET(CommitSite, minimum_delay, 20);
#endif
SIZE(FunctionFrame, 48);
OFFSET(FunctionFrame, reads, 8);
OFFSET(FunctionFrame, message, 40);
SIZE(ReactionFrame, 40);
OFFSET(ReactionFrame, message, 32);
SIZE(CommitQueue, 16);
OFFSET(CommitQueue, commit, 8);

/* The constants this device uses, by the names of the text. */

enum { STATUS_OK = 1, STATUS_FAULT = 2 };
enum { LEAF_BOOL = 1, LEAF_F64 = 11 };
enum { LINKAGE_PRIVATE = 1, LINKAGE_PORT = 2, LINKAGE_PARAMETER = 3, LINKAGE_SETTLE = 12 };
enum { DISCRETE_PIN_WHERE_CONDITION = 16 };
enum { INITIAL_VALUE_PRESENT = 1 };
enum { TERM_DIRECT = 1 };
enum { INTERPOLATION_LINEAR = 1 };
enum { CONTINUOUS_PIN_VALUE = 1, DISCRETE_PIN_VALUE = 2, TERM_VALUE = 6, CROSSING_VALUE = 14 };
#define SESSION_DEFAULT (UINT32_MAX - 1)
#define NO_LEAST_DELAY (UINT32_MAX - 2)

#define STR(text) { (text), sizeof(text) - 1 }
#define NOTHING STR("")
#define LIST(array) { (array), sizeof(array) / sizeof((array)[0]), sizeof((array)[0]) }
#define EMPTY(type) { &empty_list, 0, sizeof(struct type) }

/* 1.6 says only of a `Str` that its pointer is never null; an empty list points at this, aligned for every element. */
static const max_align_t empty_list;

/* The pins. */

enum { PIN_P, PIN_N };
static const struct ContinuousPin CONTINUOUS_PINS[] = {
    [PIN_P] = { .name = STR("p"), .origin = NOTHING, .unit = STR("V"), .linkage = { LINKAGE_PORT, 0, 0 } },
    [PIN_N] = { .name = STR("n"), .origin = NOTHING, .unit = STR("V"), .linkage = { LINKAGE_PORT, 1, 0 } },
};

static const struct Field REAL_FIELDS[] = { { .name = STR("value"), .leaf = LEAF_F64, .offset = 0, .count = 1 } };
static const struct Field BOOLEAN_FIELDS[] = { { .name = STR("value"), .leaf = LEAF_BOOL, .offset = 0, .count = 1 } };
#define REAL { 8, 8, LIST(REAL_FIELDS) }
#define BOOLEAN { 1, 1, LIST(BOOLEAN_FIELDS) }

static const double DEFAULT_CONDUCTANCE = 1e-3;
static const double DEFAULT_THRESHOLD = 0.5;
static const uint8_t LOW = 0;

enum { PIN_CONDUCTANCE, PIN_THRESHOLD, PIN_ABOVE, PIN_CONDUCTANCE_HOLDS };
#define DISCRETE_PINS(threshold_linkage)                                                                                                     \
    {                                                                                                                                        \
        [PIN_CONDUCTANCE] = { .name = STR("conductance"), .origin = NOTHING, .unit = STR("S"), .layout = REAL,                               \
                              .linkage = { LINKAGE_PARAMETER, 0, 0 }, .present = INITIAL_VALUE_PRESENT,                                      \
                              .initial_value = { &DEFAULT_CONDUCTANCE, sizeof DEFAULT_CONDUCTANCE } },                                       \
        [PIN_THRESHOLD] = { .name = STR("threshold"), .origin = NOTHING, .unit = STR("V"), .layout = REAL,                                   \
                            .linkage = { (threshold_linkage), 0, 0 }, .present = INITIAL_VALUE_PRESENT,                                      \
                            .initial_value = { &DEFAULT_THRESHOLD, sizeof DEFAULT_THRESHOLD } },                                             \
        [PIN_ABOVE] = { .name = STR("above"), .origin = NOTHING, .unit = NOTHING, .layout = BOOLEAN,                                         \
                        .linkage = { LINKAGE_PORT, 2, 0 }, .present = INITIAL_VALUE_PRESENT, .initial_value = { &LOW, sizeof LOW } },        \
        [PIN_CONDUCTANCE_HOLDS] = { .name = STR("conductance_holds"), .origin = NOTHING, .unit = NOTHING, .layout = BOOLEAN,                 \
                                    .linkage = { LINKAGE_PRIVATE, 0, 0 }, .flags = DISCRETE_PIN_WHERE_CONDITION },                           \
    }
static const struct DiscretePin DEFAULT_DISCRETE_PINS[] = DISCRETE_PINS(LINKAGE_PARAMETER);

enum { EVENT_SETTLE, EVENT_RISEN, EVENT_FALLEN };
static const struct EventPin EVENT_PINS[] = {
    [EVENT_SETTLE] = { .name = STR("settle"), .origin = NOTHING, .linkage = { LINKAGE_SETTLE, 0, 0 } },
    [EVENT_RISEN] = { .name = STR("risen"), .origin = NOTHING, .linkage = { LINKAGE_PRIVATE, 0, 0 } },
    [EVENT_FALLEN] = { .name = STR("fallen"), .origin = NOTHING, .linkage = { LINKAGE_PRIVATE, 0, 0 } },
};

/* The analog tables. */

static const struct Term TERMS[] = {
    {
        .name = STR("current"),
        .origin = NOTHING,
        .operator = TERM_DIRECT,
        .positive = PIN_P,
        .negative = PIN_N,
        .state_tolerance = SESSION_DEFAULT,
        .maximum_delay = SESSION_DEFAULT,
        .compaction_relative_tolerance = SESSION_DEFAULT,
        .compaction_absolute_tolerance = SESSION_DEFAULT,
#ifndef BREAK_CONSTANT
        .interpolation = INTERPOLATION_LINEAR,
#endif
    },
};

static const struct Crossing CROSSINGS[] = {
    { .name = STR("rise"), .origin = NOTHING, .event_pin = EVENT_RISEN, .time_tolerance = SESSION_DEFAULT, .value_tolerance = SESSION_DEFAULT },
    { .name = STR("fall"), .origin = NOTHING, .event_pin = EVENT_FALLEN, .time_tolerance = SESSION_DEFAULT, .value_tolerance = SESSION_DEFAULT },
};

/* The code. The reads of `current`, of `margins` and of the reaction start with the two potentials, in that order. */

static const struct Read CURRENT_READS[] = { { CONTINUOUS_PIN_VALUE, PIN_P, 0 }, { CONTINUOUS_PIN_VALUE, PIN_N, 0 }, { DISCRETE_PIN_VALUE, PIN_CONDUCTANCE, 0 } };
static const struct Write CURRENT_WRITES[] = { { TERM_VALUE, 0 } };
static const struct Partial CURRENT_PARTIALS[] = { { 0, 0, 0, 0 }, { 0, 0, 1, 0 }, { 0, 0, 2, 0 } };

static const struct Read THRESHOLD_READS[] = { { CONTINUOUS_PIN_VALUE, PIN_P, 0 }, { CONTINUOUS_PIN_VALUE, PIN_N, 0 }, { DISCRETE_PIN_VALUE, PIN_THRESHOLD, 0 } };
static const struct Write MARGINS_WRITES[] = { { CROSSING_VALUE, 0 }, { CROSSING_VALUE, 1 } };

static const struct Read CONDUCTANCE_READS[] = { { DISCRETE_PIN_VALUE, PIN_CONDUCTANCE, 0 } };
static const struct Write CONDUCTANCE_HOLDS_WRITES[] = { { DISCRETE_PIN_VALUE, PIN_CONDUCTANCE_HOLDS } };

enum { FUNCTION_CURRENT, FUNCTION_MARGINS, FUNCTION_CONDUCTANCE_HOLDS };
static const struct Function FUNCTIONS[] = {
    [FUNCTION_CURRENT] = { .name = STR("current"), .origin = NOTHING, .reads = LIST(CURRENT_READS), .writes = LIST(CURRENT_WRITES), .partials = LIST(CURRENT_PARTIALS) },
    [FUNCTION_MARGINS] = { .name = STR("margins"), .origin = NOTHING, .reads = LIST(THRESHOLD_READS), .writes = LIST(MARGINS_WRITES), .partials = EMPTY(Partial) },
    [FUNCTION_CONDUCTANCE_HOLDS] = { .name = STR("conductance_holds"), .origin = NOTHING, .reads = LIST(CONDUCTANCE_READS), .writes = LIST(CONDUCTANCE_HOLDS_WRITES), .partials = EMPTY(Partial) },
};

static const uint32_t COMPARE_EVENTS[] = { EVENT_SETTLE, EVENT_RISEN, EVENT_FALLEN };
static const struct CommitSite COMPARE_SITES[] = { { .target = { DISCRETE_PIN_VALUE, PIN_ABOVE }, .offset = 0, .length = 1, .minimum_delay = PROMISES_NOTHING } };
static const struct Reaction REACTIONS[] = {
    { .name = STR("compare"), .origin = NOTHING, .triggering_events = LIST(COMPARE_EVENTS), .reads = LIST(THRESHOLD_READS), .commit_sites = LIST(COMPARE_SITES) },
};

/* The shapes: one for every instance, and the one a broken `create` returns. */

#define SHAPE(discrete)                                                                                                                      \
    {                                                                                                                                        \
        .size = sizeof(struct Shape), .continuous_pins = LIST(CONTINUOUS_PINS), .discrete_pins = LIST(discrete),                             \
        .event_pins = LIST(EVENT_PINS), .terms = LIST(TERMS), .limits = EMPTY(Limit), .small_signal_sources = EMPTY(SmallSignalSource),      \
        .crossings = LIST(CROSSINGS), .operating_point_variables = EMPTY(OperatingPointVariable), .traces = EMPTY(Trace),                    \
        .functions = LIST(FUNCTIONS), .reactions = LIST(REACTIONS),                                                                          \
    }
static const struct Shape DEFAULT_SHAPE = SHAPE(DEFAULT_DISCRETE_PINS);

#ifdef BREAK_PARAMETER
static const struct DiscretePin CREATED_DISCRETE_PINS[] = DISCRETE_PINS(LINKAGE_PRIVATE);
static const struct Shape CREATED_SHAPE = SHAPE(CREATED_DISCRETE_PINS);
#elif defined(BREAK_SHAPE)
static struct Shape CREATED_SHAPE;
#else
#define CREATED_SHAPE DEFAULT_SHAPE
#endif

/* 8.1.4: a failure, with a code of this library's own. */

enum { FAILURE_VALUE = 1, FAILURE_MEMORY, FAILURE_INDEX, FAILURE_NOT_FINITE, FAILURE_RANGE, FAILURE_COMMIT };

static uint32_t fault(struct FailureMessage *message, uint32_t code, const char *text) {
    size_t length = strlen(text);
    if (length > sizeof message->text) length = sizeof message->text;
    memcpy(message->text, text, length);
    message->code = code;
    message->length = (uint32_t)length;
    return STATUS_FAULT;
}

/* 8.1.3: a real at any address. */
static double real_at(const uint8_t *bytes) {
    double value;
    memcpy(&value, bytes, sizeof value);
    return value;
}

static void write_real(uint8_t *bytes, double value) { memcpy(bytes, &value, sizeof value); }

/* What an instance keeps: nothing, but where the switch makes it remember. */
struct Instance {
    int remembers;
    double voltage;
    const uint8_t *given_conductance;
};

/* 2.5: a value names a parameter of the default shape and has the size of its layout. The value itself changes no structure, so nothing of it is kept. */
static int refuses(const struct ParameterValue *value, struct FailureMessage *message) {
    char text[sizeof message->text];
    if (value->discrete_pin != PIN_CONDUCTANCE && value->discrete_pin != PIN_THRESHOLD) {
        snprintf(text, sizeof text, "the discrete pin %u is no parameter", (unsigned)value->discrete_pin);
        fault(message, FAILURE_VALUE, text);
        return 1;
    }
    if (value->bytes.length != sizeof(double)) {
        const struct Str name = DEFAULT_DISCRETE_PINS[value->discrete_pin].name;
        snprintf(text, sizeof text, "the parameter `%s` takes 8 bytes, not %zu", name.pointer, value->bytes.length);
        fault(message, FAILURE_VALUE, text);
        return 1;
    }
    return 0;
}

static struct Created create(const struct DeviceType *device_type, struct List values, struct FailureMessage *message) {
    const struct Created failed = { STATUS_FAULT, NULL, NULL };
    (void)device_type;
    for (size_t i = 0; i < values.length; i++) {
        if (refuses((const struct ParameterValue *)((const char *)values.pointer + i * values.stride), message)) return failed;
    }
    struct Instance *instance = calloc(1, sizeof *instance);
    if (instance == NULL) {
        fault(message, FAILURE_MEMORY, "no memory for an instance");
        return failed;
    }
#ifdef BREAK_CREATE
    free(instance);
    instance = NULL;
#endif
#ifdef BREAK_VALUES
    for (size_t i = 0; i < values.length; i++) {
        const struct ParameterValue *value = (const struct ParameterValue *)((const char *)values.pointer + i * values.stride);
        if (value->discrete_pin == PIN_CONDUCTANCE) instance->given_conductance = value->bytes.pointer;
    }
#endif
#ifdef BREAK_SHAPE
    CREATED_SHAPE = DEFAULT_SHAPE;
#endif
#ifdef BREAK_CREATED
    fault(message, FAILURE_VALUE, "the instance is made");
#endif
    return (struct Created){ STATUS_OK, instance, &CREATED_SHAPE };
}

static void destroy(struct Instance *instance) {
#ifdef BREAK_SHAPE
    CREATED_SHAPE.size = 0;
#endif
    free(instance);
}

/* The voltage the resistor stands, in volts, and what it says beyond: a failure some operands reach, for 8.1.1 and 8.1.4. */
static const double HIGHEST_VOLTAGE = 1.0;
#ifdef BREAK_MESSAGE
#define OUT_OF_RANGE "the voltage is over 1 \xff"
#else
#define OUT_OF_RANGE "the voltage is over 1 V"
#endif

/* i = G (V(p) - V(n)), out of `p` and into `n`, with its three derivatives. */
static uint32_t current(const struct Instance *instance, const struct FunctionFrame *frame) {
    double voltage = real_at(frame->reads[0]) - real_at(frame->reads[1]);
#ifdef BREAK_VALUES
    const double conductance = real_at(instance->given_conductance ? instance->given_conductance : frame->reads[2]);
#else
    const double conductance = real_at(frame->reads[2]);
#endif
#ifdef BREAK_PROCESS
    abort();
#endif
#ifdef BREAK_PURITY
    if (instance->remembers) voltage = instance->voltage;
#else
    (void)instance;
#endif
    if (fabs(voltage) > HIGHEST_VOLTAGE) {
        const uint32_t status = fault(frame->message, FAILURE_RANGE, OUT_OF_RANGE);
#ifdef BREAK_LENGTH
        frame->message->length = sizeof frame->message->text + 1;
#endif
        return status;
    }
    const double value = conductance * voltage;
    if (!isfinite(value)) return fault(frame->message, FAILURE_NOT_FINITE, "the current is not finite");
    write_real(frame->writes[0], value);
#ifdef BREAK_BUFFER
    frame->writes[0][sizeof value] += 1;
#endif
#ifdef BREAK_PARTIAL
    const double against_n = conductance;
#else
    const double against_n = -conductance;
#endif
    if (frame->wanted[0]) frame->partials[0] = conductance;
    if (frame->wanted[1]) frame->partials[1] = against_n;
    if (frame->wanted[2]) frame->partials[2] = voltage;
#ifdef BREAK_SUCCESS
    fault(frame->message, FAILURE_RANGE, "the voltage is in range");
#endif
    return STATUS_OK;
}

/* How far the voltage is over the threshold, and under it. */
static uint32_t margins(struct Instance *instance, const struct FunctionFrame *frame) {
    const double voltage = real_at(frame->reads[0]) - real_at(frame->reads[1]);
    const double threshold = real_at(frame->reads[2]);
#ifdef BREAK_PURITY
    instance->remembers = 1;
    instance->voltage = voltage;
#else
    (void)instance;
#endif
    write_real(frame->writes[0], voltage - threshold);
    write_real(frame->writes[1], threshold - voltage);
    return STATUS_OK;
}

static uint32_t evaluate(struct Instance *instance, uint32_t index, const struct FunctionFrame *frame) {
    if (frame->size < sizeof *frame) return STATUS_FAULT;
    switch (index) {
    case FUNCTION_CURRENT:
        return current(instance, frame);
    case FUNCTION_MARGINS:
        return margins(instance, frame);
    case FUNCTION_CONDUCTANCE_HOLDS:
        frame->writes[0][0] = real_at(frame->reads[0]) >= 0.0;
        return STATUS_OK;
    default:
        return fault(frame->message, FAILURE_INDEX, "no such function");
    }
}

/* The one reaction: the port `above` says whether the voltage is over the threshold. */
#ifndef BREAK_ENTRY
static uint32_t react(struct Instance *instance, uint32_t index, const struct ReactionFrame *frame) {
    (void)instance;
    if (frame->size < sizeof *frame || frame->commit_queue->size < sizeof *frame->commit_queue) return STATUS_FAULT;
    if (index != 0) return fault(frame->message, FAILURE_INDEX, "no such reaction");
    const uint8_t above = real_at(frame->reads[0]) - real_at(frame->reads[1]) > real_at(frame->reads[2]);
#ifdef BREAK_COMMIT
    const uint32_t offset = 1;
#else
    const uint32_t offset = 0;
#endif
    const uint32_t status = frame->commit_queue->commit(frame->commit_queue_context, 0, 0, offset, sizeof above, &above, 0.0);
    return status == STATUS_OK ? STATUS_OK : fault(frame->message, FAILURE_COMMIT, "the commit to `above` was refused");
}
#endif

/* The library. */

static const struct DeviceType DEVICE_TYPES[] = {
    {
        .name = STR("comparing_resistor"),
        .default_shape = &DEFAULT_SHAPE,
        .create = create,
        .destroy = destroy,
        .evaluate = evaluate,
#ifndef BREAK_ENTRY
        .react = react,
#endif
    },
};

static const struct Library LIBRARY = {
#ifdef BREAK_SIZE
    .size = offsetof(struct Library, device_types),
#else
    .size = sizeof(struct Library),
#endif
#ifdef BREAK_MINOR
    .minor = UINT32_MAX,
#endif
    .name = STR("comparing_resistor"),
    .build = STR(BUILD),
#ifdef NO_DEVICE_TYPE
    .device_types = { DEVICE_TYPES, 0, sizeof(struct DeviceType) },
#else
    .device_types = LIST(DEVICE_TYPES),
#endif
};

#ifdef BREAK_SYMBOL
#define EXPORT piperine_abi_0
#else
#define EXPORT piperine_abi_1
#endif

const struct Library *EXPORT(void);
const struct Library *EXPORT(void) { return &LIBRARY; }
