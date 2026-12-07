//! Locate the board linker script and emit a map for evidence review.

fn main() {
    let map = if cfg!(feature = "optimized-payload") {
        "target/marginal-icache-optimized-payload/benchmark.map"
    } else if cfg!(feature = "icache") {
        "target/marginal-icache/benchmark.map"
    } else if cfg!(feature = "marginal") {
        "target/marginal/benchmark.map"
    } else {
        "benchmark.map"
    };
    if let Some(dir) = std::path::Path::new(map).parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    println!("cargo:rerun-if-changed=memory.x");
    println!("cargo:rerun-if-changed=retained.x");
    println!(
        "cargo:rustc-link-arg-bin={0}=-Tretained.x",
        env!("CARGO_PKG_NAME")
    );
    println!("cargo:rerun-if-env-changed=BENCH_BUILD_ID");
    println!("cargo:rustc-link-search={}", env!("CARGO_MANIFEST_DIR"));
    println!(
        "cargo:rustc-link-arg-bin={0}=-Map={map}",
        env!("CARGO_PKG_NAME")
    );
}
