//! Local Versus compatibility exercise. Only export the stock that the
//! multiplayer force chooser reads. All input here is in-memory test data.
use super::*;
use crate::campaign::Campaign;
use serde_json::{Value, json};
use std::collections::BTreeMap;

// Give the desktop scripts a read-only stand-in for the screen's definition
// tables. Let the actual scripts resolve instance numbers, costs and spares.
fn brought(game: &Game, campaign: &Value, limit: u32) -> Result<Value> {
    let mut borgs = BTreeMap::new();
    for id in campaign["owned"]
        .as_array()
        .unwrap()
        .iter()
        .chain(campaign["stored"].as_array().unwrap())
    {
        let name = id["borg"].as_str().context("Missing borg")?;
        let borg = game.index.borg(&name.parse()?)?;
        borgs.insert(name, json!({"energy_cost": borg.energy_cost}));
    }
    let ids = borgs.keys().copied().collect::<Vec<_>>();
    borgs.insert("ids", json!(ids));
    let screen = json!({
        "borgs": borgs, "commanders": {"ids":[]}, "prizes": [],
        "tables": {"stock": game.table("stock")?.values},
    });
    let mut scope = rhai::Scope::new();
    scope.push_dynamic("screen", serde_json::from_value(screen)?);
    scope.push_dynamic("stock", serde_json::from_value(campaign.clone())?);
    scope.push("limit", i64::from(limit));
    let script = concat!(
        include_str!("../../../../content/definitions/scripts/stock_rules.rhai"),
        "\n",
        include_str!("../../../../content/definitions/scripts/brought_files.rhai"),
        r#"
            fn definitions(name) { this[name] }
            fn used_part(name) { name }
            let file = brought_file(screen, stock);
            file.paid = brought_paid(file.forces[0].units, limit, [1, 1]);
            file
        "#
    );
    let file = rhai::Engine::new()
        .eval_with_scope::<rhai::Dynamic>(&mut scope, script)
        .map_err(|e| anyhow::anyhow!("Desktop force chooser: {e}"))?;
    Ok(serde_json::to_value(file)?)
}

#[test]
#[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
fn desktop_versus_reads_a_reordered_vita_force_with_duplicate_borgs() -> Result<()> {
    let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
    let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
    let game = Game::load(
        crate::paths(disc.into(), "../../content"),
        std::path::Path::new(&cache),
    )?;
    let mut story = Campaign::new(&game, 71)?;
    story.name = "Test".into();
    let stock = &mut story.stock;
    let mut copy = stock.units[1].clone();
    copy.level = 2;
    copy.experience = 25;
    stock.units.push(copy);
    stock.box_ids.insert(0, 3);
    stock.disband();
    assert!(stock.transfer(false, 1)); // G RED in storage, available as spare.
    assert!(stock.insert(1, 0) && stock.insert(3, 1) && stock.insert(2, 2));
    stock.forces[0].name = "Duplicates".into();
    assert!(stock.copy_force());
    let limit = stock.units[1].cost;
    let expected = stock.paid(limit).len();
    let cost = stock.cost();
    let file = story.versus_file(&game)?;
    let saved = BTreeMap::from([("campaign".to_owned(), &file)]);
    let outgoing = capsule_network::room::RoomOffer {
        seed: 1,
        edition: game.library.assets.disc().image.game_id().to_owned(),
        voices: capsule_content::library::VoiceLengths::default(),
        saved,
        gifts: vec![],
        prizes: vec![],
        note: Default::default(),
    };
    let packed = outgoing.pack()?;
    let offer = Offer::unpack(&packed)?;
    type DesktopOffer = capsule_network::room::RoomOffer<
        capsule_content::library::VoiceLengths,
        capsule_screen::saved::SavedData,
    >;
    let desktop = DesktopOffer::unpack(&packed)?;
    let read = Offer::unpack(&desktop.pack()?)?;
    let snapshot = |packet: &Offer| -> Result<u64> {
        let parts: rhai::Dynamic = serde_json::from_value(serde_json::to_value(&packet.saved)?)?;
        Ok(capsule_simulation::script::SessionDigest::opening(
            &rhai::Dynamic::from_map(rhai::Map::new()),
            0,
            [parts.cast::<rhai::Map>(), rhai::Map::new()],
        ))
    };
    assert_eq!(snapshot(&offer)?, snapshot(&read)?);
    let mut changed = read.clone();
    changed.saved.get_mut("campaign").unwrap()["forces"][0]["units"] = json!([4, 2, 3]);
    assert_ne!(snapshot(&offer)?, snapshot(&changed)?);
    let campaign = &read.saved["campaign"];
    for field in ["missions", "unplaced", "records", "rng", "crystals"] {
        assert!(campaign.get(field).is_none());
    }
    let file = brought(&game, campaign, limit)?;
    assert_eq!(file["name"], "Test");
    assert_eq!(file["spare"]["borg"], "pl0615");
    assert_eq!(file["owned"].as_array().unwrap().len(), 3);
    assert_eq!(file["forces"].as_array().unwrap().len(), 2);
    assert_eq!(file["forces"][0]["name"], "Duplicates");
    assert_eq!(file["forces"][0]["cost"], cost);
    assert_eq!(file["forces"][0]["units"], file["forces"][1]["units"]);
    assert_eq!(file["forces"][0]["units"][0]["level"], 0);
    assert_eq!(file["forces"][0]["units"][1]["level"], 2);
    assert_eq!(file["paid"], expected);
    let mut setup = crate::game::versus::Setup::new(&game, story.versus_file(&game)?)?;
    setup.selected = [Some(0), Some(1)];
    setup.energy = [limit, cost];
    setup.time = 1;
    assert_eq!(setup.paid(0).len(), expected);
    assert_eq!(setup.paid(1).len(), 3);
    let plan = setup.plan(&game, 77)?;
    assert_eq!(plan.ending.time, Some(18000));
    assert_eq!(plan.obstacles, Some(3));
    assert_eq!(plan.teams[0].commanders[0].squad.len(), expected);
    let enemy = &plan.teams[1].commanders[0].squad;
    assert_eq!(enemy[0].level, Some(0));
    assert_eq!(enemy[1].level, Some(2));
    let mut scene = game.deploy(plan, 77, true)?;
    scene.tick(UnitCommand::default())?;
    assert_eq!(scene.battle.units().count(), 2);
    compare_plans(&game, &file, &mut setup)?;
    Ok(())
}

// Run the desktop planner against the same file, controller order, stage
// vote, CPU choices and random sequence as the handheld.
fn compare_plans(game: &Game, file: &Value, setup: &mut crate::game::versus::Setup) -> Result<()> {
    let mut stages = serde_json::Map::new();
    for (id, stage) in &game.library.stages {
        let mut record = json!({"number": stage.number});
        if !stage.by_time.is_empty() {
            record["by_time"] = json!(stage.by_time);
        }
        stages.insert(id.to_string(), record);
    }
    let ids = stages.keys().cloned().collect::<Vec<_>>();
    stages.insert("ids".into(), json!(ids));
    let screen = json!({
        "stages": stages,
        "tables": {
            "versus_stages": {"rows":game.table("versus_stages")?.rows},
            "versus_starts": {"rows":game.table("versus_starts")?.rows},
            "versus_times": {"rows":game.table("versus_times")?.rows},
        }
    });
    let settings: toml::Table = toml::from_str(include_str!(
        "../../../../content/definitions/screens/versus.toml"
    ))?;
    let values = serde_json::to_value(&settings["values"])?;
    let mut engine = rhai::Engine::new();
    engine.register_fn("random", |map: &mut rhai::Map, count: i64| {
        map.get_mut("rng")
            .unwrap()
            .write_lock::<fastrand::Rng>()
            .unwrap()
            .i64(0..count.max(1))
    });
    let script = engine.compile(concat!(
        include_str!("../../../../content/definitions/scripts/battle_names.rhai"),
        "\n",
        include_str!("../../../../content/definitions/scripts/battle_starts.rhai"),
        "\n",
        include_str!("../../../../content/definitions/scripts/brought_files.rhai"),
        "\n",
        include_str!("../../../../content/definitions/scripts/versus_files.rhai"),
        "\n",
        include_str!("../../../../content/definitions/scripts/versus_rules.rhai"),
        "\n",
        include_str!("../../../../content/definitions/scripts/versus_forces.rhai"),
        "\n",
        include_str!("../../../../content/definitions/scripts/versus_deployment.rhai"),
        "\n",
        r#"
        fn definitions(name) { this[name] }
        let files = [file];
        let list = versus_stages(files, screen.tables.versus_stages.rows);
        let votes = list.map(|stage| 0);
        votes[chosen] = 1;
        let state = #{
            setup: #{rules: rules}, rules: rules,
            players: players,
            brought: files, choices: choices, stages: list, votes: votes,
        };
        #{plan: state.versus_plan(screen, values), limits: versus_energies(files), stages: list}
        "#
    ))?;
    for i in 0..72 {
        let seed = 0x1_0000_0000 + i as u64;
        setup.stage = (i % 3 != 0).then_some(i % setup.stages.len());
        setup.selected = [(i & 1 == 0).then_some(0), (i & 2 == 0).then_some(1)];
        setup.time = i % 4;
        setup.energy = [setup.limits[(i / 4) % 2], setup.limits[(i / 8) % 2]];
        let mut scope = rhai::Scope::new();
        let mut screen = serde_json::from_value::<rhai::Dynamic>(screen.clone())?.cast::<rhai::Map>();
        screen.insert(
            "rng".into(),
            rhai::Dynamic::from(fastrand::Rng::with_seed(seed)).into_shared(),
        );
        scope.push("screen", screen);
        scope.push("chosen", setup.stage.unwrap_or(setup.stages.len()) as i64);
        let rules = json!({"energies":setup.energy, "time":setup.time});
        let mut seats = crate::game::versus::Seats::default();
        if i < 24 {
            seats.closed = [false, false, true, true];
        } else {
            // Move across several opponents. The computer displaced
            // by each move keeps its controller number.
            for seat in [2, 1, 3, 0].into_iter().take(i % 4 + 1) {
                assert!(seats.move_to(seat));
            }
            if i >= 48 {
                assert!(seats.toggle(seats.player ^ 2));
            }
        }
        seats.forces = [
            setup.selected[0],
            setup.selected[1],
            setup.selected[1],
            setup.selected[0],
        ];
        let players = seats.places.map(|place| {
            let kind = if seats.closed[place] {
                "closed"
            } else if place == seats.player {
                "joined"
            } else {
                "computer"
            };
            json!({"kind":kind,"place":place})
        });
        let choices = seats
            .places
            .map(|place| json!({"file":0,"force":seats.forces[place]}));
        for (name, value) in [
            ("file", file.clone()),
            ("rules", rules),
            ("values", values.clone()),
            ("players", json!(players)),
            ("choices", json!(choices)),
        ] {
            scope.push_dynamic(name, serde_json::from_value(value)?);
        }
        let output = engine
            .eval_ast_with_scope::<rhai::Dynamic>(&mut scope, &script)
            .map_err(|e| anyhow::anyhow!("Desktop Versus plan: {e}"))?;
        let desktop = serde_json::to_value(output)?;
        assert_eq!(
            desktop["limits"],
            json!({"least":setup.limits[0], "most":setup.limits[1]})
        );
        assert_eq!(
            desktop["stages"].as_array().unwrap().len(),
            setup.stages.len() + 1
        );
        let mut native = setup.seated_plan(game, seed, seats)?;
        if i < 24 {
            assert_eq!(native, setup.plan(game, seed)?);
        }
        if seats.player % 2 == 1 {
            native.teams.swap(0, 1);
        }
        // Music is drawn separately when the desktop battle screen opens.
        native.music = None;
        assert_eq!(
            native,
            serde_json::from_value(desktop["plan"].clone())?,
            "Versus seed {seed}"
        );
    }
    Ok(())
}
