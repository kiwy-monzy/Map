use std::path::Path;

fn main() {
    std::fs::create_dir_all(Path::new("src/taxi_proto")).ok();

    // Compile both proto files to default locations
    // They have different package names so no conflicts
    tonic_build::configure()
        .build_client(true)
        .build_server(true)
        .compile_protos(&[Path::new("proto/taxi.proto").to_str().unwrap()], &[Path::new("proto").to_str().unwrap()]).unwrap();

    tonic_build::configure()
        .build_client(true)
        .build_server(true)
        .compile_protos(&[Path::new("proto/pickup.proto").to_str().unwrap()], &[Path::new("proto").to_str().unwrap()]).unwrap();
}