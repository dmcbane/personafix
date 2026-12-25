fn main() {
    // `sqlx::migrate!` embeds these files; rebuild when one is added or changed.
    println!("cargo:rerun-if-changed=migrations");
}
