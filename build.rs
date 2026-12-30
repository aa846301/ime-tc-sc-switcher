fn main() {
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    winresource::WindowsResource::new()
        .set_icon_with_id("assets/app-icon.ico", "1")
        .compile()
        .expect("無法嵌入圖示資源");
}
