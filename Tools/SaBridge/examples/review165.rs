#[path = "../tests/support/review165.rs"]
mod review165;
fn main() {
    let mut db = mtgb_sa::catalog_db(&[]);
    let mut bad = 0;
    for p in mtgb_sa::CARDS
        .iter()
        .filter(|p| p.chain.is_some_and(|c| c.event == "review165"))
    {
        eprintln!("TEST {}", p.name);
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            review165::verify(&mut db, p)
        }))
        .is_err()
        {
            bad += 1;
            eprintln!("FAILED_PROFILE {}", p.name)
        }
    }
    assert_eq!(bad, 0);
}
