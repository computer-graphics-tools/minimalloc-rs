/// A half-open interval `[lower, upper)`.
#[mirai_bindings::export(Structure)]
#[cfg_attr(feature = "bindings-pyo3", pyo3(frozen, eq, ord))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Interval {
    #[mirai_bindings::export(default = 0)]
    pub lower: i64,
    #[mirai_bindings::export(default = 0)]
    pub upper: i64,
}

impl Interval {
    pub fn new(
        lower: i64,
        upper: i64,
    ) -> Self {
        Self {
            lower,
            upper,
        }
    }

    pub fn len(&self) -> i64 {
        self.upper - self.lower
    }

    pub fn is_empty(&self) -> bool {
        self.lower >= self.upper
    }
}
