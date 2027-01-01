//! Bound the cost of recording a slow projectile phase. Keep the first
//! eight distinct groups in simulation order; count further shots separately.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub(crate) struct Group {
    owner: u32,
    count: u32,
    fighter: [u8; 8],
    shot: [u8; 24],
    behaviour: [u8; 24],
}

#[derive(Default)]
#[repr(C)]
pub(crate) struct Volley {
    pub start: u64,
    pub tick: u64,
    pub elapsed: u64,
    count: u32,
    other: u32,
    groups: [Group; 8],
}

fn label<const N: usize>(text: &str) -> [u8; N] {
    let mut out = [0; N];
    let len = text.len().min(N - 1);
    out[..len].copy_from_slice(&text.as_bytes()[..len]);
    out
}

impl Volley {
    pub fn add(&mut self, owner: u32, fighter: &str, shot: &str, behaviour: &str) {
        self.count += 1;
        let fighter = label(fighter);
        let shot = label(shot);
        let behaviour = label(behaviour);
        for group in &mut self.groups {
            if group.count == 0 {
                *group = Group {
                    owner,
                    count: 1,
                    fighter,
                    shot,
                    behaviour,
                };
                return;
            }
            if group.owner == owner
                && group.fighter == fighter
                && group.shot == shot
                && group.behaviour == behaviour
            {
                group.count += 1;
                return;
            }
        }
        self.other += 1;
    }
}

#[cfg(test)]
#[test]
fn the_table_keeps_owners_separate_and_counts_overflow() {
    assert_eq!(std::mem::size_of::<Volley>(), 544);
    let mut row = Volley::default();
    assert_eq!((row.start, row.tick, row.elapsed), (0, 0, 0));
    for owner in 0..10 {
        row.add(owner, "pl0101", "special", "scattered_piece");
    }
    row.add(0, "pl0101", "special", "scattered_piece");
    row.add(0, "pl0101", "special", "another");
    assert_eq!((row.count, row.other), (12, 3));
    assert_eq!(row.groups[0].count, 2);
    assert_eq!(row.groups[1].count, 1);
    assert_eq!(label::<4>("a_long_name"), *b"a_l\0");
}
