// Compiles the shared shader to SPIR-V so the program can embed it.
use std::{env, path::PathBuf, process::Command};

fn main() {
    let shader = "../shared/cube.slang";
    println!("cargo:rerun-if-changed={shader}");
    println!("cargo:rerun-if-env-changed=SLANGC");
    println!("cargo:rerun-if-env-changed=VULKAN_SDK");

    // $SLANGC wins, then the Vulkan SDK's copy, then whatever is on PATH.
    let sdk_slangc = env::var("VULKAN_SDK")
        .map(|sdk| PathBuf::from(sdk).join("bin/slangc"))
        .ok()
        .filter(|path| path.exists());
    let slangc = env::var("SLANGC")
        .map(PathBuf::from)
        .ok()
        .or(sdk_slangc)
        .unwrap_or_else(|| "slangc".into());

    let output = PathBuf::from(env::var("OUT_DIR").unwrap()).join("cube.spv");
    let status = Command::new(&slangc)
        .arg(shader)
        .args(["-target", "spirv", "-profile", "spirv_1_5"])
        // Without this slangc renames every entry point to "main".
        .arg("-fvk-use-entrypoint-name")
        .args(["-entry", "vertexMain", "-stage", "vertex"])
        .args(["-entry", "fragmentMain", "-stage", "fragment"])
        .arg("-o")
        .arg(&output)
        .status()
        .unwrap_or_else(|e| panic!("could not run {}: {e}", slangc.display()));
    assert!(status.success(), "slangc failed");
}
