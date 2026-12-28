use net::delta::{decode, encode};
use sim::random::Rng;

#[test]
fn differences_restore_the_original() {
    let mut rng = Rng::new(4);
    for _ in 0..3000 {
        let old: Vec<u8> = (0..rng.index(900)).map(|_| rng.index(256) as u8).collect();
        let mut new = old.clone();
        for _ in 0..rng.index(20) {
            if !new.is_empty() {
                let at = rng.index(new.len());
                new[at] = rng.index(256) as u8;
            }
        }
        new.resize(rng.index(900), 7);
        assert_eq!(decode(&old, &encode(&old, &new)).as_ref(), Some(&new));
    }
    let same = vec![9; 3000];
    assert!(encode(&same, &same).len() < 40);
}
