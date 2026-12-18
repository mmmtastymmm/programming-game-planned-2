//! How a transcript writes a slice and an event (I30, T70): a fixed word
//! for the kind, then its fields by name. `golden.rs` pins what these
//! give, in four stored transcripts and their hashes, and `determinism.rs`
//! hashes it across two processes.
//!
//! None of it is the text `Debug` prints. That text is not promised to be
//! the same on the next toolchain, and it follows the names in the source,
//! so a renamed variant or field moved a pinned hash with no behaviour
//! changed — the fault T63 took out of the state hash. The words here are
//! part of the fixtures' format and are written out: a kind keeps its
//! word when the enum is renamed or reordered.
//!
//! No match here has a wildcard arm and no pattern a `..`, so a kind or a
//! field that is added does not compile until it is given a form.
//!
//! A value inside an event is written as the language writes it inside a
//! container (`lang::value::quoted`, the "str of everything" table): a
//! `num` its shortest decimal, a `str` quoted and escaped, so `5` and
//! `'5'` are told apart, and one argument `'a, b'` from two.

use lang::value::quoted;
use lang::{Event, Exception, Slice, Value};

/// How a slice ended, as one word.
pub fn slice_form(slice: Slice) -> &'static str {
    match slice {
        Slice::Yield => "Yield",
        Slice::Wait => "Wait",
        Slice::Held => "Held",
        Slice::Restarted => "Restarted",
        Slice::Dead => "Dead",
        Slice::Stopped => "Stopped",
    }
}

/// An event: the word for its kind, then its fields as `name=value`.
pub fn event_form(event: &Event) -> String {
    match event {
        Event::Fault(e) => format!("Fault {}", exception_fields(e)),
        Event::Abandoned(e) => format!("Abandoned {}", exception_fields(e)),
        Event::Escalated { from, to } => {
            format!("Escalated from={} to={}", from.name(), to.name())
        }
        Event::Dying => "Dying".to_string(),
        Event::LowPower => "LowPower".to_string(),
        Event::Death => "Death".to_string(),
        Event::Redeploy { swapped } => format!("Redeploy swapped={swapped}"),
    }
}

/// An exception's fields in the order they are declared: its built-in
/// class by the name a program reads, its arguments, the file as a `str`
/// or `-` where there is none, the line, the tick, and the user class it
/// is an instance of, by name, or `-`.
fn exception_fields(e: &Exception) -> String {
    let Exception {
        class,
        args,
        file,
        line,
        tick,
        user,
    } = e;
    let args: Vec<String> = args.iter().map(quoted).collect();
    let file = match file {
        Some(name) => quoted(&Value::str(name)),
        None => "-".to_string(),
    };
    let user = match user {
        Some(instance) => instance.class.name.as_str(),
        None => "-",
    };
    format!(
        "class={} args=[{}] file={file} line={line} tick={tick} user={user}",
        class.name(),
        args.join(", ")
    )
}
