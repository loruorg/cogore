use super::*;

#[derive(Clone, Default)]
struct Record {
    node: Node,
    finish: f64,
    visible: f64,
    redelivered: bool,
}
impl Slot for Record {
    fn node(&self) -> &Node {
        &self.node
    }
    fn node_mut(&mut self) -> &mut Node {
        &mut self.node
    }
    fn keys(&self) -> Keys {
        Keys {
            finish: self.finish,
            lease: (!self.redelivered && self.visible < self.finish - 1e-8).then_some(self.visible),
        }
    }
}

fn audit(slots: &[Record], root: u32, order: &[u32]) {
    fn visit(slots: &[Record], current: u32, parent: u32, found: &mut Vec<u32>) -> u8 {
        if current == NONE {
            return 0;
        }
        let node = &slots[current as usize].node;
        assert_eq!(node.parent, parent);
        let left = visit(slots, node.left, current, found);
        found.push(current);
        let right = visit(slots, node.right, current, found);
        assert!((i16::from(left) - i16::from(right)).abs() <= 1);
        assert_eq!(node.height, left.max(right) + 1);
        let keys = slots[current as usize].keys();
        let mut finish = if keys.finish.is_nan() {
            f64::NEG_INFINITY
        } else {
            keys.finish
        };
        let mut lease = keys.lease.unwrap_or(f64::INFINITY);
        let mut has_lease = keys.lease.is_some();
        for child in [node.left, node.right] {
            if child != NONE {
                let child = &slots[child as usize].node;
                finish = finish.min(child.finish);
                if child.flags & HAS_LEASE != 0 {
                    lease = lease.min(child.lease);
                    has_lease = true;
                }
            }
        }
        assert_eq!(finish.to_bits(), node.finish.to_bits());
        assert_eq!(lease.to_bits(), node.lease.to_bits());
        assert_eq!(has_lease, node.flags & HAS_LEASE != 0);
        node.height
    }
    let mut found = Vec::new();
    let height = visit(slots, root, NONE, &mut found);
    assert_eq!(found, order);
    // An AVL tree with at most 65,536 nodes has height at most 22.
    assert!(height <= 22);
}

fn check_searches(slots: &[Record], order: &[u32]) {
    for threshold in [-f64::MAX, -0.0, 0.0, 1e-8, 0.25, 1.0, 4.0, f64::MAX] {
        for (index, start) in order.iter().copied().enumerate() {
            for search in [Search::Finish, Search::Lease] {
                let expected = order[index..].iter().copied().find(|handle| {
                    let record = &slots[*handle as usize];
                    match search {
                        Search::Finish => {
                            if record.finish > threshold {
                                return false;
                            }
                            true
                        }
                        Search::Lease => {
                            !record.redelivered
                                && record.visible <= threshold
                                && record.visible < record.finish - 1e-8
                        }
                    }
                });
                assert_eq!(find(slots, start, threshold, search), expected);
            }
        }
        assert_eq!(find(slots, NONE, threshold, Search::Finish), None);
    }
}

#[test]
fn index_keeps_first_suffix_match_and_exact_leaf_predicates() {
    let values = [
        f64::NEG_INFINITY,
        -0.0,
        0.0,
        f64::from_bits(1),
        1e-8,
        0.25,
        1.0,
        4.0,
        f64::MAX,
        f64::INFINITY,
        f64::NAN,
        f64::from_bits(0x7ff0_0000_0000_0001),
    ];
    let mut slots = vec![Record::default(); 144];
    let mut root = NONE;
    let mut order = Vec::new();
    for index in 0..slots.len() {
        slots[index].finish = values[index % values.len()];
        slots[index].visible = values[index / values.len()];
        let tail = order.last().copied().unwrap_or(NONE);
        append(&mut slots, &mut root, index as u32, tail);
        order.push(index as u32);
    }
    audit(&slots, root, &order);
    check_searches(&slots, &order);
    for handle in order.iter().copied().step_by(3) {
        slots[handle as usize].redelivered = true;
        changed(&mut slots, handle);
    }
    audit(&slots, root, &order);
    check_searches(&slots, &order);
}

#[test]
fn index_keeps_independent_owners_through_removal_and_slot_reuse() {
    let mut slots = vec![Record::default(); 257];
    let mut roots = [NONE; 4];
    let mut orders: [Vec<u32>; 4] = std::array::from_fn(|_| Vec::new());
    let mut free: Vec<u32> = (0..slots.len() as u32).collect();
    let mut random = 73_u64;
    for step in 0..20_000 {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        let owner = (random >> 32) as usize % orders.len();
        if (random & 7 < 4 || orders[owner].is_empty()) && !free.is_empty() {
            let handle = free.pop().unwrap();
            slots[handle as usize] = Record {
                finish: ((random >> 16) % 43) as f64 / 8.0,
                visible: ((random >> 8) % 29) as f64 / 8.0,
                redelivered: step % 11 == 0,
                ..Record::default()
            };
            let tail = orders[owner].last().copied().unwrap_or(NONE);
            append(&mut slots, &mut roots[owner], handle, tail);
            orders[owner].push(handle);
        } else if !orders[owner].is_empty() {
            let index = (random >> 17) as usize % orders[owner].len();
            let handle = orders[owner][index];
            if random & 7 == 6 {
                slots[handle as usize].redelivered = true;
                changed(&mut slots, handle);
            } else {
                remove(&mut slots, &mut roots[owner], handle);
                orders[owner].remove(index);
                free.push(handle);
            }
        }
        if step % 31 == 0 {
            for owner in 0..orders.len() {
                audit(&slots, roots[owner], &orders[owner]);
                check_searches(&slots, &orders[owner]);
            }
        }
    }
    for owner in 0..orders.len() {
        while let Some(handle) = orders[owner].pop() {
            remove(&mut slots, &mut roots[owner], handle);
        }
        assert_eq!(roots[owner], NONE);
    }
}

#[test]
fn maximum_index_has_fixed_storage_and_bounded_height() {
    assert_eq!(std::mem::size_of::<Node>(), 32);
    let mut slots = vec![Record::default(); 65_536];
    let mut root = NONE;
    let mut tail = NONE;
    let order: Vec<_> = (0..slots.len() as u32).collect();
    for handle in &order {
        slots[*handle as usize].finish = f64::from(*handle);
        slots[*handle as usize].visible = f64::from(*handle) + 1.0;
        append(&mut slots, &mut root, *handle, tail);
        tail = *handle;
    }
    audit(&slots, root, &order);
    for handle in order.iter().copied().step_by(2) {
        remove(&mut slots, &mut root, handle);
    }
    let remaining: Vec<_> = order.iter().copied().filter(|h| h % 2 == 1).collect();
    audit(&slots, root, &remaining);
    assert_eq!(find(&slots, 1, 0.0, Search::Finish), None);
    assert_eq!(find(&slots, 1, 32768.0, Search::Finish), Some(1));
    assert_eq!(find(&slots, 32769, 32768.0, Search::Finish), None);
    for handle in remaining {
        remove(&mut slots, &mut root, handle);
    }
    assert_eq!(root, NONE);
}
