//! Standalone projects use a local LostSDK checkout and no registry dependencies.
use std::{
    env, fs, io,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

fn sdk_root(explicit: Option<PathBuf>) -> io::Result<PathBuf> {
    let root = explicit
        .or_else(|| env::var_os("LOSTSDK_ROOT").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."));
    if !root.join("crates/orbis/Cargo.toml").is_file() {
        return Err(io::Error::other(
            "LostSDK checkout missing. Specify --lostsdk <checkout> or LOSTSDK_ROOT",
        ));
    }
    fs::canonicalize(root)
}

fn project_name(dest: &Path) -> io::Result<&str> {
    let name = dest
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let upper = name.to_ascii_uppercase();
    if !name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
        || matches!(
            upper.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "BUILD" | "DEPS" | "EXAMPLES" | "INCREMENTAL" | "TEST"
        )
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && matches!(upper.as_bytes()[3], b'1'..=b'9'))
    {
        return Err(io::Error::other(
            "choose a non-reserved project name starting with an ASCII letter, followed by letters, digits, '-' or '_'",
        ));
    }
    Ok(name)
}

fn write_new(path: &Path, contents: &str) -> io::Result<()> {
    fs::File::create_new(path)?.write_all(contents.as_bytes())
}

pub fn create(dest: &Path, sdk: Option<PathBuf>) -> io::Result<()> {
    generate(dest, sdk)?;
    println!(
        "Created {}\nRun cargo orbis verify {} from the project root.",
        dest.display(),
        project_name(dest)?
    );
    Ok(())
}

fn generate(dest: &Path, sdk: Option<PathBuf>) -> io::Result<()> {
    let name = project_name(dest)?;
    let root = sdk_root(sdk)?;
    let parent = dest.parent().unwrap_or(Path::new(""));
    let parent = env::current_dir()?.join(parent);
    fs::create_dir_all(&parent)?;
    let example = fs::canonicalize(&parent)? == root.join("examples");
    let package = format!("[package]\nname = \"{name}\"\n");
    let manifest = if example {
        format!(
            "{package}version.workspace = true\nedition.workspace = true\nlicense.workspace = true\n\n[lints]\nworkspace = true\n\n[dependencies]\norbis = {{ path = \"../../crates/orbis\" }}\n"
        )
    } else {
        let path = root.join("crates/orbis");
        let path = path
            .to_str()
            .filter(|s| !s.chars().any(char::is_control))
            .ok_or_else(|| io::Error::other("LostSDK path must be printable UTF-8"))?;
        format!(
            r#"{package}version = "0.1.0"
edition = "2024"

[workspace]

[dependencies]
orbis = {{ path = {path:?} }}

[lints.rust]
unexpected_cfgs = {{ level = "deny", check-cfg = ['cfg(orbis)'] }}

[profile.release]
panic = "abort"
opt-level = "s"
lto = "fat"
codegen-units = 1
"#
        )
    };

    // Create exclusively, including each file. Existing projects are never merged.
    fs::create_dir(dest)?;
    fs::create_dir(dest.join("src"))?;
    write_new(&dest.join("Cargo.toml"), &manifest)?;
    write_new(
        &dest.join("src/main.rs"),
        include_str!("../../../examples/hello/src/main.rs"),
    )?;
    if !example {
        write_new(&dest.join(".gitignore"), "/target/\n")?;
        write_new(
            &dest.join("rust-toolchain.toml"),
            include_str!("../../../rust-toolchain.toml"),
        )?;
    }
    let status = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(dest)
        .args(["generate-lockfile", "--offline", "--quiet"])
        .status()?;
    if !status.success() {
        return Err(io::Error::other(
            "project files created, Cargo.lock generation failed",
        ));
    }
    Ok(())
}

/// Exercise the installed CLI, compiler, target libraries, CRT and linker together.
pub fn doctor(lib: &Path) -> io::Result<()> {
    let root = sdk_root(None)?;
    println!("LostSDK   {}\nSDK libs  {}", root.display(), lib.display());
    let temp = env::temp_dir().join(format!("lostsdk-doctor-{}", std::process::id()));
    fs::create_dir(&temp)?;
    let result = (|| {
        let app = temp.join("orbis-probe");
        generate(&app, Some(root))?;
        let status = Command::new(env::current_exe()?)
            .args(["build", "orbis-probe"])
            .current_dir(&app)
            .env("PS4_HOMEBREW_SDK", lib.parent().unwrap().parent().unwrap())
            .status()?;
        if !status.success() {
            return Err(io::Error::other(
                "probe failed. Check Rust 1.100.1, x86_64-unknown-freebsd and SDK v0.11",
            ));
        }
        println!("PASS  Generated, linked and inspected a temporary ELF. Hardware untested.");
        Ok(())
    })();
    // Only remove the fresh, exclusively created directory from this invocation.
    fs::remove_dir_all(temp)?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_or_reserved_names() {
        for name in [
            "", ".", "..", "--flag", "9bad", "my app", "LPT2", "con", "test", "bad.toml",
        ] {
            assert!(project_name(Path::new(name)).is_err(), "{name}");
        }
        assert_eq!(
            project_name(Path::new("with spaces/my-app_1")).unwrap(),
            "my-app_1"
        );
    }

    #[test]
    fn generates_a_locked_project_and_refuses_to_merge() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = root
            .join("target")
            .join(format!("new project {}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let app = dir.join("first-app");
        assert!(create(&app, Some(dir.clone())).is_err());
        assert!(!app.exists());
        create(&app, Some(root.clone())).unwrap();
        assert!(app.join("Cargo.lock").is_file());
        let source = app.join("src/main.rs");
        fs::write(&source, "keep my edits").unwrap();
        assert_eq!(
            create(&app, Some(root)).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read_to_string(source).unwrap(), "keep my edits");
        fs::remove_dir_all(dir).unwrap();
    }
}
