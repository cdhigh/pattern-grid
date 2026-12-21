//! SolidCraft command component. The host provides JSON commands through craft:plugin@0.2.0.
wit_bindgen::generate!({ path: "wit/command.wit", world: "command-plugin" });

mod apply;
mod cells;
mod host;
mod ice_ray;
mod math;
mod params;
mod sketch;
mod surface;

struct Plugin;
impl exports::craft::plugin::entry::Guest for Plugin {
    fn execute(entry: String, params: String) -> host::Result<String> {
        apply::execute(&mut host::SolidCraft, &entry, &params)
    }
}
export!(Plugin);
