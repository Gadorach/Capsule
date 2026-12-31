/// Positions of those that aim at each thing of a list, `targets` being what each of them aims at, in order.
pub(super) fn aimers(count: usize, targets: impl IntoIterator<Item = Option<usize>>) -> Vec<Vec<usize>> {
    let mut aimers = vec![Vec::new(); count];
    for (position, target) in targets.into_iter().enumerate() {
        if let Some(aimed) = target.and_then(|target| aimers.get_mut(target)) {
            aimed.push(position);
        }
    }
    aimers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_thing_has_those_that_aim_at_it() {
        let targets = [Some(1), None, Some(1), Some(0), Some(7)];
        assert_eq!(aimers(3, targets), [vec![3], vec![0, 2], vec![]]);
    }
}
