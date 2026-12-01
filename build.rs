fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icons/launcher.ico");
        res.set("ProductName", "GTA VI Launcher");
        res.set("FileDescription", "GTA VI Launcher");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icon not embedded: {e}");
        }
    }
    println!("cargo:rerun-if-changed=assets/icons/launcher.ico");
}
