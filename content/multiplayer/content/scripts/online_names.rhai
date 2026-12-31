// The players of a game that several computers play have the names of their accounts, whatever their saves call them.

fn told_name(screen, name, port) {
    let own = online_names(screen)[port];
    if own == "" { name } else { own }
}

// Nobody has another name than the one of their account.
fn writes_names(screen) {
    online_names(screen).all(|name| name == "")
}

// The names of the players by controller, as short as the panels need them. The controllers of nobody have none.
// Those who have the same name have the number of their place after it, or instead of the last figure.
fn online_names(screen) {
    let letters = screen.definitions("tables").online.letters;
    let names = [];
    for port in 0..screen.ports {
        names.push(screen.port(port).name.sub_string(0, letters));
    }
    for index in 1..names.len() {
        let name = names[index];
        if name == "" || !(name in names.extract(0, index)) {
            continue;
        }
        let last = name.len() - 1;
        let sign = name[last];
        let start = if sign >= '0' && sign <= '9' { name.sub_string(0, last) } else { name + " " };
        names[index] = start + (index + 1);
    }
    names
}
