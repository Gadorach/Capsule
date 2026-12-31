//! Players who come to the server and play together, over the network of this computer only.

mod server_program;
#[path = "server_players/tested_player.rs"]
mod tested_player;
#[path = "server_players/tested_server.rs"]
mod tested_server;

use capsule_network::account::PublicKey;
use capsule_network::exchange::InputFrame;
use capsule_network::game::{GameLink, GameNews};
use capsule_network::link::{LinkEnd, LinkNews};
use capsule_network::message::{Refusal, SharedData, SignInRefusal};
use capsule_network::party::{PartyState, PublicParty};
use capsule_network::service::{
    Contest, ContestKind, ContestOutcome, ContestReport, PlayerRequest, Prize, PrizeDigest, PrizeFiles,
    PrizeRequest, ServerMessage, TournamentStep,
};
use tested_player::TestedPlayer;
use tested_server::TestedServer;

/// Lets two players who have to meet play until both are about to start, then tells how it ends.
///
/// Gives the contest, and what the winner has won if they have heard it meanwhile.
fn play(winner: &TestedPlayer, loser: &TestedPlayer) -> (Contest, Option<Vec<Prize>>) {
    let players = [winner, loser];
    let contests = players.map(|player| {
        player.told(|message| match message {
            ServerMessage::Meet(contest) => Some(*contest),
            _ => None,
        })
    });
    assert_eq!(contests[0].number, contests[1].number);
    assert!(contests[0].is_host != contests[1].is_host);
    for (player, contest) in players.into_iter().zip(&contests) {
        player.link.meet(contest.clone());
    }
    let games = players.map(|player| {
        player.learn(|news| match news {
            LinkNews::Gathering(game) => Some(game),
            _ => None,
        })
    });
    for game in &games {
        game.bring(SharedData::pack(&vec![7; 1000]).expect("some data"));
    }
    for game in &games {
        tested_player::wait(
            || game.poll().expect("the other one"),
            |news| matches!(news, GameNews::Starting { .. }).then_some(()),
        );
    }
    drop(games);
    let number = contests[0].number;
    for (player, report) in players.into_iter().zip([ContestReport::Won, ContestReport::Lost]) {
        player.link.request(PlayerRequest::Report { number, report });
    }
    let outcomes = players.map(|player| {
        // They part once it is over, which one of them may hear before the verdict.
        let (mut is_alone, mut outcome, mut prizes) = (false, None, None);
        let outcome = player.learn(|news| {
            match news {
                LinkNews::Party(party) => is_alone = party.members.len() == 1,
                LinkNews::Told(message) => match *message {
                    ServerMessage::Judged(verdict) => outcome = Some(verdict.outcome),
                    ServerMessage::Prizes(won) => prizes = Some(won),
                    _ => {}
                },
                _ => {}
            }
            outcome.filter(|_| is_alone)
        });
        (outcome, prizes)
    });
    let [(first, prizes), (second, _)] = outcomes;
    assert_eq!([first, second], [ContestOutcome::Won, ContestOutcome::Lost]);
    (contests[0].clone(), prizes)
}

/// Waits until a player sees something of their party.
#[track_caller]
fn sees(player: &TestedPlayer, wanted: impl Fn(&PartyState) -> bool) -> PartyState {
    player.learn(|news| match news {
        LinkNews::Party(party) => wanted(&party).then_some(party),
        _ => None,
    })
}

/// Waits for the game of a player, and brings what the others need.
#[track_caller]
fn gathers(player: &TestedPlayer) -> GameLink {
    let game = player.learn(|news| match news {
        LinkNews::Gathering(game) => Some(game),
        _ => None,
    });
    game.bring(SharedData::pack(&vec![7; 100_000]).expect("some data"));
    game
}

/// Waits for something that the game of a player hears.
#[track_caller]
fn hears(game: &GameLink, wanted: impl Fn(&GameNews) -> bool) {
    tested_player::wait(
        || game.poll().expect("the others"),
        |news| wanted(&news).then_some(()),
    );
}

#[test]
fn a_party_and_its_game_go_on_without_whoever_has_gathered_it() {
    let server = TestedServer::start();
    let names = ["Kou", "Mana", "Sho"];
    let [kou, mana, sho] = names.map(|name| server.come(name, true));
    let kept = |party: &PartyState| party.pass.is_some_and(|pass| pass.host == server.key());
    let pass = sees(&kou, kept).pass.expect("a party that the server keeps");
    for player in [&mana, &sho] {
        sees(player, kept);
        player.link.use_pass(pass);
    }
    sees(&kou, |party| {
        party.members.len() == names.len() && party.is_ready()
    });
    kou.link.start();
    let [first, second, third] = [&kou, &mana, &sho].map(gathers);
    for game in [&first, &second, &third] {
        hears(game, |news| matches!(news, GameNews::Starting { .. }));
        game.play(InputFrame::try_from(vec![1]).expect("a tick"));
    }
    // The computer of the first player goes off without a word.
    drop((first, kou));
    for game in [&second, &third] {
        hears(
            game,
            |news| matches!(news, GameNews::Left { place, .. } if place.index() == 0),
        );
        game.play(InputFrame::try_from(vec![2]).expect("a tick"));
    }
    for game in [&second, &third] {
        let last = InputFrame::try_from(vec![2]).expect("a tick");
        hears(
            game,
            |news| matches!(news, GameNews::Played { frames, .. } if frames.contains(&last)),
        );
    }
    drop((second, third));
    // The next one chooses what is played.
    let party = sees(&mana, |party| party.is_ready());
    assert_eq!((party.own, party.members.len()), (0, 2));
    mana.link.start();
    gathers(&mana);
    gathers(&sho);
}

/// The parties that a player finds.
#[track_caller]
fn finds(player: &TestedPlayer) -> Vec<PublicParty> {
    player.link.ask_parties();
    player.learn(|news| match news {
        LinkNews::Parties(parties) => parties,
        _ => None,
    })
}

#[test]
fn a_stranger_comes_into_a_public_party_until_they_are_sent_away() {
    let server = TestedServer::start();
    let [kou, mana] = ["Kou", "Mana"].map(|name| server.come(name, true));
    kou.link.show_note("a map".parse().expect("a note"));
    for player in [&kou, &mana] {
        sees(player, |party| {
            party.pass.is_some_and(|pass| pass.host == server.key())
        });
    }
    assert_eq!(finds(&mana), []);
    kou.link.show_party(true);
    sees(&kou, PartyState::is_public);
    let parties = finds(&mana);
    let [party] = &parties[..] else {
        panic!("{parties:?}");
    };
    assert_eq!((party.first.as_str(), party.note.as_str()), ("Kou", "a map"));
    assert_eq!(
        (party.players, party.is_open, &party.difference),
        (1, false, &None)
    );
    mana.link.show_note("a stranger".parse().expect("a note"));
    mana.link.use_pass(party.pass);
    for player in [&kou, &mana] {
        sees(player, |party| {
            let notes = party.members.iter().map(|member| member.note.as_str());
            notes.eq(["a map", "a stranger"]) && party.members.iter().all(|member| member.trip.is_some())
        });
    }
    kou.link.expel("mana".parse().expect("a name"));
    mana.learn(|news| matches!(news, LinkNews::Refused(Refusal::Expelled)).then_some(()));
    // The server keeps a party for them again.
    sees(&mana, |party| {
        party.members.len() == 1 && party.pass.is_some_and(|pass| pass.host == server.key())
    });
    assert_eq!(finds(&mana), []);
}

#[test]
fn an_account_is_the_same_on_every_computer() {
    let server = TestedServer::start();
    let kou = server.come("Kou", true);
    kou.welcome();
    // The same name with the same password is the same account.
    let elsewhere = server.come("Kou", true);
    elsewhere.welcome();
    assert!(matches!(
        kou.end(),
        LinkEnd::TurnedAway(SignInRefusal::UsedElsewhere)
    ));
    let stranger = server.come_with("kou", "another password", true);
    assert!(matches!(
        stranger.end(),
        LinkEnd::TurnedAway(SignInRefusal::TakenName)
    ));
    let stranger = server.come_with("Kou", "another password", false);
    assert!(matches!(
        stranger.end(),
        LinkEnd::TurnedAway(SignInRefusal::WrongPassword)
    ));
    let nobody = server.come("Nobody", false);
    assert!(matches!(
        nobody.end(),
        LinkEnd::TurnedAway(SignInRefusal::UnknownAccount)
    ));
}

#[test]
fn the_friends_come_back_on_another_computer() {
    let server = TestedServer::start();
    let (kou, mana) = (server.come("Kou", true), server.come("Mana", true));
    kou.welcome();
    mana.welcome();
    kou.link.befriend("mana".parse().expect("a name"));
    mana.link.befriend("Kou".parse().expect("a name"));
    for player in [&kou, &mana] {
        player.learn(|news| match news {
            LinkNews::Friends(friends) => friends.first()?.presence.as_ref().map(|_| ()),
            _ => None,
        });
    }
    // The first computer finds out that the account is used on a second one.
    let elsewhere = server.come("Kou", false);
    assert_eq!(elsewhere.welcome().friends.friends().count(), 1);
    assert!(matches!(
        kou.end(),
        LinkEnd::TurnedAway(SignInRefusal::UsedElsewhere)
    ));
    elsewhere.learn(|news| match news {
        LinkNews::Friends(friends) => friends.first()?.presence.as_ref().map(|_| ()),
        _ => None,
    });
}

#[test]
fn a_ranked_battle_counts_even_when_the_server_starts_again() {
    let mut server = TestedServer::start();
    let (kou, mana) = (server.come("Kou", true), server.come("Mana", true));
    kou.welcome();
    mana.welcome();
    for player in [&kou, &mana] {
        player
            .link
            .request(PlayerRequest::Seek(Box::new(tested_player::fingerprint())));
    }
    let (contest, _) = play(&mana, &kou);
    assert_eq!(contest.kind, ContestKind::Ranked);

    server.restart();
    // The players come back by themselves, and nothing is lost.
    assert_eq!(kou.welcome().standing.losses, 1);
    assert_eq!(mana.welcome().standing.rank, Some(1));
    kou.link.request(PlayerRequest::Rank);
    let names = kou.told(|message| match message {
        ServerMessage::Ranking { players, .. } => Some(
            players
                .iter()
                .map(|player| player.name.to_string())
                .collect::<Vec<_>>(),
        ),
        _ => None,
    });
    assert_eq!(names, ["Mana", "Kou"]);
}

#[test]
fn the_winner_of_a_tournament_gets_the_files_of_its_prize() {
    let server = TestedServer::start();
    let (kou, mana) = (server.come("Kou", true), server.come("Mana", true));
    let tournaments = kou.welcome().tournaments;
    assert_eq!(tournaments[0].step, TournamentStep::Open { starts_in: None });
    mana.welcome();
    for player in [&kou, &mana] {
        player.link.request(PlayerRequest::Enter {
            name: tournaments[0].name.clone(),
            fingerprint: Box::new(tested_player::fingerprint()),
        });
    }
    let (_, prizes) = play(&kou, &mana);
    let prizes = prizes.unwrap_or_else(|| {
        kou.told(|message| match message {
            ServerMessage::Prizes(prizes) => Some(prizes),
            _ => None,
        })
    });
    let [Prize { name, digest }] = &prizes[..] else {
        panic!("{prizes:?}");
    };
    assert_eq!(name, "star");
    let files = fetched(&kou, *digest, Some(kou.key)).expect("the files");
    assert!(files.0["content/borgs/star.toml"].starts_with(b"speed"));
    // The other one has not won it, and does not play with the winner any more.
    for owner in [Some(mana.key), Some(kou.key), None] {
        assert_eq!(fetched(&mana, *digest, owner), None);
    }
}

#[test]
fn everybody_gets_the_mods_of_the_server() {
    let server = TestedServer::start();
    let kou = server.come("Kou", true);
    let welcome = kou.welcome();
    assert!(welcome.prizes.is_empty());
    let [Prize { name, digest }] = &welcome.gifts[..] else {
        panic!("{:?}", welcome.gifts);
    };
    assert_eq!(name, "comet");
    let files = fetched(&kou, *digest, None).expect("the files");
    assert!(files.0.contains_key("content/missions/comet.toml"));
}

/// The files that the server gives to a player, `owner` having won them.
fn fetched(player: &TestedPlayer, digest: PrizeDigest, owner: Option<PublicKey>) -> Option<PrizeFiles> {
    player.link.fetch(PrizeRequest { digest, owner });
    player.learn(|news| match news {
        LinkNews::Prize { files, .. } => Some(files),
        _ => None,
    })
}
