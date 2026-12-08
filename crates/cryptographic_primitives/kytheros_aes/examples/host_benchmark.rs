//! Host-only microbenchmark using public, synthetic inputs.

use kytheros_aes::Aes256;
use std::hint::black_box;
use std::time::Instant;

const ITERATIONS: u32 = 100_000;

fn measure(label: &str, bytes_per_iteration: u32, mut operation: impl FnMut()) {
    let start = Instant::now();
    for _ in 0..ITERATIONS {
        operation();
    }
    let elapsed = start.elapsed().as_secs_f64();
    let nanos = elapsed * 1e9 / f64::from(ITERATIONS);
    if bytes_per_iteration == 0 {
        println!("{label}: {nanos:.1} ns/op");
    } else {
        let mib = f64::from(bytes_per_iteration * ITERATIONS) / 1048576.0;
        println!("{label}: {nanos:.1} ns/op, {:.1} MiB/s", mib / elapsed);
    }
}

fn main() {
    let key = [0x31; 32];
    measure("key expansion", 0, || {
        black_box(Aes256::new(black_box(&key)));
    });

    let cipher = Aes256::new(&key);
    measure("single block", 16, || {
        let mut block = black_box([0x93; 16]);
        black_box(&cipher).encrypt_block(&mut block);
        black_box(block);
    });
    measure("two blocks", 32, || {
        let [mut a, mut b] = black_box([[0x93; 16], [0x6a; 16]]);
        black_box(&cipher).encrypt_blocks(&mut a, &mut b);
        black_box([a, b]);
    });

    let mut blocks = [[0x93; 16]; 64];
    measure("steady-state 64 blocks", 1024, || {
        for pair in black_box(&mut blocks).as_chunks_mut::<2>().0 {
            let [first, second] = pair;
            black_box(&cipher).encrypt_blocks(first, second);
        }
        black_box(&blocks);
    });
}
