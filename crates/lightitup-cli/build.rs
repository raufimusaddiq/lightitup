fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set("ProductName", "LightItUp")
            .set(
                "FileDescription",
                "LightItUp Native Windows 2D+3D Desktop Widget Engine",
            )
            .set("CompanyName", "LightItUp")
            .set("InternalName", "lightitup")
            .set("OriginalFilename", "lightitup.exe")
            .set("LegalCopyright", "Copyright (c) LightItUp Contributors (MIT)");
        let ico_path = std::path::Path::new("../../assets/lightitup.ico");
        if ico_path.is_file() {
            println!("cargo:rerun-if-changed=../../assets/lightitup.ico");
            res.set_icon("../../assets/lightitup.ico");
        }
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource skipped: {err}");
        }
    }
}
