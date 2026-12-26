use std::{
    collections::BTreeSet,
    error::Error,
    fs,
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
    let parts = list(&workspace["packages"]);
    let part_names: Vec<&str> = parts.iter().map(|part| text(&part["name"])).collect();

    let mut problems = BTreeSet::new();
    for part in parts {
        let name = text(&part["name"]);

        for dependency in list(&part["dependencies"]) {
            let library = text(&dependency["name"]);
            let is_own_part = dependency["source"].is_null() && part_names.contains(&library);
            if !is_own_part {
                problems.extend(library_problem(
                    name,
                    library,
                    &workspace["metadata"]["libraries"][library],
                ));
            }
        }

        let may_use_unsafe = list(&workspace["metadata"]["unsafe-parts"])
            .iter()
            .any(|allowed| allowed == name);
        if !may_use_unsafe && !uses_shared_lints(text(&part["manifest_path"]))? {
            problems.insert(format!(
                "`{name}` opts out of the shared lint settings, which reject `unsafe`. \
                 Add `workspace = true` under `[lints]` in its Cargo.toml, \
                 or list it under `unsafe-parts` in the root Cargo.toml."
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

fn library_problem(part: &str, library: &str, allowed: &Value) -> Option<String> {
    let allowed: Vec<&str> = list(allowed).iter().map(text).collect();
    if allowed.is_empty() {
        return Some(format!(
            "`{part}` uses `{library}`, which isn't listed, so no part may use it. \
             To borrow it, list it under `libraries` in the root Cargo.toml."
        ));
    }
    if allowed.contains(&part) || allowed.contains(&"*") {
        return None;
    }
    Some(format!(
        "`{part}` uses `{library}`, which only `{}` may use. \
         The list is under `libraries` in the root Cargo.toml.",
        allowed.join("` and `")
    ))
}

fn uses_shared_lints(manifest_path: &str) -> Result<bool, Box<dyn Error>> {
    let manifest: toml::Table = fs::read_to_string(manifest_path)?.parse()?;
    let workspace = manifest
        .get("lints")
        .and_then(|lints| lints.get("workspace"));
    Ok(workspace.and_then(toml::Value::as_bool) == Some(true))
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}
