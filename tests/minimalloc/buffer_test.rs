use minimalloc::{Buffer, Error, Interval, Overlap, Problem, Solution};

use crate::helpers::{buffer, gap, gapped};

fn effective_sizes(
    a: &Buffer,
    b: &Buffer,
) -> (Option<i64>, Option<i64>) {
    (a.effective_size(b), b.effective_size(a))
}

#[test]
fn effective_size_with_and_without_overlap() {
    assert_eq!(
        effective_sizes(&buffer(0, 2, 4), &buffer(1, 3, 5)),
        (Some(4), Some(5))
    );
    assert_eq!(
        effective_sizes(&buffer(0, 2, 4), &buffer(3, 5, 5)),
        (None, None)
    );
    assert_eq!(
        effective_sizes(&buffer(0, 2, 4), &buffer(2, 4, 5)),
        (None, None)
    );
}

#[test]
fn effective_size_with_gaps() {
    assert_eq!(
        effective_sizes(
            &gapped(0, 10, 4, &[gap(1, 4, None), gap(6, 9, None)]),
            &gapped(5, 15, 5, &[gap(6, 9, None), gap(11, 14, None)]),
        ),
        (Some(4), Some(5))
    );
    assert_eq!(
        effective_sizes(
            &gapped(0, 10, 4, &[gap(1, 9, None)]),
            &gapped(5, 15, 5, &[gap(6, 14, None)]),
        ),
        (None, None)
    );
    assert_eq!(
        effective_sizes(
            &buffer(0, 10, 4),
            &gapped(5, 15, 5, &[gap(5, 10, None)])
        ),
        (None, None)
    );
    assert_eq!(
        effective_sizes(
            &gapped(0, 10, 4, &[gap(5, 10, None)]),
            &buffer(5, 15, 5)
        ),
        (None, None)
    );
}

#[test]
fn effective_size_with_windows() {
    let tetris_a = gapped(0, 10, 2, &[gap(0, 5, Some((0, 1)))]);
    let tetris_b = gapped(0, 10, 2, &[gap(5, 10, Some((1, 2)))]);
    assert_eq!(tetris_a.effective_size(&tetris_b), Some(1));

    let stairs_a =
        gapped(0, 15, 3, &[gap(0, 5, Some((0, 1))), gap(5, 10, Some((0, 2)))]);
    let stairs_b = gapped(
        0,
        15,
        3,
        &[gap(5, 10, Some((1, 3))), gap(10, 15, Some((2, 3)))],
    );
    assert_eq!(stairs_a.effective_size(&stairs_b), Some(1));
}

#[test]
fn area() {
    assert_eq!(buffer(2, 5, 4).area(), 12);
}

#[test]
fn strip_solution() {
    let mut problem = Problem {
        buffers: vec![
            Buffer {
                offset: Some(3),
                ..buffer(0, 1, 2)
            },
            Buffer {
                offset: Some(4),
                ..buffer(1, 2, 3)
            },
        ],
        capacity: 5,
    };
    assert_eq!(
        problem.strip_solution().unwrap(),
        Solution {
            offsets: vec![3, 4],
            height: 0,
        }
    );
    assert!(problem.buffers.iter().all(|buffer| buffer.offset.is_none()));

    let mut missing = Problem {
        buffers: vec![
            Buffer {
                offset: Some(3),
                ..buffer(0, 1, 2)
            },
            buffer(1, 2, 3),
        ],
        capacity: 5,
    };
    assert!(matches!(
        missing.strip_solution(),
        Err(Error::MissingOffset {
            index: 1
        })
    ));
}

#[test]
fn defaults_match_cpp() {
    assert_eq!(Buffer::default().alignment, 1);
    assert_eq!(Overlap::default().buffer_idx, -1);
}

#[test]
fn intervals_order_like_cpp() {
    assert!(Interval::new(0, 5) < Interval::new(1, 2));
    assert!(Interval::new(0, 2) < Interval::new(0, 3));
}
