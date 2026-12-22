//! Windows only: the program's icon and version details, built into the
//! `.exe` as a resource (Explorer, the Start menu and Settings › Apps show
//! them). Needs `windres` from a MinGW toolchain (llvm-mingw has
//! `x86_64-w64-mingw32-windres`; `WINDRES` names another).

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=windows/barley.ico");
    println!("cargo:rerun-if-changed=build-number");
    println!("cargo:rerun-if-env-changed=WINDRES");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let mut parts: Vec<u32> = version.split(['.', '-']).take(3).map(|p| p.parse().unwrap_or(0)).collect();
    parts.resize(3, 0);
    let build: u32 = std::fs::read_to_string(here.join("build-number")).unwrap().trim().parse().unwrap();
    // as Barley shows it: 1.1, not 1.1.0
    let shown = if parts[2] == 0 { format!("{}.{}", parts[0], parts[1]) } else { version.clone() };
    let icon = here.join("windows/barley.ico").display().to_string().replace('\\', "\\\\");
    let (a, b, c) = (parts[0], parts[1], parts[2]);
    let rc = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},{build}
PRODUCTVERSION {a},{b},{c},{build}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Barley project"
      VALUE "FileDescription", "Barley: Bible study"
      VALUE "FileVersion", "{shown} (build {build})"
      VALUE "InternalName", "barley"
      VALUE "LegalCopyright", "MIT OR Apache-2.0"
      VALUE "OriginalFilename", "barley.exe"
      VALUE "ProductName", "Barley"
      VALUE "ProductVersion", "{shown}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let rc_file = out.join("barley.rc");
    std::fs::write(&rc_file, rc).unwrap();
    let obj = out.join("barley-res.o");
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    let status = std::process::Command::new(&windres)
        .arg("-i")
        .arg(&rc_file)
        .arg("-o")
        .arg(&obj)
        .status()
        .unwrap_or_else(|e| panic!("{windres} (for the program's icon) couldn't be run: {e}. Put a MinGW toolchain on PATH or set WINDRES."));
    assert!(status.success(), "{windres} failed on {}", rc_file.display());
    println!("cargo:rustc-link-arg-bins={}", obj.display());
}
