//! Écrit le plugin.json du plugin : `cargo run --quiet -p flacons --example flacons-manifest`.

fn main() {
    print!("{}", flacons::plugin_json());
}
