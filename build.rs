// Embeds assets/app.ico as icon resource 1 (Explorer, taskbar and window icon).
fn main() {
    embed_resource::compile("app.rc", embed_resource::NONE).manifest_optional().unwrap();
}
