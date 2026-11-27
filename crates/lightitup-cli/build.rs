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
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource skipped: {err}");
        }
    }
}
