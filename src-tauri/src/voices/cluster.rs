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
mod tests;
