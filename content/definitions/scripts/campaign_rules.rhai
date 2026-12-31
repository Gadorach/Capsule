// Rules of the campaign.
// In the functions that change it, `this` is the campaign the player keeps.

// A campaign that begins. The player keeps the borgs of the previous one, if any.
fn new_campaign(screen, rules, level, previous) {
    let is_rich = previous != () && previous.campaign_owns_any(rules.rich.borg);
    let energy = if is_rich { rules.rich.energy } else { rules.energy };
    let campaign = #{
        name: (),
        clears: 0,
        level: level,
        // Whether the player has begun it, instead of only choosing a force before it.
        is_begun: true,
        // Whether its end has been seen, so that going on begins another one.
        is_over: false,
        // Level of difficulty of the missions that are played again, or nothing.
        replay: (),
        battles: 0,
        losses: 0,
        score: 0,
        energy: energy,
        energy_limit: energy,
        builds_force: false,
        // Whether the player has not been to the garage yet, which its button tells.
        awaits_garage: true,
        place: rules.first_place,
        previous: rules.first_place,
        home: rules.first_place,
        time: 0,
        music: 0,
        ally: rules.first_ally,
        // Commanders who have joined the player in the previous campaigns.
        companions: [],
        open: [rules.first_place],
        looks: #{},
        frames: #{},
        joined: [],
        squads: #{},
        met: #{},
        // Borgs the player has defeated, with what brings their reward closer.
        defeats: [],
        missions: #{},
        events: #{},
        // The scene that comes at once, and the one that waits for the player at a place, or nothing.
        next_event: (),
        waiting: (),
        cleared: #{},
        records: new_records(),
        // Tick of the clock from which the time of the player is still to be counted.
        since: 0,
    };
    campaign += new_stock();
    if previous == () {
        for unit in rules.first_borgs {
            campaign.stock_receive(screen, unit);
        }
        // The first borg is the one of the player.
        campaign.owned[0].is_new = false;
        let name = screen.translate(screen.definitions("tables").first_force_name.rows[0].text);
        campaign.forces.push(#{ name: name, units: [campaign.owned[0].number] });
        campaign.stock_complete(screen);
        return campaign;
    }
    for kept in ["clears", "score", "companions", "cleared", "met", "defeats"] + new_stock().keys() {
        campaign[kept] = previous[kept];
    }
    campaign.stock_complete(screen);
    campaign
}

// Adds what is new in the missions and in the scenes since the campaign was kept.
fn campaign_complete(screen) {
    for id in screen.definitions("missions").ids {
        if !(id in this.missions) {
            this.missions[id] = #{
                is_open: false,
                is_done: false,
                wins: 0,
                losses: 0,
                tries: 0,
                opens_in: 0,
                closes_after: 0,
                ticks_open: 0,
                ticks_done: 0,
            };
        }
    }
    for id in screen.definitions("events").ids {
        if !(id in this.events) {
            this.events[id] = #{ is_open: false, is_done: false, opens_in: 0 };
        }
    }
}

// Those who join after a battle that is already won are there, even when it has been won before their content was.
fn campaign_welcome(screen) {
    let missions = screen.definitions("missions");
    for id in missions.ids {
        if !this.missions[id].is_done {
            continue;
        }
        for step in missions[id].after_win {
            if step.act == "join" {
                this.campaign_join(step.commander);
            }
        }
    }
}

// A commander fights beside the player from now on.
fn campaign_join(commander) {
    if !(commander in this.joined) {
        this.joined.push(commander);
    }
}

// Ends the campaign: its commanders stay with the player, who can play it again at a higher level.
fn campaign_end(rules) {
    for commander in this.joined {
        if !(commander in this.companions) {
            this.companions.push(commander);
        }
    }
    if this.level < rules.last_level {
        this.level += 1;
        // A campaign that is easier than one already finished opens nothing more.
        if this.clears < this.level {
            this.clears += 1;
        }
    } else {
        this.clears = rules.last_level + 1;
    }
    this.is_over = true;
}

// What the map shows of the campaign, which would be copied as a whole if it were given to a function.
fn campaign_progress() {
    #{
        place: this.place,
        previous: this.previous,
        home: this.home,
        replay: this.replay,
        open: this.open,
        looks: this.looks,
    }
}

// Whether a mission is won in the level of difficulty that is played again.
fn campaign_has_cleared(id) {
    let level = this.replay.to_string();
    level in this.cleared && id in this.cleared[level]
}

// Takes a part that has become a borg away.
fn campaign_use_part(unit) {
    let index = this.crystals.index_of(|kept| kept.borg == unit.borg && kept.colour == unit.colour && kept.part == unit.part);
    if index >= 0 {
        this.crystals.remove(index);
    }
}

// Turns a borg into a better one, which starts again from the first level and counts as the last one gained.
fn campaign_power_up(screen, change) {
    let found = this.campaign_find(change.from, ());
    if found == () {
        return;
    }
    let unit = this[found.kept][found.index];
    let number = this.next_number;
    this.next_number += 1;
    for index in 0..this.forces.len() {
        this.forces[index].units = this.forces[index].units.map(|kept| if kept == unit.number { number } else { kept });
    }
    unit.number = number;
    unit.borg = change.to;
    unit.level = 0;
    unit.experience = 0;
    unit.is_new = true;
    this[found.kept][found.index] = unit;
    this.stock_know(screen, change.to, unit.colour);
}

// Gives a borg what it has learnt in a battle.
fn campaign_teach(screen, number, points) {
    let index = this.owned.index_of(|unit| unit.number == number);
    if index < 0 {
        return;
    }
    this.owned[index].experience += points;
    let asked = borg_next_experience(screen, this.owned[index]);
    while asked != () && this.owned[index].experience >= asked {
        this.owned[index].level += 1;
        asked = borg_next_experience(screen, this.owned[index]);
    }
}

// Remembers that a borg has been defeated.
fn campaign_meet(unit) {
    let count = if unit.borg in this.met { this.met[unit.borg] } else { 0 };
    this.met[unit.borg] = count + unit.count;
}

// The first of the leaders the player owns.
fn campaign_leader(rules) {
    for borg in rules.leaders {
        let found = this.campaign_find(borg, ());
        if found != () {
            let unit = this[found.kept][found.index];
            return #{ number: unit.number, borg: unit.borg, colour: unit.colour, level: unit.level };
        }
    }
    let last = rules.leaders[rules.leaders.len() - 1];
    #{ number: (), borg: last, colour: rules.first_colour, level: 0 }
}

// Where the first borg of a kind the player owns is, of any colour when it is nothing.
// Those at hand come before those put away, in the order of their places.
fn campaign_find(borg, colour) {
    for kept in ["owned", "stored"] {
        let found = ();
        for (unit, index) in this[kept] {
            let is_wanted = unit.borg == borg && (colour == () || unit.colour == colour);
            if is_wanted && (found == () || unit.place < found.place) {
                found = #{ kept: kept, index: index, place: unit.place };
            }
        }
        if found != () {
            return found;
        }
    }
}

fn campaign_owns(borg, colour) {
    this.campaign_find(borg, colour) != ()
}

// Whether the player owns a borg, whatever its colour.
fn campaign_owns_any(borg) {
    this.campaign_find(borg, ()) != ()
}

// Whether a condition is met, for those that mean the same thing everywhere.
fn campaign_meets(screen, condition) {
    switch condition.test {
        "battles" => this.battles >= condition.least && this.battles <= condition.most,
        "energy" => this.energy >= condition.least && this.energy <= condition.most,
        "won" => this.missions[condition.mission].wins > 0,
        "lost" => this.missions[condition.mission].wins == 0 && this.missions[condition.mission].is_done,
        "done" => this.missions[condition.mission].is_done,
        "locked" => !this.missions[condition.mission].is_open,
        "not_won" => this.missions[condition.mission].wins == 0,
        "event_open" => this.events[condition.event].is_open,
        "event_locked" => !this.events[condition.event].is_open,
        "owns" => {
            let colour = if condition.colour >= 0 { screen.values.colours[condition.colour] };
            this.campaign_owns(condition.borg, colour)
        }
        "at" => this.place == condition.place,
        "day_time" => this.time == condition.time,
        "losses_under" => this.losses < condition.count,
        "losses_from" => this.losses >= condition.count,
        _ => throw `the condition ${condition.test} is unknown`,
    }
}

// Hides the missions that are over.
fn campaign_close_missions(screen) {
    for id in screen.definitions("missions").ids {
        let lists = mission_named(screen, id).unlist;
        if lists.is_empty() {
            continue;
        }
        if this.missions[id].is_open {
            this.missions[id].ticks_open += 1;
        }
        if this.missions[id].is_done {
            this.missions[id].ticks_done += 1;
        }
        for list in lists {
            let is_over = false;
            for condition in list {
                is_over = this.campaign_closes(screen, id, condition, is_over);
            }
            if is_over {
                this.missions[id].is_done = true;
                break;
            }
        }
    }
}

// Whether a mission is over after one more condition.
fn campaign_closes(screen, id, condition, is_over) {
    switch condition.test {
        "battles" => is_over || this.battles == condition.least,
        "won" => is_over
            || this.missions[condition.mission].is_done && this.missions[condition.mission].wins > 0,
        "delay" => {
            if !is_over && this.missions[id].closes_after == 0 {
                return false;
            }
            this.missions[id].closes_after += 1;
            this.missions[id].closes_after > condition.battles
        }
        "listed" => is_over || this.missions[id].ticks_open >= condition.battles,
        "lost_times" => is_over || this.missions[id].losses >= condition.count,
        "forgotten" => {
            if this.missions[id].is_done && this.missions[id].ticks_done > condition.battles {
                this.missions[id].ticks_done = 0;
                this.missions[id].is_done = false;
            }
            is_over
        }
        _ => is_over || this.campaign_meets(screen, condition),
    }
}

// Opens those of some missions whose time has come.
fn campaign_open_missions(screen, ids) {
    for id in ids {
        let mission = mission_named(screen, id);
        if mission.unlock.is_empty() || (mission.difficulties >> this.level) % 2 == 0 {
            continue;
        }
        if this.missions[id].opens_in > 0 {
            this.missions[id].opens_in -= 1;
            if this.missions[id].opens_in > 0 {
                continue;
            }
            this.missions[id].is_open = true;
        }
        if !this.missions[id].is_open {
            this.campaign_open_mission(screen, id, mission.unlock);
        }
    }
}

fn campaign_open_mission(screen, id, lists) {
    for list in lists {
        let is_met = !list.is_empty();
        for condition in list {
            if condition.test == "again" {
                // Luck has nothing to say of a mission that is over.
                if !this.missions[id].is_done {
                    is_met = this.campaign_tries_again(screen, id, condition) && is_met;
                }
            } else if condition.test == "delay" {
                if is_met {
                    this.missions[id].opens_in = condition.battles;
                }
                is_met = false;
            } else {
                is_met = this.campaign_meets(screen, condition) && is_met;
            }
        }
        if is_met {
            this.missions[id].is_open = true;
            return;
        }
    }
}

// Whether luck opens a mission, which has a chance every few battles.
fn campaign_tries_again(screen, id, condition) {
    this.missions[id].tries += 1;
    let draw = screen.random(16);
    if this.missions[id].tries % condition.every != 0 || draw > max(condition.chance - 1, 0) {
        return false;
    }
    this.missions[id].tries = 0;
    true
}

// Opens the scenes whose time has come.
fn campaign_open_events(screen, follows_battle) {
    let events = screen.definitions("events");
    for id in events.ids {
        if this.events[id].opens_in > 0 {
            if !follows_battle {
                continue;
            }
            this.events[id].opens_in -= 1;
            this.events[id].is_open = this.events[id].opens_in == 0;
            continue;
        }
        if this.events[id].is_open {
            continue;
        }
        for list in events[id].unlock {
            let is_met = !list.is_empty();
            for condition in list {
                if condition.test == "delay" {
                    if is_met {
                        this.events[id].opens_in = condition.battles;
                    }
                    is_met = false;
                } else {
                    is_met = this.campaign_meets(screen, condition) && is_met;
                }
            }
            if is_met {
                this.events[id].is_open = true;
                break;
            }
        }
    }
}

// Looks at everything again after a battle or a scene.
fn campaign_refresh(screen, follows_battle) {
    this.campaign_close_missions(screen);
    this.campaign_open_missions(screen, screen.definitions("missions").ids);
    this.campaign_open_events(screen, follows_battle);
    this.campaign_choose_events(screen);
}

// Remembers the first scene that comes at once and the last one that waits for the player at a place.
// A scene that is closed later still comes, until everything is looked at again.
fn campaign_choose_events(screen) {
    let events = screen.definitions("events");
    this.next_event = ();
    this.waiting = ();
    for id in events.ids {
        if !this.events[id].is_open || this.events[id].is_done {
            continue;
        }
        if "place" in events[id] {
            this.waiting = #{ event: id, place: events[id].place };
        } else if this.next_event == () {
            this.next_event = id;
        }
    }
}

// The missions of each place, and what the map shows over it.
fn campaign_board(screen, place_count, chaotic_arenas) {
    let is_replay = this.replay != ();
    let board = [];
    board.pad(place_count, ());
    for place in 0..place_count {
        board[place] = #{ missions: [], titles: [], stars: [], marks: 0, is_chaotic: false };
    }
    for id in screen.definitions("missions").ids {
        let is_shown = if is_replay {
            this.campaign_has_cleared(id)
        } else {
            this.missions[id].is_open && !this.missions[id].is_done
        };
        if !is_shown {
            continue;
        }
        let mission = mission_named(screen, id);
        board[mission.place].missions.push(id);
        board[mission.place].titles.push(mission_title(screen, mission.title));
        board[mission.place].stars.push(mission.stars);
        if !is_replay {
            board[mission.place].marks |= mission.marks;
            if mission.arena in chaotic_arenas {
                board[mission.place].is_chaotic = true;
            }
        }
    }
    if !is_replay {
        let events = screen.definitions("events");
        for id in events.ids {
            if this.events[id].is_open && !this.events[id].is_done && "place" in events[id] {
                board[events[id].place].marks |= events[id].marks;
            }
        }
    }
    board
}

// The title of a mission: a picture of the disc has a number, and what a mod writes is a text in several languages.
fn mission_title(screen, title) {
    if type_of(title) == "map" { screen.translate(title) } else { title }
}

// Applies the result of a battle.
fn campaign_finish_battle(screen, rules, mission, is_won) {
    this.battles += 1;
    this.stock_know_stage(screen, mission);
    if is_won {
        this.score += rules.score_of_victory;
        this.missions[mission].wins += 1;
        this.missions[mission].is_done = true;
        let level = this.level.to_string();
        if !(level in this.cleared) {
            this.cleared[level] = [];
        }
        if !(mission in this.cleared[level]) {
            this.cleared[level].push(mission);
        }
    } else {
        this.score += rules.score_of_defeat;
        this.missions[mission].losses += 1;
        this.losses += 1;
    }
    this.campaign_refresh(screen, true);
}

// What a battle does to the borgs that were hurt, which are as good as new for the next one.
fn campaign_suffer(screen, hurt) {
}

// The screen that ends a campaign after a battle, and what it is given. Nothing stops this one.
fn campaign_stops(screen) {
}

// Commanders the player can choose, 0 being nobody, without those of the other side.
fn campaign_partners(screen, rules, mission) {
    let partners = [];
    if this.replay != () {
        partners = rules.replay_partners + this.companions.map(|id| commander_name(screen, id));
    } else {
        partners = this.joined.map(|id| commander_name(screen, id));
        if this.clears > 0 {
            partners.push(0);
        }
        if partners.is_empty() {
            partners.push(rules.first_ally);
        }
    }
    partners.filter(|commander| commander == 0 || !(commander in mission.opponents))
}

// The commander the player can choose after this one, going right with 1 and left with -1.
// Without a direction, or from one who cannot be chosen, it is this one, or the first one from the first ally.
// Those of the disc come in the order of their numbers, then those of the mods.
fn campaign_next_partner(screen, rules, mission, commander, direction) {
    let partners = this.campaign_partners(screen, rules, mission);
    let ring = [];
    for number in 0..=rules.last_partner {
        let numbered = (rules.first_ally + number) % (rules.last_partner + 1);
        if numbered in partners {
            ring.push(numbered);
        }
    }
    ring += partners.filter(|partner| !is_numbered(partner));
    if ring.is_empty() {
        return rules.first_ally;
    }
    let position = ring.index_of(commander);
    if position < 0 {
        return ring[0];
    }
    ring[(position + direction + ring.len()) % ring.len()]
}

// The borgs of a commander at this moment of the campaign.
fn campaign_squad_of(screen, commander) {
    if commander == 0 {
        return [];
    }
    let id = battle_commander(commander);
    let squads = screen.definitions("commanders")[id].squads;
    if squads.is_empty() {
        return [];
    }
    let moment = if this.replay != () {
        squads.len() - 1
    } else if id in this.squads {
        this.squads[id]
    } else {
        0
    };
    squads[min(moment, squads.len() - 1)]
}
