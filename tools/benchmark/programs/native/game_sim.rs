fn simulate(actors: usize, frames: usize) -> i64 {
    let mut positions = Vec::new();
    let mut velocities = Vec::new();
    let mut occupancy = vec![0_i64; 4096];
    let mut seed = 17_i64;
    for _ in 0..actors {
        seed = (seed * 48271) % 2147483647;
        positions.push(seed % 4096);
        velocities.push(1 + seed % 3);
    }
    let mut checksum = 0;
    for _ in 0..frames {
        occupancy.fill(0);
        let mut pairs = 0;
        for (cell, velocity) in positions.iter_mut().zip(&mut velocities) {
            let dx = *velocity;
            let next = (*cell % 64 + dx) % 64 + (*cell - *cell % 64 + 64) % 4096;
            *cell = next;
            let crowd = &mut occupancy[next as usize];
            pairs += *crowd;
            if *crowd > 0 {
                *velocity = 4 - dx;
            }
            *crowd += 1;
            checksum = (checksum + next + dx) % 2147483647;
        }
        checksum = (checksum + pairs) % 2147483647;
    }
    checksum
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if let [_, actors, frames] = args.as_slice() {
        if let (Ok(actors), Ok(frames)) = (actors.parse(), frames.parse()) {
            if (1..=65536).contains(&actors) && (1..=10000).contains(&frames) {
                println!("{}", simulate(actors, frames));
                return;
            }
        }
    }
    std::process::exit(1);
}
