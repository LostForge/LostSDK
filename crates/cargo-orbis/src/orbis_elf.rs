//! Plain Orbis ELF export. The SDK's ELF conversion function runs in isolation.
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{self, Command},
};

const CONVERT: &str = r#"
import hashlib, pathlib, runpy, sys
lib, src, dest = map(pathlib.Path, sys.argv[1:])
tool = lib.parent.parent / "bin" / "orbis-elf2self"
if hashlib.sha256(tool.read_bytes()).hexdigest() != "77545002de62f5adf90b0f5b944e0c8a6015acc290bc4a0517362cb6f69f6044":
    sys.exit("expected the pinned public SDK v0.11 ELF converter")
convert = runpy.run_path(str(tool))["convert"]
dest.write_bytes(convert(src.read_bytes(), [str(dest.parent),str(lib)], dest.name))
"#;

fn run(cmd: &mut Command) -> io::Result<()> {
    let name = cmd.get_program().to_string_lossy().to_string();
    let status = cmd
        .status()
        .map_err(|e| io::Error::other(format!("{name}: {e}")))?;
    if !status.success() {
        return Err(io::Error::other(format!("{name} failed with {status}")));
    }
    Ok(())
}

// The SDK omits this import library. Emit the four declarations as ELF
// metadata only. No code from this temporary .so runs or ships with the app.
fn audio_imports(dir: &Path) -> io::Result<PathBuf> {
    let mut asm = String::from(".text\n");
    for name in [
        "sceAudioOutInit",
        "sceAudioOutOpen",
        "sceAudioOutOutput",
        "sceAudioOutClose",
    ] {
        asm.push_str(&format!(".globl {name}\n.type {name},@function\n{name}:\n"));
    }
    let src = dir.join("audio.s");
    let obj = dir.join("audio.o");
    let so = dir.join("libSceAudioOut.so");
    fs::write(&src, asm)?;
    run(Command::new("clang")
        .args(["-target", "x86_64-scei-ps4", "-c"])
        .arg(src)
        .arg("-o")
        .arg(&obj))?;
    run(Command::new(if cfg!(windows) {
        "ld.lld.exe"
    } else {
        "ld.lld"
    })
    .args([
        "-m",
        "elf_x86_64",
        "-shared",
        "-soname",
        "libSceAudioOut.sprx",
        "-o",
    ])
    .arg(&so)
    .arg(&obj))?;
    Ok(so)
}

fn compile(bin: &str, lib: &Path, dir: &Path, emu: bool, test: bool) -> io::Result<Vec<u8>> {
    fs::create_dir(dir)?;
    let imports = if emu { Some(audio_imports(dir)?) } else { None };
    let flags = super::flags(lib, imports.as_deref())?;
    let raw = super::build(bin, dir, &flags, false, test)?;
    super::check_elf(&fs::read(&raw)?)?;
    let result = dir.join(format!("{bin}.elf"));
    let python = if cfg!(windows) { "python" } else { "python3" };
    run(Command::new(python)
        .args(["-I", "-c", CONVERT])
        .arg(lib)
        .arg(raw)
        .arg(&result))?;
    let data = fs::read(result)?;
    if data.len() < 64
        || &data[..8] != b"\x7fELF\x02\x01\x01\x09"
        || data[16..20] != [0x10, 0xfe, 62, 0]
    {
        return Err(io::Error::other(
            "expected an unsigned Orbis ET_SCE_DYNEXEC ELF",
        ));
    }
    Ok(data)
}

pub fn export(bin: &str, lib: &Path, out: &Path, emu: bool, test: bool) -> io::Result<()> {
    let profile = match (emu, test) {
        (true, true) => "shadps4-test",
        (true, false) => "shadps4",
        _ => "unsigned",
    };
    let dest = out.join(profile).join(bin);
    fs::create_dir_all(&dest)?;
    let temp = std::env::current_dir()?
        .join(out)
        .join(format!("convert-{}", process::id()));
    fs::create_dir(&temp)?;
    let result = (|| {
        let a = compile(bin, lib, &temp.join("a"), emu, test)?;
        let b = compile(bin, lib, &temp.join("b"), emu, test)?;
        if a != b {
            return Err(io::Error::other("converted ELFs differ"));
        }
        let path = dest.join(format!("{bin}.elf"));
        fs::write(&path, &a)?;
        println!(
            "{} ({} bytes), two clean unsigned ELFs identical",
            path.display(),
            a.len()
        );
        Ok(())
    })();
    fs::remove_dir_all(temp)?;
    result
}
