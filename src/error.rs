use std::{io, num::ParseIntError};

#[mirai_bindings::export(Error(Flat))]
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("buffer {index} is invalid: {defect}")]
    InvalidBuffer {
        index: usize,
        defect: BufferDefect,
    },
    #[error("capacity {capacity} exceeds i64::MAX / 2")]
    CapacityTooLarge {
        capacity: i64,
    },
    #[error("the total size of all buffers overflows i64")]
    TotalSizeOverflow,
    #[error("solution has {offsets} offsets for {buffers} buffers")]
    SolutionMismatch {
        offsets: usize,
        buffers: usize,
    },
    #[error("buffer {index} has no offset")]
    MissingOffset {
        index: usize,
    },
    #[error("solver params list no preordering heuristic")]
    NoPreorderingHeuristic,
    #[error("no solution found")]
    NoSolution,
    #[error("solver timed out or was cancelled")]
    DeadlineExceeded,
    #[error("duplicate CSV column names")]
    DuplicateColumns,
    #[error("a required CSV column is missing")]
    MissingColumn,
    #[error("CSV line {line} has {found} fields, expected {expected}")]
    FieldCount {
        line: usize,
        found: usize,
        expected: usize,
    },
    #[error("CSV line {line} has a malformed {column} value")]
    MalformedInteger {
        line: usize,
        column: &'static str,
        #[source]
        source: ParseIntError,
    },
    #[error("CSV line {line} has a malformed gap: {gap}")]
    MalformedGap {
        line: usize,
        gap: String,
    },
    #[error(transparent)]
    Io(#[from] io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BufferDefect {
    #[error("alignment must be positive")]
    Alignment,
    #[error("lifespan must be non-negative and non-empty")]
    Lifespan,
    #[error("size must be non-negative")]
    Size,
    #[error("area overflows i64")]
    AreaOverflow,
    #[error("gap must be non-empty and lie inside the lifespan")]
    Gap,
    #[error("gap window must lie inside the buffer size")]
    GapWindow,
    #[error(
        "fixed offset must be non-negative and leave room for every buffer above it"
    )]
    FixedOffset,
}
