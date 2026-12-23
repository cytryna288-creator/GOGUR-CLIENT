fn main() {
    // Values baked into the binary at build time (all of them are public, none are secrets).
    for var in [
        "VOXEL_MSA_CLIENT_ID",
        "VOXEL_ADMIN_PUBKEY",
        "VOXEL_CONFIG_URL",
        "VOXEL_UPDATE_URL",
        "VOXEL_UPDATE_PUBKEY",
    ] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    tauri_build::build()
}
