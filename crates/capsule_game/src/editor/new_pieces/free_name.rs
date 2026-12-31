/// The first name that nothing has: some name, or the same one with a number after it.
pub fn free_name(stem: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let mut name = stem.to_owned();
    let mut number = 1;
    while is_taken(&name) {
        number += 1;
        name = format!("{stem} {number}");
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_something_has_gets_a_number() {
        let known = ["Text", "Text 2"];
        assert_eq!(free_name("Text", |name| known.contains(&name)), "Text 3");
        assert_eq!(free_name("Borg", |name| known.contains(&name)), "Borg");
    }
}
