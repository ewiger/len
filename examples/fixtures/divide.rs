//! The program recorded for `DivideWritten` in
//! examples/formal/relation-as-function.len.

/// Integer division. The divisor's type rules out zero.
pub fn quotient(a: u32, b: std::num::NonZeroU32) -> u32 {
    a / b.get()
}
