//! Local Versus compatibility exercise. Only export the stock that the
//! multiplayer force chooser reads. All input here is in-memory test data.
use super::*;
use crate::campaign::Campaign;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn versus_file(game: &Game, story: &Campaign) -> Result<Value> {
    let stock = &story.stock;
    // `number` identifies a copy throughout the room. It must not change
    // with the order in which the box and warehouse are displayed.
    let units = |ids: &[usize]| {
        ids.iter()
            .enumerate()
            .map(|(place, &id)| {
                let unit = &stock.units[id];
                json!({
                    "number": id + 1, "place": place, "borg": unit.borg,
                    "colour": unit.colour, "level": unit.level, "experience": unit.experience,
                    "is_new": false,
                })
            })
            .collect::<Vec<_>>()
    };
    let forces = stock
        .forces
        .iter()
        .map(|f| {
            let numbers = f.slots.iter().map(|&id| id + 1).collect::<Vec<_>>();
            json!({ "name": (!f.name.is_empty()).then_some(&f.name), "units": numbers })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "name": story.name, "owned": units(&stock.box_ids), "stored": units(&stock.stored),
        "forces": forces, "force": stock.active, "next_number": stock.units.len() + 1,
        "stages": story.versus_stages(game)?,
        "known": {"owned": {}, "seen": {}},
    }))
}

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
    let saved = BTreeMap::from([("campaign".into(), versus_file(&game, &story)?)]);
    let offer = Offer {
        seed: 1,
        edition: game.library.assets.disc().image.game_id().to_owned(),
        voices: Default::default(),
        saved,
        gifts: vec![],
        prizes: vec![],
        note: Default::default(),
    };
    let read = Offer::unpack(&offer.pack()?)?;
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
    Ok(())
}
