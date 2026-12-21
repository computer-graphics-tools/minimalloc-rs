#![doc = include_str!("../README.md")]

mod buffer;
mod converter;
mod error;
mod interval;
mod preordering;
mod problem;
#[cfg(feature = "bindings-pyo3")]
mod python;
mod solver;
mod solver_params;
mod sweeper;
mod validator;

pub use buffer::{Buffer, Gap};
pub use converter::{from_csv, from_csv_file, to_csv, to_csv_file};
pub use error::{BufferDefect, Error};
pub use interval::Interval;
pub use preordering::{PreorderData, PreorderingComparator};
pub use problem::{Problem, Solution};
pub use solver::Solver;
pub use solver_params::SolverParams;
pub use sweeper::{
    BufferData, Overlap, Partition, Section, SectionSpan, SweepPoint,
    SweepPointType, SweepResult, create_points, sweep,
};
pub use validator::{ValidationResult, validate};

mirai_bindings::setup!(_minimalloc, python::init);

/// An index into a problem's list of buffers.
pub type BufferIdx = i64;
/// The maximum memory capacity of a problem.
pub type Capacity = i64;
/// A memory address assigned to a buffer.
pub type Offset = i64;
/// An abstract, unitless start or end time of a buffer.
pub type TimeValue = i64;
/// The product of a buffer's size and lifespan length.
pub type Area = i64;
/// An index into a sweep result's list of sections.
pub type SectionIdx = i64;
/// The number of buffers crossing between adjacent sections.
pub type CutCount = i64;
/// The half-open interval during which a buffer is live.
pub type Lifespan = Interval;
/// The half-open range of memory a buffer occupies.
pub type Window = Interval;
/// A half-open range of section indices.
pub type SectionRange = Interval;

/// The version of this crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
