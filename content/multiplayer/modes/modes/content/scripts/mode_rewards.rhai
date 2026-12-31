// What the players of a mode can choose after a victory, each thing being shown with a borg.

// One thing of each kind of the mode for a player, a new borg taking the place of what the player cannot have.
fn mode_offers(screen, reward, round, player) {
    let costs = [mode_ramp(reward.least, round), mode_ramp(reward.dearest, round)];
    let level = mode_ramp(reward.level, round);
    let drawn = drawn_borgs(screen, costs, reward.kinds.len());
    // Positions of the borgs that are not offered yet.
    let left = [];
    for position in 0..player.squad.len() {
        left.push(position);
    }
    let offers = [];
    for kind in reward.kinds {
        let offer = switch kind {
            "team" if !player.squad.is_empty() => #{
                kind: kind,
                unit: player.squad[member_at_edge(screen, player.squad, true)],
            },
            "lost" if !player.lost.is_empty() => #{
                kind: kind,
                unit: player.lost[member_at_edge(screen, player.lost, true)],
            },
            "training" if !left.is_empty() => {
                let position = left.remove(screen.random(left.len()));
                let unit = player.squad[position];
                #{ kind: kind, position: position, unit: unit + #{ level: unit.level + reward.training } }
            }
            _ => #{ kind: "borg", unit: mode_member(screen, drawn.pop(), level) },
        };
        offers.push(offer);
    }
    offers
}

// Gives a player what it has chosen. `this` is the player.
fn player_takes(screen, reward, offer) {
    switch offer.kind {
        "team" => {
            this.squad = this.squad.map(|unit| unit + #{ level: unit.level + reward.team });
        }
        "lost" => {
            this.lost.remove(member_at_edge(screen, this.lost, true));
            this.squad.push(offer.unit);
        }
        "training" => {
            this.squad[offer.position] = offer.unit;
        }
        _ => this.squad.push(offer.unit),
    }
    if this.squad.len() > mode_common(screen).battle.slots {
        this.squad.remove(member_at_edge(screen, this.squad, false));
    }
}
