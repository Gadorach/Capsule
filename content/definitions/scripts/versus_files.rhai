// What the files of the players let them choose.

// The least and the most energy the rules can give, so that each file has a force that can fight.
fn versus_energies(files) {
    let limits = #{ least: 0, most: 0 };
    for file in files {
        let cheapest = ();
        for force in file.forces {
            limits.most = max(limits.most, force.cost);
            let first = force.units[0].cost;
            if cheapest == () || first < cheapest {
                cheapest = first;
            }
        }
        if cheapest != () {
            limits.least = max(limits.least, cheapest);
        }
    }
    limits
}

// The numbers of the stages one of the files knows, in the order of the list, then the one drawn at random.
fn versus_stages(files, order) {
    let known = [];
    for row in order {
        if files.some(|file| row.stage in file.stages) {
            known.push(row.stage);
        }
    }
    let random = order[order.len() - 1].stage;
    if !(random in known) {
        known.push(random);
    }
    known
}
