use crate::{Error, Problem, Solution};

#[mirai_bindings::export(Enumeration)]
#[cfg_attr(
    feature = "bindings-pyo3",
    pyo3(rename_all = "SCREAMING_SNAKE_CASE")
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValidationResult {
    Good,
    /// The solution structure is incorrect, e.g. the wrong number of offsets.
    BadSolution,
    /// A buffer with a fixed offset is assigned somewhere else.
    BadFixed,
    /// An offset is out of bounds, i.e. negative or beyond capacity.
    BadOffset,
    /// At least one pair of buffers overlaps in space and time.
    BadOverlap,
    /// At least one buffer is not properly aligned.
    BadAlignment,
    /// The solution height is not the buffers' maximum height.
    BadHeight,
}

/// Checks a solution against a problem: offsets in range, fixed offsets kept,
/// alignment respected, height correct, and no two buffers overlapping in both
/// space and time.
#[cfg_attr(feature = "bindings-uniffi", uniffi::export)]
pub fn validate(
    problem: &Problem,
    solution: &Solution,
) -> Result<ValidationResult, Error> {
    problem.validate()?;
    let buffers = &problem.buffers;
    if buffers.len() != solution.offsets.len() {
        return Ok(ValidationResult::BadSolution);
    }
    let mut max_height = 0;
    for (buffer, &offset) in buffers.iter().zip(&solution.offsets) {
        let Some(height) = offset.checked_add(buffer.size) else {
            return Ok(ValidationResult::BadOffset);
        };
        max_height = max_height.max(height);
        if buffer.offset.is_some_and(|fixed| fixed != offset) {
            return Ok(ValidationResult::BadFixed);
        }
        if offset < 0 || height > problem.capacity {
            return Ok(ValidationResult::BadOffset);
        }
        if height > solution.height {
            return Ok(ValidationResult::BadHeight);
        }
        if offset % buffer.alignment != 0 {
            return Ok(ValidationResult::BadAlignment);
        }
    }
    if max_height != solution.height {
        return Ok(ValidationResult::BadHeight);
    }
    // Check that no two buffers overlap in both space and time, the O(n^2) way.
    for (i, (buffer_i, &offset_i)) in
        buffers.iter().zip(&solution.offsets).enumerate()
    {
        for (buffer_j, &offset_j) in
            buffers.iter().zip(&solution.offsets).skip(i + 1)
        {
            let separated = |size: Option<i64>, lower: i64, upper: i64| {
                size.is_none_or(|size| lower + size <= upper)
            };
            if separated(buffer_i.effective_size(buffer_j), offset_i, offset_j)
                || separated(
                    buffer_j.effective_size(buffer_i),
                    offset_j,
                    offset_i,
                )
            {
                continue;
            }
            return Ok(ValidationResult::BadOverlap);
        }
    }
    Ok(ValidationResult::Good)
}
