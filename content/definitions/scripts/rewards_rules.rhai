// What a battle gives the player: experience, borgs and parts of borgs.
// In these functions, `this` is the campaign the player keeps.

// Gives the borgs that have fought what they have learnt, whether they have defeated someone or not.
fn campaign_learn(screen, rules, numbers, is_won) {
    let points = rules.experience_of_battle;
    if !is_won {
        points /= rules.experience_of_defeat;
    }
    for number in numbers {
        this.campaign_teach(screen, number, points);
    }
}

// Remembers the borgs the player has defeated, each defeat being worth a number of points the luck chooses.
// They stay in the order of their first defeat, which is the one of their rewards.
fn campaign_count_defeats(screen, rules, defeated) {
    for unit in defeated {
        this.campaign_meet(unit);
        let index = this.defeats.index_of(|kept| kept.borg == unit.borg && kept.colour == unit.colour);
        if index < 0 {
            index = this.defeats.len();
            this.defeats.push(#{ borg: unit.borg, colour: unit.colour, points: 0 });
        }
        for defeat in 0..unit.count {
            this.defeats[index].points += 1 + screen.random(rules.points_of_defeat);
        }
    }
}

// Gives what the player gains by winning a mission, up to the first thing there is no place for.
// Tells all of it in order, what is missing a place, and whether the prize of the mission is still to come.
fn campaign_win_rewards(screen, gives_prize) {
    let rewards = [];
    loop {
        let reward = this.campaign_defeat_reward(screen);
        if reward == () && gives_prize {
            gives_prize = false;
            reward = this.campaign_prize(screen, screen.values.rules);
        }
        if reward == () {
            reward = this.campaign_complete_borg(screen);
        }
        if reward == () || this.campaign_lacks_place(screen, reward) {
            if reward != () {
                rewards.push(reward);
            }
            return #{ rewards: rewards, unplaced: reward, gives_prize: gives_prize };
        }
        rewards += this.campaign_gain(screen, reward);
    }
}

// Whether there is no place left for a reward.
fn campaign_lacks_place(screen, reward) {
    if reward.kind == "part" { !this.stock_takes_parts(screen) } else { !this.stock_takes_borgs(screen) }
}

// Gives a reward, then the borgs its parts complete, and tells it in order.
fn campaign_gain(screen, reward) {
    let rewards = [reward];
    switch reward.kind {
        "whole" => this.stock_receive(screen, reward),
        "part" => this.stock_receive_part(screen, reward),
        "combined" => this.campaign_combine(screen, reward),
        "power_up" => this.campaign_power_up(screen, screen.values.rules.power_up),
    }
    let recipes = screen.definitions("tables").borg_recipes;
    while this.stock_takes_borgs(screen)
        && reward.borg in recipes
        && this.campaign_has_parts(reward.borg, reward.colour, recipes[reward.borg].parts)
    {
        let combined = campaign_combination(reward.borg, reward.colour, recipes[reward.borg].parts);
        this.campaign_combine(screen, combined);
        rewards.push(combined);
    }
    if this.replay == () {
        this.records.records_gain(rewards);
    }
    rewards
}

// The reward of the first borg defeated enough, whose points start again from nothing, or nothing.
fn campaign_defeat_reward(screen) {
    let recipes = screen.definitions("tables").borg_recipes;
    let colours = screen.values.colours;
    for index in 0..this.defeats.len() {
        let defeat = this.defeats[index];
        if !(defeat.borg in recipes) {
            continue;
        }
        let recipe = recipes[defeat.borg];
        let needed = recipe.points[colours.index_of(defeat.colour)];
        // Some colours are never given.
        if needed <= 0 || defeat.points < needed || !campaign_gives(screen, defeat.borg, defeat.colour) {
            continue;
        }
        this.defeats[index].points = 0;
        if recipe.parts == 1 {
            return #{ kind: "whole", borg: defeat.borg, colour: defeat.colour };
        }
        return #{
            kind: "part",
            borg: defeat.borg,
            colour: defeat.colour,
            part: 1 + screen.random(recipe.parts),
        };
    }
}

// The first borg of the prizes of the level the player does not own, or nothing.
fn campaign_prize(screen, rules) {
    for prize in rules.prizes[min(this.level, rules.prizes.len() - 1)] {
        if campaign_gives(screen, prize.borg, prize.colour) && !this.campaign_owns(prize.borg, prize.colour) {
            return #{ kind: "whole", borg: prize.borg, colour: prize.colour };
        }
    }
}

// Whether the player can gain a borg by winning a battle, which goes for all of them.
fn campaign_gives(screen, borg, colour) {
    true
}

// The first borg whose parts are all there, or nothing. No borg is made without a place for it.
fn campaign_complete_borg(screen) {
    if !this.stock_takes_borgs(screen) {
        return;
    }
    let borgs = screen.definitions("borgs");
    let recipes = screen.definitions("tables").borg_recipes;
    for borg in recipes.keys() {
        if !borgs.contains(borg) {
            continue;
        }
        for colour in screen.values.colours {
            if this.campaign_has_parts(borg, colour, recipes[borg].parts) {
                return campaign_combination(borg, colour, recipes[borg].parts);
            }
        }
    }
}

fn campaign_combination(borg, colour, parts) {
    #{ kind: "combined", borg: borg, colour: colour, count: parts }
}

// Whether the player has each part of a borg. A borg that comes whole has none.
fn campaign_has_parts(borg, colour, parts) {
    if parts == 1 {
        return false;
    }
    let kept = this.crystals.filter(|crystal| crystal.borg == borg && crystal.colour == colour);
    for part in 1..=parts {
        if !kept.some(|crystal| crystal.part == part) {
            return false;
        }
    }
    true
}

// Turns a part of each kind into their borg.
fn campaign_combine(screen, combined) {
    for part in 1..=combined.count {
        this.campaign_use_part(#{ borg: combined.borg, colour: combined.colour, part: part });
    }
    this.stock_receive(screen, combined);
}
