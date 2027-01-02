use super::*;
use crate::unit::{AmmunitionState, UnitState, still_borg::STILL_BORG};
use capsule_content::definition::borg::combat::{AmmunitionDefinition, Reload};

fn setup(name: &str, text: &str, parts: &str) -> (ScriptEngine, CompiledRoutine, BorgDefinition, UnitScope) {
    let engine = ScriptEngine::new();
    let routine =
        CompiledRoutine::compile(&engine, &name.parse().unwrap(), &toml::from_str(text).unwrap()).unwrap();
    let borg: BorgDefinition = toml::from_str(&format!("{STILL_BORG}\n{parts}")).unwrap();
    let unit = UnitState {
        tempo: 1.,
        ..Default::default()
    };
    let value = rhai::serde::to_dynamic(&borg)
        .unwrap()
        .into_read_only()
        .into_shared();
    let scope = UnitScope::new(&engine, unit, value, Dynamic::UNIT);
    (engine, routine, borg, scope)
}

// Compare each accepted update with the script from the same starting
// pose. A declined update must leave the entire input untouched.
fn compare(
    engine: &ScriptEngine,
    routine: &CompiledRoutine,
    borg: &BorgDefinition,
    scope: &mut UnitScope,
) -> bool {
    let mut native = scope.clone();
    let used = routine.update.unwrap()(&mut native, borg).is_some();
    if used {
        routine.tick.apply(engine, scope).unwrap();
    }
    assert_eq!(scope.unit().part_changes, native.unit().part_changes);
    assert_eq!(scope.unit().joint_angles, native.unit().joint_angles);
    assert_eq!(scope.unit().shots, native.unit().shots);
    assert_eq!(scope.unit().calls, native.unit().calls);
    assert_eq!(scope.unit().double, native.unit().double);
    assert_eq!(scope.unit().missed_ammunition, native.unit().missed_ammunition);
    assert_eq!(
        scope.unit().layer().sequence.weapon,
        native.unit().layer().sequence.weapon
    );
    assert_eq!(format!("{:?}", scope.memory()), format!("{:?}", native.memory()));
    if !used {
        routine.tick.apply(engine, scope).unwrap();
    }
    used
}

#[test]
fn armour_appears_on_the_authored_tick_and_mixed_sets_fall_back() {
    for comes in ["appears", "falls"] {
        let (engine, routine, borg, mut s) = setup(
            "armour_parts",
            include_str!("../../../../../content/definitions/routines/armour_parts.toml"),
            &format!(
                r#"
            [parts.chest]
            part = 1
            joint = 8
            extra = {{ armour = {{ comes = "appears", delay = 0, growing = 6, stretch = 20.0 }} }}
            [parts.shin]
            part = 2
            joint = 9
            extra = {{ armour = {{ comes = "{comes}", delay = 3, growing = 6, stretch = 20.0 }} }}
            "#
            ),
        );
        routine.start.apply(&engine, &mut s).unwrap();
        s.unit_mut().tempo = 0.5;
        for tick in 1..=10 {
            assert_eq!(compare(&engine, &routine, &borg, &mut s), comes == "appears");
            if comes == "appears" {
                let sizes = &s.unit().part_changes;
                assert_eq!(sizes["chest"].size.unwrap().x, if tick >= 2 { 1. } else { 0. });
                assert_eq!(sizes["shin"].size.unwrap().x, if tick >= 6 { 1. } else { 0. });
            }
        }
    }
}

#[test]
fn fixed_saucer_angles_keep_the_live_pose_and_turning_joints_use_the_script() {
    for moving in [false, true] {
        let (engine, routine, borg, mut s) = setup(
            "turning_joints",
            include_str!("../../../../../content/definitions/routines/turning_joints.toml"),
            if moving {
                "[extra.turning_joints]\n8 = { by = [0.0, 11.25, 0.0] }"
            } else {
                "[extra.turning_joints]\n8 = { at = [-56.25, 135.0, 0.0] }"
            },
        );
        routine.start.apply(&engine, &mut s).unwrap();
        s.unit_mut().joint_angles.get_mut(&8).unwrap().y = 45.;
        assert_eq!(compare(&engine, &routine, &borg, &mut s), !moving);
        assert_eq!(s.unit().joint_angles[&8].y, if moving { 56.25 } else { 45. });
    }
}

#[test]
fn sabres_extend_independently_and_keep_their_aim_through_weapon_changes() {
    let (engine, routine, borg, mut s) = setup(
        "springing_sabres",
        include_str!("../../../../../content/definitions/routines/springing_sabres.toml"),
        r#"
        [parts.first]
        part = 1
        joint = 7
        extra = { sabre = { weapon = 1, hand = 1, long = 4, length = 2.0, unchanged_by = [255], aim = 1.5, large = 1.4, share = 0.3 } }
        [parts.second]
        part = 2
        joint = 8
        extra = { sabre = { weapon = 1, hand = 2, unchanged_by = [255], aim = 1.5, large = 1.4, share = 0.3 } }
        "#,
    );
    routine.start.apply(&engine, &mut s).unwrap();
    for (weapon, equipment, ticks) in [
        (0, 0, 2),
        (1, 5, 4),
        (255, 0, 2),
        (1, 3, 18),
        (1, 2, 5),
        (0, 0, 12),
    ] {
        s.unit_mut().body.sequence.weapon = weapon;
        s.unit_mut().body.sequence.equipment = equipment;
        for _ in 0..ticks {
            assert!(compare(&engine, &routine, &borg, &mut s));
        }
    }
}

#[test]
fn shield_returns_to_its_joint_after_the_throw_without_resetting_other_parts() {
    let (engine, routine, borg, mut s) = setup(
        "swung_shield",
        include_str!("../../../../../content/definitions/routines/swung_shield.toml"),
        r#"
        [parts.shield]
        part = 8
        joint = 7
        extra = { swung = { translation = [1.0, 2.0, 3.0], rotation = [0.0, 0.0, 45.0] } }
        "#,
    );
    routine.start.apply(&engine, &mut s).unwrap();
    s.unit_mut().part_changes.entry("blade".into()).or_default().frame = Some(3.);
    for (role, mark, lowered) in [
        ("idle", 0, false),
        ("special", -1, true),
        ("special", 0, true),
        ("idle", 0, false),
        ("special_in_air", -1, true),
        ("special_in_air", 1, false),
    ] {
        s.unit_mut().body.role = role.into();
        s.unit_mut().body.sequence.mark = mark;
        assert_eq!(compare(&engine, &routine, &borg, &mut s), role == "idle");
        assert_eq!(s.unit().part_changes.contains_key("shield"), lowered);
        assert_eq!(s.unit().part_changes["blade"].frame, Some(3.));
    }
}

#[test]
fn a_standing_double_keeps_its_direction_until_airborne_hurt() {
    let (engine, routine, borg, mut s) = setup(
        "standing_double",
        include_str!("../../../../../content/definitions/routines/standing_double.toml"),
        r#"
        [extra]
        double = { attack = "special_charged", stage = "double", joint = 0, ticks = 15, distance = 150.0, opacity = 0.4 }
        "#,
    );
    routine.start.apply(&engine, &mut s).unwrap();
    assert!(compare(&engine, &routine, &borg, &mut s));
    s.unit_mut().double = Some(crate::unit::UnitDouble {
        away: glam::Vec3::new(3., -2., 9.),
        opacity: 0.4,
    });
    s.remember("double_ticks", 13_f32.into());
    for _ in 0..4 {
        assert!(compare(&engine, &routine, &borg, &mut s));
    }
    s.unit_mut().body.stance = "hurt".into();
    s.unit_mut().grounded = true;
    assert!(compare(&engine, &routine, &borg, &mut s));
    assert!(s.unit().double.is_some());
    s.unit_mut().grounded = false;
    assert!(compare(&engine, &routine, &borg, &mut s));
    assert!(s.unit().double.is_none());
}

#[test]
fn wire_walk_keeps_the_recall_and_launch_ticks_scripted() {
    let (engine, routine, borg, mut s) = setup(
        "wire_walk",
        include_str!("../../../../../content/definitions/routines/wire_walk.toml"),
        "",
    );
    routine.start.apply(&engine, &mut s).unwrap();
    s.remember("recovery", 0_i64.into());
    s.unit_mut().ammunition.insert(
        "special".into(),
        AmmunitionState::new(AmmunitionDefinition {
            initial: 0,
            maximum: 1,
            reload: Reload::WhenEmpty,
            reload_ticks: 4,
        }),
    );
    for tick in 0..24 {
        if tick == 2 {
            s.unit_mut().launched.push("wire".into());
        } else if tick == 9 {
            s.unit_mut().launched.clear();
        }
        let press = matches!(tick, 1 | 3 | 5);
        s.input_mut().special_pressed = press;
        assert_eq!(compare(&engine, &routine, &borg, &mut s), !press);
        assert_eq!(s.memory()["is_climbing"].as_bool(), Ok((3..9).contains(&tick)));
    }
    assert_eq!(s.memory()["wire_wait"].as_int(), Ok(0));
    assert_eq!(s.unit().shots.len(), 1);
    assert_eq!(s.unit().calls.len(), 1);
    assert!(s.unit().missed_ammunition.contains("special"));
}

#[test]
fn usual_hand_tracks_weapon_or_attack_and_preserves_other_changes() {
    let text = include_str!("../../../../../content/definitions/routines/usual_hand.toml");
    for rule in ["weapons = [1, 3]", "between_attacks = true"] {
        let extra = format!("[parts.left_hand]\npart = 6\njoint = 1\n[extra.usual_hand]\n{rule}");
        let (engine, routine, borg, mut s) = setup("usual_hand", text, &extra);
        routine.start.apply(&engine, &mut s).unwrap();
        s.unit_mut().part_changes.entry("gun".into()).or_default().pace = Some(0.25);
        for (weapon, stance, upper) in [
            (1, "idle", false),
            (2, "shooting", false),
            (3, "running", true),
            (2, "running", false),
        ] {
            let u = s.unit_mut();
            u.body.sequence.weapon = weapon;
            u.body.stance = stance.into();
            u.upper = upper.then(|| crate::unit::LayerState {
                action: "planned_upper_shot".into(),
                ..Default::default()
            });
            assert!(compare(&engine, &routine, &borg, &mut s));
            assert_eq!(s.unit().part_changes["gun"].pace, Some(0.25));
        }
    }
    let changed = text.replace("!attacks", "attacks");
    assert!(setup("usual_hand", &changed, "").1.update.is_none());
}

#[test]
fn loaded_missile_springs_back_after_a_shot_and_freezes_when_stowed() {
    let (engine, routine, borg, mut s) = setup(
        "loaded_parts",
        include_str!("../../../../../content/definitions/routines/loaded_parts.toml"),
        r#"
        [parts.missile]
        part = 11
        joint = 7
        extra = { loaded = { weapon = 3, needs = "special", full = 1, shot = 2, empty = 3, aim = 1.5, large = 1.4, share = 0.3 } }
        "#,
    );
    routine.start.apply(&engine, &mut s).unwrap();
    s.unit_mut().ammunition.insert(
        "special".into(),
        AmmunitionState::new(AmmunitionDefinition {
            initial: 1,
            maximum: 1,
            reload: Reload::WhenEmpty,
            reload_ticks: 4,
        }),
    );
    let mut previous = 1_i64;
    for tick in 0..80 {
        let held = if (23..32).contains(&tick) { 1_i64 } else { 3 };
        let equipment = match tick {
            14 | 60 => 2_i64,
            32 => 3,
            _ => 1,
        };
        let named = matches!(tick, 0 | 14 | 23 | 32 | 44 | 60);
        let kept = rhai::Map::from([
            ("held".into(), held.into()),
            ("after".into(), previous.into()),
            ("equipment".into(), equipment.into()),
            ("is_named".into(), named.into()),
        ]);
        s.remember("kept_weapon", kept.into());
        s.unit_mut().ammunition.get_mut("special").unwrap().count = u32::from(!(60..66).contains(&tick));
        assert!(compare(&engine, &routine, &borg, &mut s));
        if matches!(tick, 0 | 14 | 32..=43 | 60..=65) {
            assert_eq!(s.unit().part_changes["missile"].size, Some(glam::Vec3::ZERO));
        }
        previous = held;
    }
}

#[test]
fn wire_waits_through_attacks_and_tracks_the_launched_end() {
    let (engine, routine, borg, mut s) = setup(
        "planted_wire",
        include_str!("../../../../../content/definitions/routines/planted_wire.toml"),
        r#"
        [extra.wire]
        shot = "wire"
        ammunition = "special"
        wait = 4
        "#,
    );
    routine.start.apply(&engine, &mut s).unwrap();
    s.remember("recovery", 0_i64.into());
    s.remember("wire_wait", 2_f32.into());
    s.unit_mut().tempo = 0.5;
    s.unit_mut().body.stance = "shooting".into();
    assert!(compare(&engine, &routine, &borg, &mut s));
    assert_eq!(s.memory()["wire_wait"].as_float(), Ok(2.));
    s.unit_mut().body.stance = "standing".into();
    s.unit_mut().body.role = "shot_charged_in_air".into();
    s.unit_mut().launched.push("wire".into());
    let start = rhai::Map::from([("calls".into(), "wire".into())]);
    s.remember("stage", rhai::Map::from([("start".into(), start.into())]).into());
    assert!(compare(&engine, &routine, &borg, &mut s));
    assert_eq!(s.memory()["wire_is_thrown"].as_bool(), Ok(true));
    s.unit_mut().body.role = "idle".into();
    assert!(compare(&engine, &routine, &borg, &mut s));
    assert_eq!(s.memory()["wire_wait"].as_float(), Ok(1.));
    s.unit_mut().launched.clear();
    assert!(compare(&engine, &routine, &borg, &mut s));
    assert_eq!(s.memory()["wire_is_thrown"].as_bool(), Ok(false));
    s.input_mut().special_pressed = true;
    s.remember("recovery", 1_i64.into());
    assert!(!compare(&engine, &routine, &borg, &mut s));
}

#[test]
fn a_reloaded_launcher_settles_only_between_attacks() {
    let (engine, routine, borg, mut s) = setup(
        "settling_joint",
        include_str!("../../../../../content/definitions/routines/settling_joint.toml"),
        r#"
        [extra.settling]
        shot = "special"
        joint = 3
        height = 5.625
        wave = 1170.0
        height_loss = 0.02
        wave_loss = 0.04
        "#,
    );
    s.unit_mut().ammunition.insert(
        "special".into(),
        AmmunitionState::new(AmmunitionDefinition {
            initial: 0,
            maximum: 1,
            reload: Reload::WhenEmpty,
            reload_ticks: 4,
        }),
    );
    s.unit_mut().joint_angles.insert(5, glam::Vec3::Y);
    routine.start.apply(&engine, &mut s).unwrap();
    for tick in 0..50 {
        let u = s.unit_mut();
        u.ammunition.get_mut("special").unwrap().count = u32::from(tick > 3);
        u.body.stance = if (3..7).contains(&tick) {
            "shooting"
        } else {
            "standing"
        }
        .into();
        u.tempo = if tick < 16 { 1. } else { 0.5 };
        assert!(compare(&engine, &routine, &borg, &mut s));
        assert_eq!(s.unit().joint_angles[&5], glam::Vec3::Y);
        if tick == 7 {
            assert!(s.unit().joint_angles[&3].x > 5.);
        }
    }
}

#[test]
fn treads_preserve_stride_sign_and_leave_the_down_cycle_to_the_script() {
    let (engine, routine, borg, mut s) = setup(
        "rolling_parts",
        include_str!("../../../../../content/definitions/routines/rolling_parts.toml"),
        r#"
        [parts.track]
        part = 1
        joint = 7
        [parts.track.extra.rolling]
        axis = 1
        share = -1.0
        least = 0.5
        greatest = 10.0
        faster = 1.5
        thrown = 0.0
        lying = { first = 0.0, ticks = 60, second = 16.0, length = 108 }
        "#,
    );
    routine.start.apply(&engine, &mut s).unwrap();
    for (stance, role, grounded, stride, expected) in [
        ("running", "run", true, 0.5, -0.5),
        ("running", "run", true, 0.4, 0.),
        ("standing", "idle", true, -10., 0.),
        ("stepping", "dash", true, 12., -15.),
        ("airborne", "fall", false, -3., 4.5),
        ("hurt", "hurt", false, -3., 0.),
        ("down", "downed", true, 3., 0.),
        ("running", "walk", true, -6., 6.),
    ] {
        let unit = s.unit_mut();
        unit.body.stance = stance.into();
        unit.body.role = role.into();
        unit.grounded = grounded;
        unit.measured.entry(7).or_default().stride = glam::Vec3::Y * stride;
        assert_eq!(compare(&engine, &routine, &borg, &mut s), stance != "down");
        assert_eq!(s.unit().part_changes["track"].pace, Some(expected));
    }
}

#[test]
fn swaying_legs_straighten_in_the_air_while_feelers_keep_turning() {
    let (engine, routine, borg, mut s) = setup(
        "swaying_parts",
        include_str!("../../../../../content/definitions/routines/swaying_parts.toml"),
        r#"
        [parts.legs]
        part = 1
        joint = 1
        extra = { sways = [{ axis = 1, speed = 14.0625, limit = 15.0, side = -1.0, walks = true }] }
        [parts.feeler]
        part = 2
        joint = 1
        rotation = [2.0, 1.0, 0.0]
        extra = { sways = [{ axis = 0, speed = 0.17578125, limit = 5.0, side = 1.0, walks = false }, { axis = 1, speed = 0.263671875, limit = 5.0, side = -1.0, walks = false }] }
        "#,
    );
    routine.start.apply(&engine, &mut s).unwrap();
    for tick in 0..160 {
        let unit = s.unit_mut();
        unit.tempo = if tick < 64 { 1. } else { 0.5 };
        unit.grounded = !(16..49).contains(&tick);
        unit.body.role = if tick < 40 {
            "run"
        } else if tick < 64 {
            "idle"
        } else {
            "walk"
        }
        .into();
        assert!(compare(&engine, &routine, &borg, &mut s));
        if !s.unit().grounded {
            assert_eq!(s.unit().part_changes["legs"].rotation, Some(glam::Vec3::ZERO));
        }
    }
}

#[test]
fn gliding_parts_reset_size_when_the_weapon_changes() {
    let (engine, routine, borg, mut s) = setup(
        "gliding_parts",
        include_str!("../../../../../content/definitions/routines/gliding_parts.toml"),
        r#"
        [parts.top]
        part = 1
        joint = 7
        [parts.top.extra.glides]
        weapon = 1
        equipment = 1
        share = 0.25
        to = [-100.0, 0.0, 0.0]
        sizes = [{weapons=[3], size=[0.5,0.5,0.5]}, {weapons=[3], size=[0.6,1.0,0.6]}]
        "#,
    );
    routine.start.apply(&engine, &mut s).unwrap();
    s.unit_mut().body.sequence.equipment = 1;
    for weapon in [1, 1, 3, 3, 1, 0] {
        s.unit_mut().body.sequence.weapon = weapon;
        assert!(compare(&engine, &routine, &borg, &mut s));
        let size = if weapon == 3 {
            glam::Vec3::new(0.6, 1., 0.6)
        } else {
            glam::Vec3::ONE
        };
        assert_eq!(s.unit().part_changes["top"].size, Some(size));
    }
}

#[test]
fn kept_weapons_distinguish_body_and_upper_actions_and_equipment_overrides() {
    let (engine, routine, borg, mut s) = setup(
        "kept_weapon",
        include_str!("../../../../../content/definitions/routines/kept_weapon.toml"),
        r#"
        [extra.kept_weapon]
        first = 2
        none = [0,255]
        others = [{weapon=1, equipment=4, number=4}, {weapon=5, equipment=1, number=6}]
        "#,
    );
    routine.start.apply(&engine, &mut s).unwrap();
    s.unit_mut().body.action = "idle".into();
    for above in [false, true, false] {
        let unit = s.unit_mut();
        unit.acts_with_upper = above;
        unit.upper = above.then(|| crate::unit::LayerState {
            action: "planned_upper_shot".into(),
            ..Default::default()
        });
        for (weapon, equipment, expected) in [(1, 4, 4), (4, 4, 4), (0, 0, 4), (5, 1, 6), (255, 1, 6)] {
            let seq = &mut s.unit_mut().layer_mut().sequence;
            seq.weapon = weapon;
            seq.equipment = equipment;
            assert!(compare(&engine, &routine, &borg, &mut s));
            assert_eq!(s.unit().layer().sequence.weapon, expected);
        }
    }
}

#[test]
fn blades_turn_change_hands_and_rejoin_after_a_scripted_reload() {
    let (engine, routine, borg, mut s) = setup(
        "ring_of_blades",
        include_str!("../../../../../content/definitions/routines/ring_of_blades.toml"),
        r#"
        [parts]
        left = {part = 1, joint = 1}
        right = {part = 2, joint = 1}
        [extra.ring]
        blades = ["left", "right"]
        ammunition = "special"
        hands = [{weapon=1, equipment=1, joint=7}, {weapon=2, equipment=1, joint=11}]
        turning = 2730
        place = 73728
        spinning = 5461
        returning_ticks = 4.0
        springing_ticks = 3.0
        growing_ticks = 2.0
        growing = 0.5
        longest = 1.3
        shrinking = 0.3
        "#,
    );
    s.unit_mut().ammunition.insert(
        "special".into(),
        AmmunitionState::new(AmmunitionDefinition {
            initial: 2,
            maximum: 2,
            reload: Reload::WhenEmpty,
            reload_ticks: 4,
        }),
    );
    routine.start.apply(&engine, &mut s).unwrap();
    for tick in 0..48 {
        let u = s.unit_mut();
        let ammo = u.ammunition.get_mut("special").unwrap();
        ammo.count = match tick {
            0..=2 | 40.. => 2,
            3..=35 => 1,
            _ => 0,
        };
        ammo.reload_ticks = if ammo.count == 0 { (tick - 36) as f32 } else { 0. };
        u.body.sequence.weapon = if tick == 1 {
            1
        } else if tick == 2 {
            2
        } else {
            0
        };
        u.body.sequence.equipment = 1;
        let used = compare(&engine, &routine, &borg, &mut s);
        if tick < 36 || tick > 40 {
            assert!(used, "{tick}");
        }
        if tick == 36 {
            assert!(!used);
        }
    }
}

#[test]
fn returning_parts_keep_the_previous_rotation_when_the_spin_ends() {
    let (engine, routine, borg, mut s) = setup(
        "springing_returns",
        include_str!("../../../../../content/definitions/routines/springing_returns.toml"),
        r#"
        [parts.axe]
        part = 1
        joint = 2
        rotation = [0.0, 0.0, 12.0]
        extra = {springs_back = {aim=1.8, share=0.3, large=1.7, whole=1.1, spin=-36.0, away={role="shot", stage="throw"}}}
        "#,
    );
    routine.start.apply(&engine, &mut s).unwrap();
    s.remember("stage", rhai::Map::from([("name".into(), "throw".into())]).into());
    for tick in 0..52 {
        if tick == 1 {
            s.unit_mut().lose_part("axe".into());
        }
        if tick == 4 {
            s.unit_mut().regain_part("axe");
        }
        s.unit_mut().body.role = if tick == 28 { "shot_charged" } else { "idle" }.into();
        assert!(compare(&engine, &routine, &borg, &mut s));
    }
}

#[test]
fn a_missing_turn_row_does_not_commit_an_earlier_part() {
    let (engine, routine, borg, mut s) = setup(
        "drawn_weapons",
        include_str!("../../../../../content/definitions/routines/drawn_weapons.toml"),
        r#"
        [parts]
        left = {part=1, joint=2, extra={turns={axis=2,first=0,width=2,angle=0,step=1,rows=[80.0, 3.0, 10.0, 1.0]}}}
        right = {part=2, joint=3, extra={turns={axis=2,first=0,width=2,angle=0,step=1,is_reversed=true,rows=[80.0, 3.0]}}}
        "#,
    );
    routine.start.apply(&engine, &mut s).unwrap();
    for _ in 0..4 {
        assert!(compare(&engine, &routine, &borg, &mut s));
    }
    let before = s.unit().part_changes.clone();
    s.unit_mut().body.sequence.equipment = 1;
    assert!(routine.update.unwrap()(&mut s, &borg).is_none());
    assert_eq!(s.unit().part_changes, before);
}
