use std::{
    collections::HashMap, fmt::Write, fs, num::ParseIntError, path::Path,
};

use crate::{Buffer, Error, Gap, Interval, Problem, Solution};

const ALIGNMENT: &str = "alignment";
const BEGIN: &str = "begin";
const BUFFER: &str = "buffer";
const BUFFER_ID: &str = "buffer_id";
const END: &str = "end";
const GAPS: &str = "gaps";
const HINT: &str = "hint";
const ID: &str = "id";
const LOWER: &str = "lower";
const OFFSET: &str = "offset";
const SIZE: &str = "size";
const START: &str = "start";
const UPPER: &str = "upper";

/// Converts a problem, along with an optional solution, into a CSV like this:
///
/// ```text
/// id,lower,upper,size,alignment
/// 0,10,20,1,1
/// 1,20,40,2,1
/// 2,10,40,3,2
/// ```
///
/// A solution adds an `offset` column. The old format writes inclusive
/// `start`/`end` columns instead of half-open `lower`/`upper` ones.
pub fn to_csv(
    problem: &Problem,
    solution: Option<&Solution>,
    old_format: bool,
) -> Result<String, Error> {
    if let Some(solution) = solution
        && solution.offsets.len() != problem.buffers.len()
    {
        return Err(Error::SolutionMismatch {
            offsets: solution.offsets.len(),
            buffers: problem.buffers.len(),
        });
    }
    let buffers = &problem.buffers;
    let include_alignment = buffers.iter().any(|buffer| buffer.alignment != 1);
    let include_hint = buffers.iter().any(|buffer| buffer.hint.is_some());
    let include_gaps = buffers.iter().any(|buffer| !buffer.gaps.is_empty());
    let addend = if old_format {
        -1
    } else {
        0
    };

    let mut header = vec![
        ID,
        if old_format {
            START
        } else {
            LOWER
        },
        if old_format {
            END
        } else {
            UPPER
        },
        SIZE,
    ];
    header.extend(include_alignment.then_some(ALIGNMENT));
    header.extend(include_hint.then_some(HINT));
    header.extend(include_gaps.then_some(GAPS));
    header.extend(solution.is_some().then_some(OFFSET));
    let mut csv = header.join(",");
    csv.push('\n');
    for (buffer_idx, buffer) in buffers.iter().enumerate() {
        let mut record = vec![
            buffer.id.clone(),
            buffer.lifespan.lower.to_string(),
            (buffer.lifespan.upper + addend).to_string(),
            buffer.size.to_string(),
        ];
        if include_alignment {
            record.push(buffer.alignment.to_string());
        }
        if include_hint {
            record.push(buffer.hint.unwrap_or(-1).to_string());
        }
        if include_gaps {
            let gaps = buffer.gaps.iter().map(|gap| {
                let mut gap_str = format!(
                    "{}-{}",
                    gap.lifespan.lower,
                    gap.lifespan.upper + addend
                );
                if let Some(window) = gap.window {
                    write!(gap_str, "@{}:{}", window.lower, window.upper)
                        .expect("writing to a String cannot fail");
                }
                gap_str
            });
            record.push(gaps.collect::<Vec<_>>().join(" "));
        }
        if let Some(solution) = solution {
            record.push(solution.offsets[buffer_idx].to_string());
        }
        csv.push_str(&record.join(","));
        csv.push('\n');
    }
    Ok(csv)
}

/// Parses a CSV like the one written by [`to_csv`] (with buffers listed in any
/// order). `offset` and `hint` columns are stored into each buffer; a negative
/// hint means "no hint". Parsing stops at the first empty line.
/// [`to_csv`] for UniFFI, which can't pass an optional reference.
#[cfg(feature = "bindings-uniffi")]
#[uniffi::export(name = "to_csv")]
fn uniffi_to_csv(
    problem: &Problem,
    solution: Option<Solution>,
    old_format: bool,
) -> Result<String, Error> {
    to_csv(problem, solution.as_ref(), old_format)
}

#[cfg_attr(feature = "bindings-uniffi", uniffi::export)]
pub fn from_csv(input: &str) -> Result<Problem, Error> {
    let mut addend = 0;
    let mut problem = Problem::default();
    let mut columns: HashMap<&str, usize> = HashMap::new();
    for (line_idx, record) in input.split('\n').enumerate() {
        if record.is_empty() {
            break;
        }
        let line = line_idx + 1;
        let fields = record.split(',').collect::<Vec<_>>();
        if columns.is_empty() {
            for (field_idx, &name) in fields.iter().enumerate() {
                let name = match name {
                    BEGIN | START => LOWER,
                    BUFFER | BUFFER_ID => ID,
                    END => {
                        // Values of an "end" column are inclusive.
                        addend = 1;
                        UPPER
                    },
                    name => name,
                };
                columns.insert(name, field_idx);
            }
            if columns.len() != fields.len() {
                return Err(Error::DuplicateColumns);
            }
            if ![ID, LOWER, UPPER, SIZE]
                .iter()
                .all(|column| columns.contains_key(column))
            {
                return Err(Error::MissingColumn);
            }
            continue;
        }
        if fields.len() != columns.len() {
            return Err(Error::FieldCount {
                line,
                found: fields.len(),
                expected: columns.len(),
            });
        }
        let field = |column: &str| columns.get(column).map(|&idx| fields[idx]);
        let integer = |column: &'static str| {
            field(column)
                .map(|value| {
                    parse_integer(value).map_err(|source| {
                        Error::MalformedInteger {
                            line,
                            column,
                            source,
                        }
                    })
                })
                .transpose()
        };
        let required = |column: &'static str| {
            integer(column).map(|value| value.expect("required column"))
        };
        let lower = required(LOWER)?;
        let upper = required(UPPER)?;
        let size = required(SIZE)?;
        let alignment = integer(ALIGNMENT)?.unwrap_or(1);
        let hint = integer(HINT)?.filter(|&hint| hint >= 0);
        let gaps = field(GAPS)
            .into_iter()
            .flat_map(|gaps| gaps.split(' ').filter(|gap| !gap.is_empty()))
            .map(|gap| {
                parse_gap(gap, addend).ok_or_else(|| Error::MalformedGap {
                    line,
                    gap: gap.to_string(),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let offset = integer(OFFSET)?;
        problem.buffers.push(Buffer {
            id: field(ID).expect("required column").to_string(),
            lifespan: Interval::new(lower, upper + addend),
            size,
            alignment,
            gaps,
            offset,
            hint,
        });
    }
    Ok(problem)
}

pub fn from_csv_file(path: impl AsRef<Path>) -> Result<Problem, Error> {
    from_csv(&fs::read_to_string(path)?)
}

pub fn to_csv_file(
    path: impl AsRef<Path>,
    problem: &Problem,
    solution: Option<&Solution>,
) -> Result<(), Error> {
    fs::write(path, to_csv(problem, solution, false)?)?;
    Ok(())
}

/// Parses a base-10 integer, ignoring surrounding ASCII whitespace like
/// `absl::SimpleAtoi`.
fn parse_integer(value: &str) -> Result<i64, ParseIntError> {
    value.trim_ascii().parse()
}

/// Parses a gap such as `10-20` or `10-20@0:4`.
fn parse_gap(
    gap: &str,
    addend: i64,
) -> Option<Gap> {
    let mut at = gap.split('@');
    let (lower, upper) = at.next()?.split_once('-')?;
    if upper.contains('-') {
        return None;
    }
    let window = match at.next() {
        None => None,
        Some(window) => {
            let (lower, upper) = window.split_once(':')?;
            if upper.contains(':') {
                return None;
            }
            Some(Interval::new(
                parse_integer(lower).ok()?,
                parse_integer(upper).ok()?,
            ))
        },
    };
    Some(Gap {
        lifespan: Interval::new(
            parse_integer(lower).ok()?,
            parse_integer(upper).ok()? + addend,
        ),
        window,
    })
}
