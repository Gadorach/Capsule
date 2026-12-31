// What the saves of the player hold, as the boxes that stand for them show it.

// The saves that have a campaign, then a new one while there is room for it.
fn save_boxes(screen, most) {
    let boxes = [];
    let free = ();
    for number in 1..=most {
        let campaign = screen.saved_in(number, "campaign");
        if campaign == () {
            if free == () {
                free = number;
            }
            continue;
        }
        campaign.stock_complete(screen);
        boxes.push(#{
            number: number,
            name: if campaign.name == () { "" } else { campaign.name },
            borgs: campaign.owned.len() + campaign.stored.len(),
            forces: campaign.forces.filter(|force| !force.units.is_empty()).len(),
            playthrough: if campaign.replay == () { campaign.level + 1 } else { campaign.replay + 1 },
        });
    }
    if free != () {
        boxes.push(#{ number: free, name: interface_text(screen, "new_save"), borgs: 0, forces: 0, playthrough: () });
    }
    boxes
}

// A text of the interface in the language of the player.
fn interface_text(screen, name) {
    screen.translate(screen.definitions("texts").interface[name])
}
