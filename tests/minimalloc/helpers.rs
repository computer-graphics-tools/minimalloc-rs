use minimalloc::{Buffer, Gap, Interval};

pub fn buffer(
    lower: i64,
    upper: i64,
    size: i64,
) -> Buffer {
    Buffer::new("", Interval::new(lower, upper), size)
}

pub fn gap(
    lower: i64,
    upper: i64,
    window: Option<(i64, i64)>,
) -> Gap {
    Gap {
        lifespan: Interval::new(lower, upper),
        window: window.map(|(lower, upper)| Interval::new(lower, upper)),
    }
}

pub fn gapped(
    lower: i64,
    upper: i64,
    size: i64,
    gaps: &[Gap],
) -> Buffer {
    Buffer {
        gaps: gaps.to_vec(),
        ..buffer(lower, upper, size)
    }
}
