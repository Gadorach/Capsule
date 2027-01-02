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

#[repr(C)]
pub(crate) struct Contact {
    start: u64,
    tick: u64,
    response_us: u64,
    flags: u64,
    hp_before: f32,
    hp_after: f32,
    recoil: f32,
    point: [f32; 3],
    fighter: [u8; 8],
    target: [u8; 8],
    shot: [u8; 24],
    number: u64,
    start_point: [f32; 3],
    end_point: [f32; 3],
}

#[cfg(vita_debugger)]
impl Contact {
    pub fn measure(
        (start, position, health): (u64, glam::Vec3, f32),
        tick: u64,
        shot: &capsule_simulation::battle::Projectile,
        victim: &capsule_simulation::battle::BattleUnit,
        hit: &capsule_simulation::unit::HitReport,
    ) -> Self {
        let response_us = super::micros().saturating_sub(start);
        // A held ray can use a regular model instead of a beam piece.
        // Its position stays on the emitter even if the far end moves.
        let tip = shot.ray_tip();
        let beam = tip.is_some() || shot.definition().is_some_and(|s| s.beam.is_some());
        Self {
            start,
            tick,
            response_us,
            flags: u64::from(hit.is_guarded)
                | (u64::from(hit.is_shielded) << 1)
                | (u64::from(beam) << 2)
                | (u64::from(tip.is_some()) << 3)
                | (u64::from(hit.strike.pierces) << 4),
            hp_before: health,
            hp_after: victim.state().health,
            recoil: position.distance(shot.position),
            point: hit.contact.into(),
            fighter: label(shot.profile().id.as_str()),
            target: label(victim.profile().id.as_str()),
            shot: label(shot.name.as_str()),
            number: shot.number,
            start_point: if tip.is_some() {
                shot.position
            } else {
                shot.previous
            }
            .into(),
            end_point: tip.unwrap_or(shot.position).into(),
        }
    }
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
    assert_eq!(std::mem::size_of::<Contact>(), 128);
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
