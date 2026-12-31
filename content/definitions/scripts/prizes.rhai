// The borgs that are there to be received, kept as soon as they are there.

// Gives the player those that their campaign has not received yet, whatever the screens they go through next.
fn keep_prizes(screen) {
    let kept = screen.saved("campaign");
    let received = if kept == () { [] } else { kept.get("prizes") ?? [] };
    if screen.prizes.all(|borg| borg in received) {
        return;
    }
    if kept == () {
        let rules = screen.definitions("screens")[screen.values.campaign].values.rules;
        kept = new_campaign(screen, rules, 0, ());
        kept.is_begun = false;
    } else {
        kept.stock_complete(screen);
    }
    // Nothing is received while there is no room for it.
    if kept.prizes.len() > received.len() {
        screen.keep("campaign", kept);
        screen.save();
    }
}
