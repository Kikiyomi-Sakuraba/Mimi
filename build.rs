// Resource compilers are part of MinGW-w64 and the Windows SDK.
use std::{env, path::PathBuf, process::Command};
fn main() {
    catalog();
    println!("cargo:rerun-if-changed=src/art/mimi.ico");
    println!("cargo:rerun-if-changed=src/mimi.rc");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(if msvc {
        "icon.res"
    } else {
        "icon.o"
    });
    let status = if msvc {
        Command::new("rc.exe")
            .arg("/nologo")
            .arg("/fo")
            .arg(&out)
            .arg("src/mimi.rc")
            .status()
    } else {
        let cross = env::var("HOST").unwrap() != env::var("TARGET").unwrap();
        let tool = env::var_os("WINDRES").unwrap_or_else(|| {
            if cross {
                "x86_64-w64-mingw32-windres".into()
            } else {
                "windres".into()
            }
        });
        Command::new(tool)
            .args(["-i", "src/mimi.rc", "-O", "coff", "-o"])
            .arg(&out)
            .status()
    };
    match status {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg={}", out.display()),
        _ => println!("cargo:warning=Could not embed application icon. Check rc.exe or windres."),
    }
}

// Keep the dictionaries in the executable. The compiler checks every translated
// format string against the arguments at the original call site.
fn catalog() {
    use std::{collections::BTreeMap, fmt::Write, fs};
    println!("cargo:rerun-if-changed=src/locales.json");
    let messages: BTreeMap<String, [String; 4]> =
        serde_json::from_str(include_str!("src/locales.json")).unwrap();
    let mut labels = String::from("static MESSAGES: &[(&str, [&str; 4])] = &[\n");
    let mut formats = String::from("macro_rules! trf {\n");
    for (key, values) in messages {
        assert!(values.iter().all(|text| !text.trim().is_empty()), "{key}");
        if key.contains('{') {
            let token = serde_json::to_string(&key).unwrap();
            writeln!(
                formats,
                "({token}, $($args:tt)*) => {{ match $crate::i18n::current() {{"
            )
            .unwrap();
            for (i, value) in values.iter().enumerate() {
                writeln!(formats, "{} => format!({value:?}, $($args)*),", i + 2).unwrap();
            }
            writeln!(formats, "_ => format!({key:?}, $($args)*), }} }};").unwrap();
        } else {
            writeln!(labels, "({key:?}, {values:?}),").unwrap();
        }
    }
    labels.push_str("];\n");
    formats.push_str("}\n");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(dir.join("labels.rs"), labels).unwrap();
    fs::write(dir.join("formats.rs"), formats).unwrap();
}
