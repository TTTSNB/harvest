//! Which account takes a paper that fits several by rule. Apart from the command so that tests reach it.

/// The account that takes a paper: of those that fit, the one whose papers came first that the records
/// accept. Not the first of the list, whose order is that of random ids: the same papers must be filed
/// the same way in every run. `came` is when each account's first paper was filed.
pub fn first_accepted<A: Clone>(mut fit: Vec<A>, came: impl Fn(&A) -> usize, mut accepts: impl FnMut(&A) -> bool) -> Option<A> {
    fit.sort_by_key(|a| came(a));
    fit.into_iter().find(|a| accepts(a))
}
