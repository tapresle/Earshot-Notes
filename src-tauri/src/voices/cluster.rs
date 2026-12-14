pub fn average_linkage(embeddings: &[Vec<f32>], threshold: f32) -> Vec<usize> {
    let units: Vec<Vec<f32>> = embeddings.iter().map(|e| unit(e)).collect();
    let n = units.len();
    let mut similarity = vec![0.0f32; n * n];
    for a in 0..n {
        for b in a + 1..n {
            let s = dot(&units[a], &units[b]);
            similarity[a * n + b] = s;
            similarity[b * n + a] = s;
        }
    }
    let merges = nearest_neighbor_chain(n, &mut similarity);
    let mut groups = UnionFind::new(n);
    for merge in merges.iter().filter(|merge| merge.similarity >= threshold) {
        groups.union(merge.kept, merge.absorbed);
    }
    in_order_of_first_appearance(&mut groups, n)
}

#[derive(Debug, Clone, Copy)]
struct Merge {
    kept: usize,
    absorbed: usize,
    similarity: f32,
}

fn nearest_neighbor_chain(n: usize, similarity: &mut [f32]) -> Vec<Merge> {
    let mut active = vec![true; n];
    let mut size = vec![1usize; n];
    let mut chain: Vec<usize> = Vec::new();
    let mut merges = Vec::with_capacity(n.saturating_sub(1));
    while merges.len() + 1 < n {
        if chain.is_empty() {
            chain.push(active.iter().position(|&a| a).expect("an active cluster"));
        }
        let (kept, absorbed) = loop {
            let current = chain[chain.len() - 1];
            let previous = chain.len().checked_sub(2).map(|i| chain[i]);
            let mut best = previous.map(|p| (p, similarity[current * n + p]));
            for other in (0..n).filter(|&o| active[o] && o != current) {
                let s = similarity[current * n + other];
                if best.is_none_or(|(_, top)| s > top) {
                    best = Some((other, s));
                }
            }
            let (next, _) = best.expect("at least two active clusters");
            if Some(next) == previous {
                chain.truncate(chain.len() - 2);
                break (current.min(next), current.max(next));
            }
            chain.push(next);
        };
        merges.push(Merge {
            kept,
            absorbed,
            similarity: similarity[kept * n + absorbed],
        });
        let (kept_size, absorbed_size) = (size[kept] as f32, size[absorbed] as f32);
        for other in (0..n).filter(|&o| active[o] && o != kept && o != absorbed) {
            let s = (kept_size * similarity[kept * n + other]
                + absorbed_size * similarity[absorbed * n + other])
                / (kept_size + absorbed_size);
            similarity[kept * n + other] = s;
            similarity[other * n + kept] = s;
        }
        size[kept] += size[absorbed];
        active[absorbed] = false;
    }
    merges
}

fn in_order_of_first_appearance(groups: &mut UnionFind, n: usize) -> Vec<usize> {
    let mut numbers = vec![usize::MAX; n];
    let mut next = 0;
    (0..n)
        .map(|point| {
            let root = groups.find(point);
            if numbers[root] == usize::MAX {
                numbers[root] = next;
                next += 1;
            }
            numbers[root]
        })
        .collect()
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        UnionFind {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, point: usize) -> usize {
        let mut root = point;
        while self.parent[root] != root {
            root = self.parent[root];
        }
        let mut walk = point;
        while self.parent[walk] != root {
            let next = self.parent[walk];
            self.parent[walk] = root;
            walk = next;
        }
        root
    }

    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.parent[a.max(b)] = a.min(b);
        }
    }
}

fn unit(vector: &[f32]) -> Vec<f32> {
    let length = dot(vector, vector).sqrt();
    if length == 0.0 {
        return vector.to_vec();
    }
    vector.iter().map(|x| x / length).collect()
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn around(direction: &[f32], offset: f32) -> Vec<f32> {
        direction
            .iter()
            .enumerate()
            .map(|(i, x)| x + if i == 0 { offset } else { 0.0 })
            .collect()
    }

    fn naive(embeddings: &[Vec<f32>], threshold: f32) -> Vec<usize> {
        let units: Vec<Vec<f32>> = embeddings.iter().map(|e| unit(e)).collect();
        let mut groups: Vec<Vec<usize>> = (0..units.len()).map(|i| vec![i]).collect();
        loop {
            let mut best = (f32::MIN, 0, 0);
            for i in 0..groups.len() {
                for j in i + 1..groups.len() {
                    let mut total = 0.0;
                    for &a in &groups[i] {
                        for &b in &groups[j] {
                            total += dot(&units[a], &units[b]);
                        }
                    }
                    let s = total / (groups[i].len() * groups[j].len()) as f32;
                    if s > best.0 {
                        best = (s, i, j);
                    }
                }
            }
            if groups.len() < 2 || best.0 < threshold {
                break;
            }
            let absorbed = groups.remove(best.2);
            groups[best.1].extend(absorbed);
        }
        let mut label = vec![0; units.len()];
        for (number, group) in groups.iter().enumerate() {
            for &point in group {
                label[point] = number;
            }
        }
        let mut renumber = vec![usize::MAX; groups.len()];
        let mut next = 0;
        label
            .iter()
            .map(|&l| {
                if renumber[l] == usize::MAX {
                    renumber[l] = next;
                    next += 1;
                }
                renumber[l]
            })
            .collect()
    }

    fn pseudo_random(seed: u64, count: usize, dim: usize) -> Vec<Vec<f32>> {
        let mut state = seed;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % 2000) as f32 / 1000.0 - 1.0
        };
        let centers: Vec<Vec<f32>> = (0..4).map(|_| (0..dim).map(|_| next()).collect()).collect();
        (0..count)
            .map(|i| {
                centers[i % centers.len()]
                    .iter()
                    .map(|x| x + 0.6 * next())
                    .collect()
            })
            .collect()
    }

    #[test]
    fn groups_nothing_from_no_lines() {
        assert!(average_linkage(&[], 0.45).is_empty());
    }

    #[test]
    fn puts_one_line_in_group_zero() {
        assert_eq!(average_linkage(&[vec![1.0, 0.0]], 0.45), vec![0]);
    }

    #[test]
    fn groups_similar_voices_and_numbers_groups_by_first_appearance() {
        let a = [1.0, 0.0, 0.0];
        let b = [0.0, 1.0, 0.0];
        let c = [0.0, 0.0, 1.0];
        let lines = vec![
            around(&b, 0.05),
            around(&a, 0.1),
            around(&b, -0.05),
            around(&c, 0.1),
            around(&a, -0.1),
        ];
        assert_eq!(average_linkage(&lines, 0.45), vec![0, 1, 0, 2, 1]);
    }

    #[test]
    fn keeps_voices_apart_below_the_threshold() {
        let lines = vec![vec![1.0, 0.0], vec![0.6, 0.8]];
        assert_eq!(average_linkage(&lines, 0.61), vec![0, 1]);
        assert_eq!(average_linkage(&lines, 0.59), vec![0, 0]);
    }

    #[test]
    fn ignores_the_length_of_each_embedding() {
        let lines = vec![vec![0.1, 0.0], vec![0.2, 0.0], vec![0.0, 3.0]];
        assert_eq!(average_linkage(&lines, 0.9), vec![0, 0, 1]);
    }

    #[test]
    fn matches_plain_average_linkage_at_every_threshold() {
        for seed in 1..=20 {
            let lines = pseudo_random(seed, 30, 8);
            for threshold in [0.0, 0.2, 0.4, 0.45, 0.5, 0.6, 0.8] {
                assert_eq!(
                    average_linkage(&lines, threshold),
                    naive(&lines, threshold),
                    "seed {seed}, threshold {threshold}"
                );
            }
        }
    }
}
