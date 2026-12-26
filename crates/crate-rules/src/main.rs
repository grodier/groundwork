use std::{
    collections::BTreeSet,
    error::Error,
    fs,
    path::Path,
    process::{Command, ExitCode, Stdio},
};

use serde_json::Value;

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let output = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .stderr(Stdio::inherit())
        .output()?;
    if !output.status.success() {
        return Err("cargo metadata failed".into());
    }
    let workspace: Value = serde_json::from_slice(&output.stdout)?;
    let packages = list(&workspace["packages"]);
    let crate_names: Vec<&str> = packages
        .iter()
        .map(|package| text(&package["name"]))
        .collect();

    let mut problems = BTreeSet::new();
    let root_manifest =
        fs::read_to_string(Path::new(text(&workspace["workspace_root"])).join("Cargo.toml"))?;
    if !root_manifest.contains("\n[workspace.lints.rust]\nunsafe_code = \"forbid\"") {
        problems.insert(
            "The shared lint settings no longer reject `unsafe` in every crate. \
             Put `unsafe_code = \"forbid\"` first under `[workspace.lints.rust]` \
             in the root Cargo.toml, and list a crate that needs `unsafe` under `unsafe-crates`."
                .to_owned(),
        );
    }

    for package in packages {
        let name = text(&package["name"]);

        for dependency in list(&package["dependencies"]) {
            let library = text(&dependency["name"]);
            let is_own_crate = dependency["source"].is_null() && crate_names.contains(&library);
            if !is_own_crate {
                problems.extend(library_problem(
                    name,
                    library,
                    &workspace["metadata"]["library-users"][library],
                ));
            }
        }

        let manifest = fs::read_to_string(text(&package["manifest_path"]))?;
        let may_use_unsafe = list(&workspace["metadata"]["unsafe-crates"])
            .iter()
            .any(|allowed| allowed == name);
        if !may_use_unsafe && !manifest.contains("\n[lints]\nworkspace = true") {
            problems.insert(format!(
                "`{name}` opts out of the shared lint settings, which reject `unsafe`. \
                 Put `workspace = true` first under `[lints]` in its Cargo.toml, \
                 or list it under `unsafe-crates` in the root Cargo.toml."
            ));
        }
    }

    for problem in &problems {
        eprintln!("error: {problem}");
    }
    Ok(if problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn library_problem(crate_name: &str, library: &str, users: &Value) -> Option<String> {
    let users: Vec<&str> = list(users).iter().map(text).collect();
    if users.is_empty() {
        return Some(format!(
            "`{crate_name}` uses `{library}`, which isn't listed, so no crate may use it. \
             To borrow it, list it under `library-users` in the root Cargo.toml."
        ));
    }
    if users.contains(&crate_name) || users.contains(&"*") {
        return None;
    }
    Some(format!(
        "`{crate_name}` uses `{library}`, which only `{}` may use. \
         The list is under `library-users` in the root Cargo.toml.",
        users.join("` and `")
    ))
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}
