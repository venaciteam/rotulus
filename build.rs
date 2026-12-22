// Ressources Windows de l'exécutable : icône (Explorateur, barre des tâches,
// raccourcis) et description visible dans Propriétés > Détails.

fn main() {
    // Lu à l'exécution, pas par env! : sinon un dossier de fabrication déplacé garde son ancien chemin.
    let depot = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let icone = std::path::Path::new(&depot).join("assets/logo/rotulus.ico");
    println!("cargo:rerun-if-changed={}", icone.display());
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") || !cfg!(windows) {
        return;
    }
    let version = env!("CARGO_PKG_VERSION");
    let mut nombres: Vec<u16> = version.split(['.', '-', '+']).take(3).map(|n| n.parse().unwrap_or(0)).collect();
    nombres.resize(3, 0);
    let virgules = format!("{},{},{},0", nombres[0], nombres[1], nombres[2]);
    let chemin = icone.display().to_string().replace('\\', "\\\\");
    let rc = format!(
        r#"#pragma code_page(65001)
1 ICON "{chemin}"
1 VERSIONINFO
FILEVERSION {virgules}
PRODUCTVERSION {virgules}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040C04B0"
        BEGIN
            VALUE "CompanyName", "Rotulus"
            VALUE "FileDescription", "Rotulus"
            VALUE "FileVersion", "{version}"
            VALUE "InternalName", "rotulus"
            VALUE "OriginalFilename", "rotulus.exe"
            VALUE "ProductName", "Rotulus"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x40C, 1200
    END
END
"#
    );
    let sortie = std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("rotulus.rc");
    std::fs::write(&sortie, rc).expect("écriture des ressources Windows");
    embed_resource::compile(&sortie, embed_resource::NONE).manifest_optional().expect("ressources Windows");
}
