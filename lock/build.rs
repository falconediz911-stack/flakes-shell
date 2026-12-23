fn main() {
    println!("cargo:rustc-link-lib=pam");
    slint_build::compile("ui/lock.slint").expect("Slint UI");
}
