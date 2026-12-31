use super::AccountChoice;
use crate::directory::NameRecord;
use crate::message::SignInRefusal;

/// Why a computer cannot use an account, from what the directory tells of its name.
///
/// The key comes from the password, so that another one has not the same password.
pub fn refusal(account: &AccountChoice, record: Option<NameRecord>) -> Option<SignInRefusal> {
    match record {
        Some(record) if record.key == account.key.public() => None,
        Some(_) if account.is_new || account.is_known => Some(SignInRefusal::TakenName),
        Some(_) => Some(SignInRefusal::WrongPassword),
        None if account.is_new || account.is_known => None,
        None => Some(SignInRefusal::UnknownAccount),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::AccountKey;

    #[test]
    fn the_directory_tells_who_can_use_a_name() {
        let key = |password: &str| {
            let password = password.parse().expect("a password");
            AccountKey::new(&"Kou".parse().expect("a name"), &password).expect("a key")
        };
        let account = AccountChoice {
            name: "Kou".parse().expect("a name"),
            key: key("a password"),
            is_new: false,
            is_known: false,
        };
        let record = |key: &AccountKey| {
            Some(NameRecord {
                key: key.public(),
                session: 1,
            })
        };
        let (own, other) = (record(&account.key), record(&key("another one")));
        assert_eq!(refusal(&account, own), None);
        assert_eq!(refusal(&account, other), Some(SignInRefusal::WrongPassword));
        assert_eq!(refusal(&account, None), Some(SignInRefusal::UnknownAccount));
        let new = AccountChoice {
            is_new: true,
            ..account.clone()
        };
        assert_eq!(refusal(&new, own), None);
        assert_eq!(refusal(&new, other), Some(SignInRefusal::TakenName));
        assert_eq!(refusal(&new, None), None);
        // The directory forgets those who have not come for long.
        let known = AccountChoice {
            is_known: true,
            ..account
        };
        assert_eq!(refusal(&known, None), None);
        assert_eq!(refusal(&known, other), Some(SignInRefusal::TakenName));
    }
}
