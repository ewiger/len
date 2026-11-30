//! The program recorded for `SortWritten` in examples/formal/sorting-program.len.
//!
//! The binary reads one sequence per line, integers separated by spaces, and
//! prints each sequence sorted, one per line.

use std::io::{self, BufRead, Write};

/// Insertion sort: the output is the input's elements in non-decreasing order.
pub fn sort(input: &[i32]) -> Vec<i32> {
    let mut output: Vec<i32> = Vec::with_capacity(input.len());
    for &item in input {
        let at = output.partition_point(|&placed| placed <= item);
        output.insert(at, item);
    }
    output
}

fn main() -> io::Result<()> {
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        let input: Vec<i32> = match line.split_whitespace().map(str::parse).collect() {
            Ok(numbers) => numbers,
            Err(_) => {
                eprintln!("not a sequence of integers: {line}");
                std::process::exit(2);
            }
        };
        let words: Vec<String> = sort(&input).iter().map(i32::to_string).collect();
        writeln!(out, "{}", words.join(" "))?;
    }
    Ok(())
}
