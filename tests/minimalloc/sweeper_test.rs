use minimalloc::{
    BufferData, Interval, Overlap, Partition, Problem, Section, SectionSpan,
    SweepPoint, SweepPointType, SweepResult, create_points, sweep,
};

use crate::helpers::buffer;

fn problem(buffers: &[(i64, i64, i64)]) -> Problem {
    Problem {
        buffers: buffers
            .iter()
            .map(|&(lower, upper, size)| buffer(lower, upper, size))
            .collect(),
        capacity: 0,
    }
}

fn point(
    buffer_idx: i64,
    time_value: i64,
    point_type: SweepPointType,
    size: i64,
) -> SweepPoint {
    SweepPoint {
        buffer_idx,
        time_value,
        point_type,
        window: Interval::new(0, size),
        endpoint: true,
    }
}

fn buffer_data(
    section_range: (i64, i64),
    size: i64,
    overlaps: &[(i64, i64)],
) -> BufferData {
    BufferData {
        section_spans: vec![SectionSpan {
            section_range: Interval::new(section_range.0, section_range.1),
            window: Interval::new(0, size),
        }],
        overlaps: overlaps
            .iter()
            .map(|&(buffer_idx, effective_size)| Overlap {
                buffer_idx,
                effective_size,
            })
            .collect(),
    }
}

fn sections(sections: &[&[i64]]) -> Vec<Section> {
    sections.iter().map(|section| section.iter().copied().collect()).collect()
}

fn partition(
    buffer_idxs: &[i64],
    section_range: (i64, i64),
) -> Partition {
    Partition {
        buffer_idxs: buffer_idxs.to_vec(),
        section_range: Interval::new(section_range.0, section_range.1),
    }
}

#[test]
fn no_overlap() {
    let problem = problem(&[(0, 1, 2), (1, 2, 1), (2, 3, 1)]);
    assert_eq!(
        create_points(&problem).unwrap(),
        vec![
            point(0, 0, SweepPointType::Left, 2),
            point(0, 1, SweepPointType::Right, 2),
            point(1, 1, SweepPointType::Left, 1),
            point(1, 2, SweepPointType::Right, 1),
            point(2, 2, SweepPointType::Left, 1),
            point(2, 3, SweepPointType::Right, 1),
        ]
    );
    let result = sweep(&problem).unwrap();
    assert_eq!(
        result,
        SweepResult {
            sections: sections(&[&[0], &[1], &[2]]),
            partitions: vec![
                partition(&[0], (0, 1)),
                partition(&[1], (1, 2)),
                partition(&[2], (2, 3)),
            ],
            buffer_data: vec![
                buffer_data((0, 1), 2, &[]),
                buffer_data((1, 2), 1, &[]),
                buffer_data((2, 3), 1, &[]),
            ],
        }
    );
    assert_eq!(result.calculate_cuts(), vec![0, 0]);
}

#[test]
fn with_overlap() {
    let problem = problem(&[(0, 1, 2), (1, 3, 1), (2, 4, 1)]);
    assert_eq!(
        create_points(&problem).unwrap(),
        vec![
            point(0, 0, SweepPointType::Left, 2),
            point(0, 1, SweepPointType::Right, 2),
            point(1, 1, SweepPointType::Left, 1),
            point(2, 2, SweepPointType::Left, 1),
            point(1, 3, SweepPointType::Right, 1),
            point(2, 4, SweepPointType::Right, 1),
        ]
    );
    let result = sweep(&problem).unwrap();
    assert_eq!(
        result,
        SweepResult {
            sections: sections(&[&[0], &[1, 2], &[2]]),
            partitions: vec![
                partition(&[0], (0, 1)),
                partition(&[1, 2], (1, 3))
            ],
            buffer_data: vec![
                buffer_data((0, 1), 2, &[]),
                buffer_data((1, 2), 1, &[(2, 1)]),
                buffer_data((1, 3), 1, &[(1, 1)]),
            ],
        }
    );
    assert_eq!(result.calculate_cuts(), vec![0, 1]);
}

#[test]
fn super_long_buffer_prevents_partitioning() {
    let result =
        sweep(&problem(&[(0, 1, 2), (1, 3, 1), (2, 4, 1), (0, 4, 1)])).unwrap();
    assert_eq!(
        result,
        SweepResult {
            sections: sections(&[&[0, 3], &[1, 2, 3], &[2, 3]]),
            partitions: vec![partition(&[0, 3, 1, 2], (0, 3))],
            buffer_data: vec![
                buffer_data((0, 1), 2, &[(3, 2)]),
                buffer_data((1, 2), 1, &[(2, 1), (3, 1)]),
                buffer_data((1, 3), 1, &[(1, 1), (3, 1)]),
                buffer_data((0, 3), 1, &[(0, 1), (1, 1), (2, 1)]),
            ],
        }
    );
    assert_eq!(result.calculate_cuts(), vec![1, 2]);
}

#[test]
fn sweep_points_order_like_cpp() {
    let left = point(1, 3, SweepPointType::Left, 1);
    let right = point(2, 3, SweepPointType::Right, 1);
    assert!(right < left);
    assert!(point(0, 2, SweepPointType::Left, 1) < right);
    let wider = SweepPoint {
        window: Interval::new(0, 5),
        ..left
    };
    // The window only breaks ties that C++ leaves unordered.
    assert!(left < wider);
}
