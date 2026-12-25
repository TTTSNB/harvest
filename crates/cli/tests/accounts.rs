//! Which account takes a paper that fits several: never by the order of random ids.
use harvest_cli::accounts::first_accepted;

/// Two accounts fit by rule and one of them refuses the file: whatever order the ids give them, in
/// a hundred runs, the one that accepts takes it. Where both accept, the one whose papers came first.
#[test]
fn the_account_that_accepts_takes_the_paper_in_every_order_of_ids() {
    // (id, when its first paper came); ids are what is fresh in each run.
    let mut seed = 7u64;
    let mut below = |n: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % n
    };
    for _ in 0..100 {
        let (a, b) = (below(1_000_000), 1_000_000 + below(1_000_000));
        let mut fit = vec![(a, 0usize), (b, 1)];
        if below(2) == 0 {
            fit.reverse();
        }
        let came = |x: &(u64, usize)| x.1;
        // The earlier account refuses.
        assert_eq!(first_accepted(fit.clone(), came, |x| x.1 != 0).map(|x| x.1), Some(1));
        // Both accept: the first to come.
        assert_eq!(first_accepted(fit.clone(), came, |_| true).map(|x| x.1), Some(0));
        // Neither.
        assert_eq!(first_accepted(fit, came, |_| false), None);
    }
}
