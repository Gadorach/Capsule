use capsule_network::service::{Contest, ContestKind};
use rhai::{Dynamic, INT, Map};

/// What the first screen of a battle that counts for the server is told of it, which is the same on both computers.
pub(super) fn contest_arguments(contest: &Contest) -> Map {
    let Contest { kind, rules, .. } = contest;
    let (kind, left) = match kind {
        ContestKind::Ranked => ("ranked", 0),
        ContestKind::Tournament { left, .. } => ("tournament", *left),
    };
    let fields: [(_, Dynamic); 5] = [
        ("kind".into(), kind.into()),
        ("left".into(), INT::from(left).into()),
        ("energy".into(), INT::from(rules.energy).into()),
        ("seconds".into(), INT::from(rules.seconds).into()),
        ("level".into(), INT::from(rules.level).into()),
    ];
    Map::from(fields)
}
