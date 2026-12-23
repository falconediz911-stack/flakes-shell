fn main() {
    println!("cargo:rustc-link-lib=mpv");
    slint_build::compile("ui/wall.slint").expect("Slint UI");
}
