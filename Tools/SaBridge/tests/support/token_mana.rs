pub fn lands(cost: &str) -> Vec<&'static str> {
    let mut pool = vec![];
    for item in cost.split_whitespace().take_while(|x| !x.contains('<')) {
        if item == "T" {
            continue;
        }
        if let Ok(n) = item.parse::<usize>() {
            pool.extend(vec!["Forest"; n]);
            continue;
        }
        pool.push(match item.trim_start_matches('2').as_bytes()[0] {
            b'B' => "Swamp",
            b'W' => "Plains",
            b'U' => "Island",
            b'R' => "Mountain",
            b'G' => "Forest",
            _ => panic!("{item}"),
        });
    }
    pool
}
