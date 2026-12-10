// Windows: icon and version info (publisher, product) embedded in estudio.exe.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/estudio.ico")
            .set("ProductName", "Claude Studio")
            .set("FileDescription", "Claude Studio: DAW controlado por Claude Code")
            .set("CompanyName", "bonaquegar-sudo")
            .set("LegalCopyright", "Proyecto personal de código abierto")
            .set("OriginalFilename", "estudio.exe");
        r.compile().expect("recursos de Windows");
    }
}
