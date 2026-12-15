fn main() {
    // sqlx::migrate!() embeds the migrations, so new files must trigger a rebuild.
    println!("cargo:rerun-if-changed=migrations");
}
