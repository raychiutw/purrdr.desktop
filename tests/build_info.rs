use purrdr_desktop_validation::build_info;

#[test]
fn versions_name_the_pinned_frameworks() {
    let versions = build_info::versions();
    assert!(versions.contains("GPUI 0.3.0"), "{versions}");
    assert!(versions.contains("gpui-kit 1.1.0"), "{versions}");
}
