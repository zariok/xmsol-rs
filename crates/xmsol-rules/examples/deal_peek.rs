//! Development aid: the dealt cards of a game for a few deal numbers.
use xmsol_core::board::Board;
fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let games = xmsol_rules::load_file(root.join("assets/rules/standard.xml")).unwrap();
    let mut a = std::env::args().skip(1);
    let name = a.next().unwrap();
    let piles: Vec<usize> = a.map(|x| x.parse().unwrap()).collect();
    let g = xmsol_rules::find_game(&games, &name).unwrap();
    for seed in 1..6 {
        let mut b = Board::new();
        b.new_game_with_seed(g, seed);
        let s: Vec<String> = piles
            .iter()
            .map(|&i| {
                let c = b.cell(i);
                c.cards
                    .iter()
                    .map(|k| {
                        format!(
                            "{}{}",
                            k.rank(),
                            ["?", "h", "d", "c", "s"]
                                .get(k.suit() as usize)
                                .unwrap_or(&"x")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .collect();
        println!("seed {seed}: {}", s.join(" | "));
    }
}
