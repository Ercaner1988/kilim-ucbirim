fn main() {
    println!("cargo:rerun-if-changed=../../assets/kilim-ucbirim.ico");
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("../../assets/kilim-ucbirim.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winres derleme hatası: {e}");
        }
    }
}
