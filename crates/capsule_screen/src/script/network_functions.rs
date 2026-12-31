use capsule_script::engine::DescribedFunctions as _;
use rhai::{Dynamic, Engine};

use super::ScreenState;
use super::failure::{Outcome, failure};
use crate::board::Shared;
use crate::network::{NetworkOrder, Secret};

/// What asks something about a player, a party or a tournament: its name, what it does and the order it gives.
type NamedFunction = (&'static str, &'static str, fn(String) -> NetworkOrder);
/// What asks something about nobody: its name, what it does and the order it gives.
type PlainFunction = (&'static str, &'static str, NetworkOrder);

const PLAIN_FUNCTIONS: [PlainFunction; 12] = [
    (
        "go_online",
        "Goes online now with the account the computer remembers, instead of later or never.",
        NetworkOrder::Connect,
    ),
    (
        "sign_out",
        "Forgets the account on this computer.",
        NetworkOrder::SignOut,
    ),
    ("leave_party", "Leaves the others.", NetworkOrder::LeaveParty),
    (
        "start_party",
        "Plays with everybody who is in the party, when the player is the first one of it.",
        NetworkOrder::Start,
    ),
    (
        "join_game",
        "Comes into the game that the party plays, as soon as there is a place.",
        NetworkOrder::JoinGame(true),
    ),
    (
        "stop_joining",
        "Does not want to come into the game of the party any more.",
        NetworkOrder::JoinGame(false),
    ),
    (
        "ask_parties",
        "Asks the server which parties everybody may come into, which `screen.network.parties` has once it has answered.",
        NetworkOrder::AskParties,
    ),
    (
        "forget_refusal",
        "Forgets why the last thing that was asked could not be done.",
        NetworkOrder::Forget,
    ),
    (
        "seek_battle",
        "Looks for somebody to play a ranked battle with.",
        NetworkOrder::Seek,
    ),
    (
        "stop_seeking",
        "Does not look for anybody any more.",
        NetworkOrder::StopSeeking,
    ),
    (
        "ask_ranking",
        "Asks the server who the best players are.",
        NetworkOrder::Rank,
    ),
    (
        "forget_verdict",
        "Forgets what the last battle that counts has changed.",
        NetworkOrder::ForgetVerdict,
    ),
];

const NAMED_FUNCTIONS: [NamedFunction; 8] = [
    (
        "befriend",
        "Asks the player of an account to be a friend, or agrees to it.",
        NetworkOrder::Befriend,
    ),
    (
        "unfriend",
        "Stops being the friend of somebody, or refuses it.",
        NetworkOrder::Unfriend,
    ),
    (
        "invite",
        "Asks a friend to come into the party of the player.",
        NetworkOrder::Invite,
    ),
    (
        "decline",
        "Does not go into the party of a friend who has asked for it.",
        NetworkOrder::Decline,
    ),
    (
        "join_party",
        "Goes into the party of a friend.",
        NetworkOrder::Join,
    ),
    (
        "expel",
        "Sends somebody away from the party, who only comes back when they are invited, when the player is the first one of it.",
        NetworkOrder::Expel,
    ),
    ("enter_tournament", "Enters a tournament.", NetworkOrder::Enter),
    (
        "withdraw",
        "Leaves a tournament, which is lost once it has started.",
        NetworkOrder::Withdraw,
    ),
];

/// Gives the scripts what they need for the player to be online.
pub(super) fn register(engine: &mut Engine) {
    engine
        .describe_get(
            "network",
            "What is known of the player online: `step`, `name`, `friends`, `party`, `own`, `is_starting`, `is_public`, `parties`, `trouble`, `server` with what a server knows of the player if there is one, and how long a name and a password are.\nEverybody of `party` has `name`, `state`, `note` with what they show, and `trip` with the milliseconds that a message takes to go to whoever keeps the party and back.\n`parties` has those that everybody may come into, the newest first, once the server has told them: `id`, `name` of the first player, `players`, `most`, `is_open`, `note` of the first player, and `difference` with the `reason` and the `detail` of what is not the same in their game.\nA note is what another player has written, whatever it is.\nThere is nothing where nobody can be online.",
            |screen: &mut Shared<ScreenState>| screen.lock().network.clone(),
        )
        .describe_fn(
            "sign_in",
            ["screen", "name", "password"],
            "Uses an account from now on, which the computer remembers.",
            |screen: &mut Shared<ScreenState>, name: &str, password: &str| {
                order(screen, signing(name, password, false));
            },
        )
        .describe_fn(
            "sign_up",
            ["screen", "name", "password"],
            "Makes an account and uses it from now on, which the computer remembers.",
            |screen: &mut Shared<ScreenState>, name: &str, password: &str| {
                order(screen, signing(name, password, true));
            },
        )
        .describe_fn(
            "tell_party",
            ["screen", "value"],
            "Shows a value to the others of the party and to those of every party the player comes into, who find it as the `note` of the player.\nIt is shown until another one is, takes a few thousand letters at most once it is written, and `()` shows nothing.",
            |screen: &mut Shared<ScreenState>, value: Dynamic| -> Outcome<()> {
                order(screen, NetworkOrder::TellParty(shown(&value)?));
                Ok(())
            },
        )
        .describe_fn(
            "show_party",
            ["screen", "is_public"],
            "Lets everybody come into the party, or only the friends of those who are there, when the player is the first one of it.\nThis changes nothing when no server keeps the party.",
            |screen: &mut Shared<ScreenState>, is_public: bool| {
                order(screen, NetworkOrder::ShowParty(is_public));
            },
        )
        .describe_fn(
            "enter_party",
            ["screen", "id"],
            "Goes into one of the parties of `screen.network.parties`.",
            |screen: &mut Shared<ScreenState>, id: &str| {
                order(screen, NetworkOrder::EnterParty(id.to_owned()));
            },
        )
        .describe_fn(
            "tell_winner",
            ["screen", "port"],
            "Tells the server which controller has won the battle that counts, or that nobody has when there is none.",
            |screen: &mut Shared<ScreenState>, port: Dynamic| {
                let port = port.as_int().ok().and_then(|port| usize::try_from(port).ok());
                order(screen, NetworkOrder::TellWinner(port));
            },
        );
    for (name, description, asked) in PLAIN_FUNCTIONS {
        engine.describe_fn(
            name,
            ["screen"],
            description,
            move |screen: &mut Shared<ScreenState>| order(screen, asked.clone()),
        );
    }
    for (name, description, asked) in NAMED_FUNCTIONS {
        engine.describe_fn(
            name,
            ["screen", "name"],
            description,
            move |screen: &mut Shared<ScreenState>, name: &str| order(screen, asked(name.to_owned())),
        );
    }
}

/// What a script shows to other players, as it is written for them.
fn shown(value: &Dynamic) -> Outcome<String> {
    if value.is_unit() {
        return Ok(String::new());
    }
    serde_json::to_string(value).map_err(failure)
}

fn signing(name: &str, password: &str, is_new: bool) -> NetworkOrder {
    NetworkOrder::SignIn {
        name: name.to_owned(),
        password: Secret::new(password.to_owned()),
        is_new,
    }
}

fn order(screen: &Shared<ScreenState>, order: NetworkOrder) {
    screen.lock().network_orders.push(order);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_script_shows_is_written_the_same_way_each_time() {
        let value = |script: &str| Engine::new().eval::<Dynamic>(script).expect("a value");
        let text = r#"{"a":[1,2.5,null],"b":"blue"}"#;
        for script in [
            r#"#{ b: "blue", a: [1, 2.5, ()] }"#,
            r#"#{ a: [1, 2.5, ()], b: "blue" }"#,
        ] {
            assert_eq!(shown(&value(script)).expect("a text"), text);
        }
        assert_eq!(shown(&Dynamic::UNIT).expect("a text"), "");
    }
}
