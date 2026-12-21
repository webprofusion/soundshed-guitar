use std::env;

fn main() {
    weak_link_for_old_ios();
}

/// iOS 12 (`nano-rune/ios/build.sh legacy`): Rune and its crates import symbols that arrived in
/// iOS 13 to 15 (UniformTypeIdentifiers as a whole, `UIKeyInputF1`, `kCACornerCurveContinuous`,
/// `nw_path_is_constrained`, …). Linked strongly, dyld refuses to start the app on iOS 12 before any
/// of our code runs. Weak-linking the frameworks they come from lets the app load; a missing symbol
/// is then null, and only code that reaches one of them fails. Newer deployment targets are untouched.
fn weak_link_for_old_ios() {
    println!("cargo:rerun-if-env-changed=IPHONEOS_DEPLOYMENT_TARGET");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("ios") {
        return;
    }

    let major = env::var("IPHONEOS_DEPLOYMENT_TARGET")
        .ok()
        .and_then(|v| v.split('.').next().and_then(|m| m.parse::<u32>().ok()))
        .unwrap_or(u32::MAX);

    if major >= 13 {
        return;
    }

    for framework in [
        "UIKit",
        "QuartzCore",
        "CoreText",
        "Network",
        "UniformTypeIdentifiers",
        "PhotosUI",
        "AVFoundation",
        "Metal",
        "Foundation",
        "CoreGraphics",
        "Security",
        "AudioToolbox",
    ] {
        println!("cargo:rustc-link-arg-bins=-Wl,-weak_framework,{framework}");
    }
}
