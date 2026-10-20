fn main() {
    prost_build::Config::new()
        .compile_protos(&["proto/vector_tile.proto"], &["proto"])
        .expect("compile vector_tile.proto");
}
