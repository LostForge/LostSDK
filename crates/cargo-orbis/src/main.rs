//! Build a no_std binary against the public PS4 homebrew SDK.
#![forbid(unsafe_code)]
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{self, Command},
};

mod orbis_elf;
mod project;

const TARGET: &str = "x86_64-unknown-freebsd";
const HELP: &str = "cargo orbis doctor\ncargo orbis new <path> [--lostsdk <checkout>]\ncargo orbis <build|verify|clippy|elf> <binary>\ncargo orbis shadps4 <binary> [--test]\nSet PS4_HOMEBREW_SDK to the extracted SDK v0.11 root. Run builds from your project root.";

fn flags(lib: &Path, emulator: Option<&Path>) -> io::Result<String> {
    let lib = lib
        .to_str()
        .ok_or_else(|| io::Error::other("SDK path must be UTF-8"))?;
    let mut flags = vec![
        "--cfg=orbis".to_string(),
        "--check-cfg=cfg(orbis)".into(),
        "-Ctarget-cpu=btver2".into(),
        "-Cno-redzone=yes".into(),
        "-Crelocation-model=pic".into(),
        "-Cpanic=abort".into(),
        "-Clinker=rust-lld".into(),
        "-Clinker-flavor=ld.lld".into(),
    ];
    if emulator.is_some() {
        flags.extend(["--cfg=shadps4".into(), "--check-cfg=cfg(shadps4)".into()]);
    }
    // Mirror SDK v0.11 bin/orbis-ld and bin/orbis-clang. Keep each path one argument.
    for arg in [
        "-m",
        "elf_x86_64_fbsd",
        "--eh-frame-hdr",
        "--build-id=sha1",
        "--hash-style=sysv",
        "--unresolved-symbols=report-all",
        "-z",
        "now",
        "-z",
        "start-stop-visibility=hidden",
        "-z",
        "rodynamic",
        "-z",
        "common-page-size=0x4000",
        "-z",
        "max-page-size=0x4000",
        "-pie",
        "--default-script",
        &format!("{lib}/main.script"),
        &format!("{lib}/crt1.o"),
        &format!("-L{lib}"),
        "--no-as-needed",
        "-lc",
        "-lkernel",
        "-lSceLibcInternal",
        "-lSceSysmodule",
        "-lSceNet",
        "--as-needed",
        "-lScePad",
        "-lSceUserService",
        "-lSceVideoOut",
    ] {
        if emulator.is_some()
            && (arg.ends_with("/crt1.o") || arg == "-lc" || arg == "--no-as-needed")
        {
            continue;
        }
        flags.push(format!("-Clink-arg={arg}"));
    }
    if let Some(stub) = emulator {
        flags.push(format!("-Clink-arg={}", stub.display()));
    }
    Ok(flags.join("\x1f"))
}

fn build(bin: &str, dir: &Path, flags: &str, lint: bool, test: bool) -> io::Result<PathBuf> {
    let mut cargo = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    if test {
        cargo.env("LOSTSDK_TEST_MODE", "shadps4");
    } else {
        cargo.env_remove("LOSTSDK_TEST_MODE");
    }
    cargo
        .env("CARGO_ENCODED_RUSTFLAGS", flags)
        .args([
            if lint { "clippy" } else { "build" },
            "--release",
            "--locked",
            "--target",
            TARGET,
            "--bin",
            bin,
            "--target-dir",
        ])
        .arg(dir);
    if lint {
        cargo.args(["--", "-D", "warnings"]);
    }
    if !cargo.status()?.success() {
        return Err(io::Error::other("native Cargo command failed"));
    }
    Ok(dir.join(TARGET).join("release").join(bin))
}

fn check_elf(data: &[u8]) -> io::Result<()> {
    if data.len() < 64
        || &data[..8] != b"\x7fELF\x02\x01\x01\x09"
        || data[16..20] != [3, 0, 62, 0]
        || data[24..32] == [0; 8]
    {
        return Err(io::Error::other(
            "expected an ELF64 FreeBSD x86-64 PIE with a CRT entry",
        ));
    }
    // ELF64 program headers follow the SDK v0.11 target/lib/main.script.
    let value = |b: &[u8]| u64::from_le_bytes(b.try_into().unwrap());
    let entry = value(&data[24..32]);
    let offset = usize::try_from(value(&data[32..40])).ok();
    let count = usize::from(u16::from_le_bytes([data[56], data[57]]));
    let table = offset
        .and_then(|p| data.get(p..))
        .and_then(|b| b.get(..56 * count))
        .filter(|_| data[54..56] == [56, 0])
        .ok_or_else(|| io::Error::other("invalid program header table"))?;
    let mut executable = false;
    let mut process_param = false;
    let mut dynamic = false;
    let mut loads = Vec::with_capacity(4);
    for ph in table.as_chunks::<56>().0 {
        let kind = u32::from_le_bytes(ph[..4].try_into().unwrap());
        let flags = u32::from_le_bytes(ph[4..8].try_into().unwrap());
        let offset = value(&ph[8..16]);
        let addr = value(&ph[16..24]);
        let size = value(&ph[32..40]);
        if offset
            .checked_add(size)
            .is_none_or(|end| end > data.len() as u64)
        {
            return Err(io::Error::other("ELF segment exceeds file"));
        }
        match kind {
            1 => {
                if value(&ph[48..56]) != 0x4000
                    || offset % 0x4000 != addr % 0x4000
                    || size > value(&ph[40..48])
                    || [5, 4, 6, 4].get(loads.len()) != Some(&flags)
                {
                    return Err(io::Error::other("invalid SDK LOAD layout or permissions"));
                }
                executable |= flags & 1 != 0 && entry >= addr && entry - addr < size;
                loads.push((offset, addr, size));
            }
            2 | 0x6100_0001 => {
                // The script places process parameters in RELRO and .dynamic in data.
                let index = if kind == 2 { 2 } else { 1 };
                let mapped = loads.get(index).is_some_and(|&(file, base, len)| {
                    size > 0
                        && size <= len
                        && offset >= file
                        && offset - file <= len - size
                        && addr.checked_sub(base) == Some(offset - file)
                });
                if !mapped {
                    return Err(io::Error::other("unmapped SDK metadata"));
                }
                dynamic |= kind == 2;
                process_param |= kind != 2;
            }
            3 => return Err(io::Error::other("unexpected host interpreter")),
            _ => {}
        }
    }
    if loads.len() != 4 || !executable || !process_param || !dynamic {
        return Err(io::Error::other(
            "missing executable entry, dynamic data or process parameters",
        ));
    }
    Ok(())
}

fn run() -> io::Result<()> {
    let mut args = env::args().skip(1).peekable();
    if args.peek().is_some_and(|a| a == "orbis") {
        args.next();
    }
    let action = args.next().unwrap_or_default();
    if matches!(action.as_str(), "" | "-h" | "--help") {
        println!("{HELP}");
        return Ok(());
    }
    if action == "doctor" && args.peek().is_none() {
        return project::doctor(&sdk_lib()?);
    }
    let bin = args.next().unwrap_or_default();
    if action == "new" && !bin.is_empty() {
        let sdk = match args.next().as_deref() {
            None => None,
            Some("--lostsdk") => Some(args.next().ok_or_else(|| io::Error::other(HELP))?),
            _ => return Err(io::Error::other(HELP)),
        };
        if args.next().is_some() {
            return Err(io::Error::other(HELP));
        }
        return project::create(Path::new(&bin), sdk.map(PathBuf::from));
    }
    let test = action == "shadps4" && args.next_if(|s| s == "--test").is_some();
    if !matches!(
        action.as_str(),
        "build" | "verify" | "clippy" | "elf" | "shadps4"
    ) || args.next().is_some()
        || bin.is_empty()
        || !bin
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
    {
        return Err(io::Error::other(HELP));
    }
    let lib = sdk_lib()?;
    let flags = flags(&lib, None)?;
    let out = Path::new("target/orbis");
    fs::create_dir_all(out)?;
    if matches!(action.as_str(), "elf" | "shadps4") {
        return orbis_elf::export(&bin, &lib, out, action == "shadps4", test);
    }
    if action == "clippy" {
        build(&bin, &out.join("build"), &flags, true, false)?;
        return Ok(());
    }
    let bytes = if action == "verify" {
        // A new directory prevents a cache hit from passing as an independent build.
        let fresh = out.join(format!("verify-{}", process::id()));
        fs::create_dir(&fresh)?;
        let result = (|| -> io::Result<Vec<u8>> {
            let a = fs::read(build(&bin, &fresh.join("a"), &flags, false, false)?)?;
            let b = fs::read(build(&bin, &fresh.join("b"), &flags, false, false)?)?;
            if a != b {
                return Err(io::Error::other("clean builds differ"));
            }
            Ok(a)
        })();
        fs::remove_dir_all(fresh)?;
        result?
    } else {
        fs::read(build(&bin, &out.join("build"), &flags, false, false)?)?
    };
    check_elf(&bytes)?;
    let elf = out.join(format!("{bin}.elf"));
    fs::write(&elf, &bytes)?;
    println!(
        "{} ({} bytes){}",
        elf.display(),
        bytes.len(),
        if action == "verify" {
            ", two clean builds identical"
        } else {
            ""
        }
    );
    Ok(())
}

fn sdk_lib() -> io::Result<PathBuf> {
    let root = env::var_os("PS4_HOMEBREW_SDK")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| io::Error::other("set PS4_HOMEBREW_SDK to the SDK v0.11 root"))?;
    let lib = env::current_dir()?.join(root).join("target/lib");
    let required = [
        "crt1.o",
        "main.script",
        "libc.a",
        "libkernel.so",
        "libSceLibcInternal.so",
        "libSceSysmodule.so",
        "libSceNet.so",
        "libScePad.so",
        "libSceUserService.so",
        "libSceVideoOut.so",
    ];
    let missing: Vec<_> = required
        .into_iter()
        .filter(|f| !lib.join(f).is_file())
        .collect();
    if !missing.is_empty() {
        return Err(io::Error::other(format!(
            "missing SDK files in {} ({}). Check PS4_HOMEBREW_SDK",
            lib.display(),
            missing.join(", ")
        )));
    }
    Ok(lib)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("cargo-orbis: {e}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_foreign_or_truncated_output() {
        assert!(check_elf(b"\x7fELF").is_err());
        assert!(check_elf(&[0; 64]).is_err());
    }

    #[test]
    fn checks_sdk_program_headers() {
        let mut data = [0; 512];
        data[..8].copy_from_slice(b"\x7fELF\x02\x01\x01\x09");
        data[16..20].copy_from_slice(&[3, 0, 62, 0]);
        data[24] = 1;
        data[32] = 64;
        data[54] = 56;
        data[56] = 6;
        let mut ph = data[64..].as_chunks_mut::<56>().0.iter_mut();
        for (kind, flags, page) in [
            (1u32, 5, 0),
            (1, 4, 1),
            (1, 6, 2),
            (0x6100_0001, 4, 1),
            (2, 6, 2),
            (1, 4, 3),
        ] {
            let segment = ph.next().unwrap();
            segment[..4].copy_from_slice(&kind.to_le_bytes());
            segment[4] = flags;
            segment[17] = 0x40 * page;
            segment[32] = 32;
            segment[40] = 32;
            segment[49] = 0x40;
        }
        check_elf(&data).unwrap();
        for (index, value) in [
            (24, 32),
            (39, 255),
            (56, 4),
            (68, 7),
            (113, 0),
            (120, 3),
            (176, 0),
            (249, 0),
            (305, 0),
            (348, 5),
        ] {
            let mut broken = data;
            broken[index] = value;
            assert!(check_elf(&broken).is_err());
        }
    }

    #[test]
    fn sdk_paths_with_spaces_stay_intact() {
        let s = flags(Path::new("sdk v0.11"), None).unwrap();
        assert!(s.split('\x1f').any(|v| v == "-Clink-arg=sdk v0.11/crt1.o"));
    }
}
