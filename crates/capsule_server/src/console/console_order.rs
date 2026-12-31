use std::str::FromStr;

use capsule_network::account::{PlayerName, PlayerNameError};

/// Something that the owner of the server asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsoleOrder {
    /// What can be asked.
    Help,
    /// Who is there.
    Players,
    /// Forgets a player, whose name is free from then on.
    Release(PlayerName),
    /// Gives a prize to a player.
    Give {
        /// The folder of the prize.
        prize: String,
        /// The player.
        name: PlayerName,
    },
    /// Takes a prize back from a player.
    Take {
        /// The folder of the prize.
        prize: String,
        /// The player.
        name: PlayerName,
    },
    /// Tells the players that the server closes for a while in some minutes, or that it no longer does.
    Maintenance(Option<u32>),
    /// Stops the server.
    Stop,
}

/// What the owner of the server writes means nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConsoleOrderError {
    /// There is no such order, or something is missing after it.
    #[error("`{text}` means nothing; {}", ConsoleOrder::HELP)]
    Unknown {
        /// What is written.
        text: String,
    },
    /// Nobody can have the name.
    #[error("nobody can be named that")]
    Name(#[from] PlayerNameError),
}

impl ConsoleOrder {
    /// Everything that can be asked.
    pub const HELP: &str = "orders: players | release NAME | give PRIZE NAME | take PRIZE NAME | maintenance MINUTES | maintenance off | stop | help";
    /// Minutes that the players have before a maintenance when the owner does not tell.
    const USUAL_MINUTES: u32 = 5;
    /// What the owner writes for no maintenance.
    const OFF: &str = "off";
}

impl FromStr for ConsoleOrder {
    type Err = ConsoleOrderError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();
        let (order, rest) = text.split_once(' ').unwrap_or((text, ""));
        // A name can have spaces, and a prize cannot.
        let given = || rest.trim().split_once(' ');
        let order = match order {
            "help" => Self::Help,
            "players" => Self::Players,
            "stop" => Self::Stop,
            "maintenance" => match rest.trim() {
                "" => Self::Maintenance(Some(Self::USUAL_MINUTES)),
                Self::OFF => Self::Maintenance(None),
                minutes if let Ok(minutes) = minutes.parse() => Self::Maintenance(Some(minutes)),
                _ => {
                    return Err(ConsoleOrderError::Unknown {
                        text: text.to_owned(),
                    });
                }
            },
            "release" => Self::Release(rest.trim().parse()?),
            "give" if let Some((prize, name)) = given() => Self::Give {
                prize: prize.to_owned(),
                name: name.trim().parse()?,
            },
            "take" if let Some((prize, name)) = given() => Self::Take {
                prize: prize.to_owned(),
                name: name.trim().parse()?,
            },
            _ => {
                return Err(ConsoleOrderError::Unknown {
                    text: text.to_owned(),
                });
            }
        };
        Ok(order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_owner_writes_orders() {
        let name = |text: &str| text.parse().expect("a name");
        let orders = [
            (" players ", ConsoleOrder::Players),
            ("stop", ConsoleOrder::Stop),
            ("maintenance", ConsoleOrder::Maintenance(Some(5))),
            ("maintenance 12", ConsoleOrder::Maintenance(Some(12))),
            ("maintenance off", ConsoleOrder::Maintenance(None)),
            ("release Kou", ConsoleOrder::Release(name("Kou"))),
            (
                "give star Kou the 2nd",
                ConsoleOrder::Give {
                    prize: "star".to_owned(),
                    name: name("Kou the 2nd"),
                },
            ),
            (
                "take star  Kou",
                ConsoleOrder::Take {
                    prize: "star".to_owned(),
                    name: name("Kou"),
                },
            ),
        ];
        for (text, order) in orders {
            assert_eq!(text.parse(), Ok(order), "{text}");
        }
        for wrong in ["", "give star", "give", "dance", "maintenance soon"] {
            let parsed = wrong.parse::<ConsoleOrder>();
            assert!(
                matches!(parsed, Err(ConsoleOrderError::Unknown { .. })),
                "{wrong}"
            );
        }
        assert!(matches!(
            "release".parse::<ConsoleOrder>(),
            Err(ConsoleOrderError::Name(_))
        ));
    }
}
