use iroh::endpoint::{ConnectionError, VarInt};

/// Why a computer ends a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Farewell {
    /// Its player goes.
    Gone,
    /// There is already another connection between the same two computers.
    Twice,
    /// The other player has come from another computer.
    Elsewhere,
    /// The other computer does not talk as the game does.
    Fault,
}

impl Farewell {
    const ALL: [Self; 4] = [Self::Gone, Self::Twice, Self::Elsewhere, Self::Fault];

    /// The number that tells it.
    pub fn code(self) -> VarInt {
        VarInt::from(self as u8)
    }

    /// What another computer has told, unless the connection is over for another reason.
    pub fn told(error: &ConnectionError) -> Option<Self> {
        let ConnectionError::ApplicationClosed(close) = error else {
            return None;
        };
        let mut all = Self::ALL.into_iter();
        all.find(|farewell| farewell.code() == close.error_code)
    }
}
