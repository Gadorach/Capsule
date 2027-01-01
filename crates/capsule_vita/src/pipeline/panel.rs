//! Single-view battle panel. Advance the counters with the simulation so a
//! skipped display snapshot cannot lose a hit, reload or empty-weapon event.
use capsule_content::definition::borg::combat::Reload;
use capsule_simulation::{
    angle::Heading,
    battle::{Battle, BattleEvent, BattleUnit},
    unit::UnitId,
};
use glam::{Vec3, Vec3Swizzles};

#[derive(Clone, Copy, Default)]
pub struct Meter {
    pub value: u32,
    pub shown: u32,
    pub maximum: f32,
    pace: u32,
}

impl Meter {
    fn update(&mut self, amount: f32, full: f32, slow_gap: u32) {
        let value = amount.max(0.) as u32;
        if self.maximum == 0. {
            self.shown = value;
        } else if self.value != value {
            let gap = self.shown.abs_diff(value);
            self.pace = if gap > slow_gap { gap / slow_gap + 1 } else { 1 };
        }
        self.maximum = full;
        self.value = value;
        if self.shown > value {
            self.shown -= self.pace.min(self.shown - value);
        } else {
            self.shown += self.pace.min(value - self.shown);
        }
    }

    pub fn left(self) -> f32 {
        (self.value as f32 / self.maximum.max(1.)).clamp(0., 1.)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Weapon {
    pub visible: bool,
    pub count: Option<u32>,
    pub used: f32,
    pub charge: Option<f32>,
    pub empty_ticks: u32,
    pub angle: f32,
    turning: u8,
    step: f32,
}

impl Weapon {
    fn update(&mut self, player: &BattleUnit, buttons: &[&str]) {
        let borg = &player.profile().borg;
        self.charge = buttons.iter().find_map(|&name| {
            let full = borg.weapons.get(name)?.charge?;
            let charges = player.memory("charges")?.as_map_ref().ok()?;
            let charge = charges.get(name)?.as_map_ref().ok()?;
            Some((charge.get("gathered")?.as_float().ok()? / full).clamp(0., 1.))
        });
        self.visible = self.charge.is_some();
        for &name in buttons {
            let Some(weapon) = borg.weapons.get(name) else {
                continue;
            };
            if let Some(ammo) = player
                .state()
                .ammunition
                .get(name)
                .filter(|a| a.definition.maximum > 0)
            {
                self.visible = true;
                let reload = ammo.reload_ticks / ammo.definition.reload_ticks.max(1) as f32;
                let empty_reload = ammo.definition.reload == Reload::WhenEmpty;
                self.used = if empty_reload && ammo.count == 0 {
                    1. - reload
                } else {
                    1. - (ammo.count as f32 + reload) / ammo.definition.maximum as f32
                }
                .clamp(0., 1.);
                if self.count.is_some_and(|old| ammo.count < old) {
                    self.turning = 10;
                }
                self.count = Some(ammo.count);
                self.empty_ticks = if ammo.count == 0 && !(empty_reload && self.turning > 0) {
                    self.empty_ticks.saturating_add(1)
                } else {
                    0
                };
                if self.turning > 0 {
                    self.turning -= 1;
                    self.step = 22.5;
                } else if reload > 0. {
                    self.step = -22.5;
                } else if self.angle == 0. {
                    self.step = 0.;
                }
                self.angle = (self.angle + self.step) % 360.;
                return;
            }
            if weapon.is_usable {
                self.visible = true;
                break;
            }
        }
        self.count = None;
    }
}

#[derive(Clone, Copy)]
pub struct Mark {
    pub point: Vec3,
    pub piece: usize,
    pub safe: bool,
    pub near: bool,
    pub health: Option<f32>,
}

#[derive(Clone, Copy, Default)]
pub struct Threat {
    pub kind: u8,
    pub age: u32,
}

impl Threat {
    fn update(&mut self, kind: u8) {
        if self.kind != kind && (kind > self.kind || self.age >= 30) {
            self.kind = kind;
            self.age = 0;
        } else {
            self.age = self.age.saturating_add(1);
        }
    }
}

#[derive(Clone, Default)]
pub struct Panel {
    pub reserve: Option<Reserve>,
    pub energy: [Meter; 2],
    pub health: Meter,
    pub spin: f32,
    pub burst: f32,
    pub wheel: f32,
    wheel_ticks: u8,
    pub timer: Option<(u32, u32)>,
    pub weapons: [Weapon; 2],
    pub alerts: [u8; 2],
    pub combos: [(u32, u8); 2],
    pub boost: Option<f32>,
    pub jumps: (u32, u32, u8),
    pub threats: [Threat; 4],
    pub marks: Vec<Mark>,
    pub active: bool,
    pub ticks: u32,
    pub finish_ticks: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reserve {
    pub icon: Option<usize>,
    pub arrows: bool,
}

impl Panel {
    // The last hit stays in Battle until the replay advances. Keep animating
    // the gauges without counting the same hit or sound request a second time.
    pub fn finish(&mut self, battle: &Battle, player: Option<UnitId>, view: Heading, tick: u32) {
        self.finish_ticks = tick;
        self.advance(battle, player, view);
    }

    pub(super) fn advance(&mut self, battle: &Battle, player: Option<UnitId>, view: Heading) {
        self.ticks = self.ticks.saturating_add(1);
        self.marks.clear();
        for (i, meter) in self.energy.iter_mut().enumerate() {
            if let Some(team) = battle.teams().get(&i).filter(|t| t.has_energy) {
                meter.update(team.energy, team.full_energy, 60);
            }
        }
        self.timer = battle
            .clock()
            .map(|clock| (clock.ticks, self.timer.map_or(clock.ticks, |(_, full)| full)));
        self.active = false;
        self.reserve = None;
        let Some(id) = player else {
            return;
        };
        let Some(unit) = battle.unit(id) else { return };
        let state = unit.state();
        self.active = true;
        // The chosen index is relative to the surviving bench, not the
        // original force. The outgoing fighter can become a reserve too.
        if let Some(chosen) = battle.chosen(id)
            && let Some(next) = battle.waiting(id).nth(chosen)
        {
            self.reserve = Some(Reserve {
                icon: next.profile.borg.icon.as_ref().map(|picture| picture.piece),
                arrows: self.ticks % 70 < 50,
            });
        }
        self.health.update(state.health, state.maximum_health, 30);
        let left = self.health.left();
        if left < 1. {
            self.spin = (self.spin + 360. / ((240. * left).floor() + 8.)) % 360.;
        }
        let movement = &unit.profile().borg.movement;
        self.boost = movement
            .boost
            .until_empty
            .then(|| (1. - state.gauge / movement.gauge.maximum.max(1) as f32).clamp(0., 1.));
        let used = state.air_jumps.max(0) as u32;
        self.jumps = (
            movement.air_jump.maximum,
            used,
            if self.jumps.1 != used {
                29
            } else {
                self.jumps.2.saturating_sub(1)
            },
        );
        if let Some(team) = battle.teams().get(&state.team) {
            let burst = (team.burst.gathered / team.burst.full.max(1.)).clamp(0., 1.);
            if self.burst != burst {
                self.wheel_ticks = 30;
            }
            self.burst = burst;
            if burst >= 1. || self.wheel_ticks > 0 {
                self.wheel = (self.wheel + if burst >= 1. { -11.25 } else { 11.25 }) % 360.;
                self.wheel_ticks = self.wheel_ticks.saturating_sub(1);
            }
        }
        self.weapons[0].update(unit, &["shot", "near"]);
        self.weapons[1].update(unit, &["special"]);
        for ticks in &mut self.alerts {
            *ticks = ticks.saturating_sub(1);
        }
        if self.finish_ticks == 0 {
            for event in battle.events() {
                if let BattleEvent::OutOfAmmunition { unit, ammunition } = event
                    && *unit == id
                    && let Some(i) = ["shot", "special"].iter().position(|&a| a == ammunition)
                    && self.alerts[i] == 0
                {
                    self.alerts[i] = 60;
                }
            }
        }
        for (count, wait) in &mut self.combos {
            if *wait == 0 {
                *count = 0;
            } else {
                *wait -= 1;
            }
        }
        if self.finish_ticks == 0 {
            for hit in battle.hits().iter().filter(|h| h.attacker == id && h.counts()) {
                let row = &mut self.combos[usize::from(hit.is_ally)];
                *row = ((row.0 + 1).min(999), 60);
            }
        }
        self.warnings(battle, id, unit, view);
        self.aim(battle, id, unit, true);
    }

    fn warnings(&mut self, battle: &Battle, id: UnitId, unit: &BattleUnit, view: Heading) {
        let state = unit.state();
        let mut sides = [0; 4];
        let side = |point: Vec3| {
            let angle = view.turn_to(Heading::of((point - state.position).xz()));
            if angle.abs() <= 56.25 {
                0
            } else if angle.abs() > 123.75 {
                2
            } else if angle > 0. {
                1
            } else {
                3
            }
        };
        for (other_id, other) in battle.units() {
            let o = other.state();
            if other_id == id || o.is_gone || o.is_defeated {
                continue;
            }
            if o.team == state.team {
                let following = battle.units().filter(|(_, u)| {
                    !u.state().is_gone
                        && !u.state().is_defeated
                        && u.state().team == state.team
                        && u.state().target.and_then(|t| t.as_unit()) == Some(other_id)
                });
                let mut hide = false;
                for (_, u) in following {
                    hide = !u.profile().borg.helps_allies;
                    if !hide {
                        break;
                    }
                }
                if !hide {
                    self.marks.push(Mark {
                        point: o.position,
                        piece: 56,
                        safe: false,
                        near: false,
                        health: None,
                    });
                }
                self.aim(battle, other_id, other, false);
            } else if o.target.and_then(|t| t.as_unit()) == Some(id) {
                sides[side(o.position)] = 1;
            }
        }
        for shot in battle.projectiles().iter().filter(|s| s.target() == Some(id)) {
            let way = state.position - shot.position;
            if way.dot(shot.direction) >= 0.8660254 * way.length() {
                sides[side(shot.position)] = 2;
            }
        }
        if state.conditions.keys().any(|k| k.as_str() == "dizzy") {
            sides.swap(1, 3);
        }
        for (arrow, kind) in self.threats.iter_mut().zip(sides) {
            arrow.update(kind);
        }
    }

    fn aim(&mut self, battle: &Battle, id: UnitId, unit: &BattleUnit, own: bool) {
        let s = unit.state();
        let Some(target) = s.target else { return };
        let Some(point) = battle.place_aimed_at(id) else {
            return;
        };
        let (team, safe, hp, max) = if let Some(u) = target.as_unit().and_then(|id| battle.unit(id)) {
            let t = u.state();
            (t.team, t.is_safe() || t.is_defeated, t.health, t.maximum_health)
        } else if let Some(shot) = battle.thing_aimed_at(id) {
            let hp = shot.health().unwrap_or_default();
            (
                shot.team(),
                hp <= 0.,
                hp,
                shot.definition().and_then(|d| d.health).unwrap_or_default(),
            )
        } else {
            return;
        };
        let friend = team == s.team;
        if !own && friend {
            return;
        }
        let gap = target.point.distance(target.origin);
        let near = gap
            <= match s.body.stance.as_str() {
                "airborne" => s.ranges.near_in_air,
                "boosting" => s.ranges.near_in_boost,
                _ => s.ranges.near,
            };
        let far = !near && gap > if friend { s.ranges.aid } else { s.ranges.shot };
        let piece = if !own {
            53 + usize::from(far)
        } else if !friend {
            48 + usize::from(far)
        } else if unit.profile().borg.helps_allies {
            51 + usize::from(far)
        } else {
            55
        };
        self.marks.push(Mark {
            point,
            piece,
            safe: safe && piece != 55,
            near: own && near && !friend,
            health: own.then_some((hp / max.max(1.)).clamp(0., 1.)),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{Context, Result};
    use capsule_simulation::{battle::BattleEvent, input::UnitCommand};

    #[test]
    fn damage_changes_the_bar_before_the_number_catches_up() {
        let mut meter = Meter::default();
        meter.update(350., 350., 30);
        assert_eq!(meter.shown, 350);
        meter.update(175., 350., 30);
        assert_eq!(meter.left(), 0.5);
        assert_eq!(meter.shown, 344);
        for _ in 0..30 {
            meter.update(175., 350., 30);
        }
        assert_eq!(meter.shown, 175);
    }

    #[test]
    fn an_incoming_shot_overrides_an_aim_warning() {
        let mut arrow = Threat::default();
        arrow.update(1);
        arrow.update(2);
        arrow.update(1);
        assert_eq!(arrow.kind, 2);
        for _ in 0..30 {
            arrow.update(0);
        }
        assert_eq!(arrow.kind, 0);
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn beam_target_turns_yellow_on_landing_and_red_when_standing() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let game = crate::game::Game::load(crate::paths(disc.into(), content), std::path::Path::new(&cache))?;
        let mut choice = game.defaults();
        choice.player = game
            .roster
            .iter()
            .position(|id| id.as_str() == "pl062a")
            .context("G BLACK")?;
        choice.mission = Some(0);
        for native in [false, true] {
            let mut scene = game.start_with_updates(choice, 284_857_219, native)?;
            let mut panel = Panel::default();
            // The second wave survives a beam, rolls, then gets back up.
            for tick in 1..=979 {
                scene.tick(UnitCommand {
                    special: (tick - 1) % 300 < 165,
                    ..Default::default()
                })?;
                panel.advance(&scene.battle, scene.player(), scene.view);
                let role = match tick {
                    911 => "knockdown",
                    912 => "downed",
                    913..=951 => "roll",
                    952..=978 => "get_up",
                    979 => "idle",
                    _ => continue,
                };
                let player = scene
                    .battle
                    .unit(scene.player().context("player")?)
                    .context("fighter")?;
                let id = player
                    .state()
                    .target
                    .and_then(|target| target.as_unit())
                    .context("target")?;
                let victim = scene.battle.unit(id).context("victim")?.state();
                let mark = panel
                    .marks
                    .iter()
                    .find(|m| m.health.is_some())
                    .context("reticle")?;
                assert_eq!(victim.body.role.as_str(), role, "tick {tick}");
                assert_eq!(victim.health, 30.);
                assert_eq!(victim.is_safe(), (912..979).contains(&tick), "tick {tick}");
                assert_eq!(mark.safe, victim.is_safe(), "tick {tick}");
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn charged_special_and_late_reinforcements_follow_the_battle() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let game = crate::game::Game::load(crate::paths(disc.into(), content), std::path::Path::new(&cache))?;
        let mut choice = game.defaults();
        choice.player = game
            .roster
            .iter()
            .position(|id| id.as_str() == "pl062a")
            .context("G BLACK")?;
        choice.mission = Some(0);
        let mut scene = game.start(choice, 31_330_681)?;
        let mut reference = game.start_with_updates(choice, 31_330_681, false)?;
        let mut panel = Panel::default();
        let mut arrivals = 0;
        let mut charged = false;
        let mut combo = false;
        let mut marked = false;
        let mut tracked = 0;
        for i in 0..1800 {
            let command = UnitCommand {
                special: i % 300 < 165,
                ..Default::default()
            };
            scene.tick(command)?;
            reference.tick(command)?;
            panel.advance(&scene.battle, scene.player(), scene.view);
            charged |= panel.weapons[1].charge == Some(1.);
            combo |= panel.combos[0].0 > 1;
            marked |= panel.marks.iter().any(|m| m.health.is_some());
            if let Some(mark) = panel.marks.iter().find(|m| m.health.is_some()) {
                use glam::camera::rh::{proj::opengl, view};
                let eye = scene.camera.eye;
                let projection = opengl::perspective(49f32.to_radians(), 960. / 544., 8., 100000.)
                    * view::look_at_mat4(eye, scene.camera.focus, Vec3::Y);
                let point = scene.battle.unit(scene.player().unwrap()).unwrap().target_point();
                // Ignore the horizontal pan to a new target behind the player.
                if (mark.point - point).dot(scene.view.vector()) >= 0. {
                    let clip = projection * mark.point.extend(1.);
                    assert!(clip.w > 0. && clip.y.abs() < 0.55 * clip.w, "tick {i}: {clip:?}");
                    tracked += 1;
                }
            }
            assert_eq!(scene.battle.events(), reference.battle.events());
            for e in scene.battle.events() {
                if let BattleEvent::Arrived { unit } = e {
                    let fighter = scene.battle.unit(*unit).context("wave unit")?;
                    let key = crate::game::appearance(fighter).context("wave appearance")?;
                    assert!(scene.models.contains_key(key), "{key} was not prepared");
                    arrivals += 1;
                    assert_eq!(scene.battle.digest(), reference.battle.digest());
                }
            }
            if scene.battle.outcome().is_some() {
                break;
            }
        }
        assert_eq!(scene.battle.digest(), reference.battle.digest());
        assert_eq!(arrivals, 4);
        assert!(tracked > 300);
        assert!(
            charged && combo && marked,
            "charge={charged}, combo={combo}, marked={marked}"
        );
        Ok(())
    }
}
