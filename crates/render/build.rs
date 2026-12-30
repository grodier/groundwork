use std::{env, error::Error, path::Path, process::Command};

fn main() -> Result<(), Box<dyn Error>> {
    let shader = "src/scene.slang";
    let slangc = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.slang/bin/slangc");
    println!("cargo:rerun-if-changed={shader}");
    println!("cargo:rerun-if-changed={slangc}");

    let status = Command::new(slangc)
        .args([shader, "-target", "spirv", "-fvk-use-entrypoint-name"])
        .args(["-warnings-as-errors", "all", "-o"])
        .arg(Path::new(&env::var("OUT_DIR")?).join("scene.spv"))
        .status()
        .map_err(|error| {
            format!("The Slang shader compiler is missing. Run ./setup.sh to fix this. ({error})")
        })?;
    if !status.success() {
        return Err(format!("{shader} didn't compile").into());
    }
    Ok(())
}
