// The players of a mode, who are known, bring their files and their forces one after the other.
// These functions take the place of those of the challenge, `this` being the whole screen.

fn mode_of(screen) {
    mode_rules(screen, screen.arguments.mode)
}

fn players_begin(screen) {
    let ports = screen.arguments.ports;
    this.first = ports[0];
    this.is_pair = ports.len() > 1;
    this.players.push(#{ port: this.first, force: 0 });
}

fn players_awaited(screen) {
    screen.arguments.ports.len()
}

fn players_would_lose(screen) {
    !this.files.is_empty()
}

fn loading_ports(screen) {
    [choosing_port(screen, screen.arguments.ports[this.chooser()])]
}

fn challenge_left(screen, values) {
    let arguments = screen.arguments;
    let ports = arguments.ports;
    #{ screen: values.title, arguments: #{ mode: arguments.mode, port: ports[0], ports: ports } }
}

fn challenge_energy(screen) {
    mode_of(screen).force.energy
}

fn challenge_starts(screen, values) {
    run_goes_on(screen, new_mode_run(screen, screen.arguments.mode, this.challenge_squads(screen, values)))
}
