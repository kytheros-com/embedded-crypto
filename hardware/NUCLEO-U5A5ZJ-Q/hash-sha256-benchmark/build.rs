//! Locate the board linker script and emit a map for evidence review.

fn main() {
    let shared = "../fast-aes-gcm-benchmark";
    for name in ["memory.x", "retained.x"] {
        println!("cargo:rerun-if-changed={shared}/{name}");
    }
    println!("cargo:rustc-link-search={shared}");
    println!(
        "cargo:rustc-link-arg-bin={0}=-Tretained.x",
        env!("CARGO_PKG_NAME")
    );
    println!("cargo:rerun-if-env-changed=BENCH_BUILD_ID");
    println!("cargo:rustc-link-search={}", env!("CARGO_MANIFEST_DIR"));
    println!(
        "cargo:rustc-link-arg-bin={0}=-Map=benchmark.map",
        env!("CARGO_PKG_NAME")
    );
}
