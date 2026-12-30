use std::collections::BinaryHeap;

use zotaka_protocol::estimate_tokens_bytes;

use super::lines::Line;

pub(crate) struct Budgeted {
    pub tree: String,
    pub truncated: bool,
    pub estimated_tokens: u64,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Candidate {
    non_interactive: bool,
    depth: u32,
    index: usize,
}

pub(crate) fn apply(lines: Vec<Line>, header: &str, max_tokens: Option<u32>) -> Budgeted {
    let rendered: Vec<String> = lines.iter().map(Line::render).collect();
    let header_len = header.len();
    let mut sum: usize = rendered.iter().map(|line| line.len() + 1).sum();
    let budget = max_tokens.map(u64::from);
    let mut alive = vec![true; rendered.len()];
    let mut alive_count = rendered.len();
    if let Some(max) = budget
        && estimate_tokens_bytes(header_len + sum) > max
    {
        let (parent, mut remaining_children) = relationships(&lines);
        let mut heap: BinaryHeap<Candidate> = BinaryHeap::new();
        for (index, line) in lines.iter().enumerate() {
            if remaining_children[index] == 0 {
                heap.push(Candidate {
                    non_interactive: !line.interactive,
                    depth: line.depth,
                    index,
                });
            }
        }
        while alive_count > 0 && estimate_tokens_bytes(header_len + sum) > max {
            let Some(candidate) = heap.pop() else {
                break;
            };
            if !alive[candidate.index] {
                continue;
            }
            let mut index = candidate.index;
            loop {
                alive[index] = false;
                alive_count -= 1;
                sum -= rendered[index].len() + 1;
                let Some(parent) = parent[index] else {
                    break;
                };
                remaining_children[parent] -= 1;
                if remaining_children[parent] == 0 && !lines[parent].interactive {
                    index = parent;
                } else {
                    break;
                }
            }
        }
    }
    let kept: Vec<&str> = rendered
        .iter()
        .enumerate()
        .filter_map(|(index, line)| alive[index].then_some(line.as_str()))
        .collect();
    let bytes = header_len + sum;
    Budgeted {
        tree: kept.join("\n"),
        truncated: alive_count < rendered.len(),
        estimated_tokens: estimate_tokens_bytes(bytes),
    }
}

fn relationships(lines: &[Line]) -> (Vec<Option<usize>>, Vec<usize>) {
    let mut parent = vec![None; lines.len()];
    let mut remaining_children = vec![0usize; lines.len()];
    let mut last_at_depth: Vec<Option<usize>> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let depth = line.depth as usize;
        last_at_depth.truncate(depth + 1);
        while last_at_depth.len() <= depth {
            last_at_depth.push(None);
        }
        if depth > 0
            && let Some(parent_index) = last_at_depth[depth - 1]
        {
            parent[index] = Some(parent_index);
            remaining_children[parent_index] += 1;
        }
        last_at_depth[depth] = Some(index);
    }
    (parent, remaining_children)
}
