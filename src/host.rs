//! Typed boundary around SolidCraft's JSON commands, forms, and panel UI.
//! All state is invocation-local.
pub use crate::craft::plugin::types::PluginError as Error;
use crate::{
    craft::plugin::{
        commands, control, forms, log,
        types::{CommandFailure, Datum, FieldFailure, Value as UiValue},
        ui,
    },
    math::Vec3,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub type Result<T> = std::result::Result<T, Error>;
pub fn invalid(field: &str, reason: impl Into<String>) -> Error {
    Error::InvalidInput(FieldFailure {
        field: field.into(),
        reason: reason.into(),
    })
}
pub fn failure(command: &str, reason: impl Into<String>) -> Error {
    Error::CommandFailed(CommandFailure {
        command: command.into(),
        reason: reason.into(),
    })
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SelectionFace {
    pub body: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point: Option<Vec3>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct CylinderInfo {
    pub origin: Vec3,
    pub axis: Vec3,
    pub radius: f64,
}
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct ConeInfo {
    pub apex: Vec3,
    pub axis: Vec3,
    pub half_angle_deg: f64,
}
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct SphereInfo {
    pub center: Vec3,
    pub radius: f64,
}
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct TorusInfo {
    pub center: Vec3,
    pub axis: Vec3,
    pub major: f64,
    pub minor: f64,
}
#[derive(Clone, Debug, Deserialize, Default)]
pub struct ModelFace {
    pub index: usize,
    pub name: String,
    pub area: f64,
    pub centroid: Vec3,
    pub plane_normal: Option<Vec3>,
    pub point: Vec3,
    pub surface_type: String,
    pub cylinder: Option<CylinderInfo>,
    pub cone: Option<ConeInfo>,
    pub sphere: Option<SphereInfo>,
    pub torus: Option<TorusInfo>,
}
#[derive(Clone, Debug, Deserialize, Default)]
pub struct ModelEdge {
    pub name: String,
    pub start: Vec3,
    pub mid: Vec3,
    pub end: Vec3,
    pub length: f64,
}
#[derive(Deserialize)]
pub struct ClassifyItem {
    pub class: String,
    pub face: Option<String>,
    pub normal: Option<Vec3>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PanelValue {
    Text(String),
    Number(f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PanelDatum {
    pub path: String,
    pub value: PanelValue,
}

impl PanelDatum {
    pub fn text(path: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            value: PanelValue::Text(text.into()),
        }
    }
    pub fn number(path: impl Into<String>, value: f64) -> Self {
        Self {
            path: path.into(),
            value: PanelValue::Number(value),
        }
    }
    fn into_wit(self) -> Datum {
        Datum {
            path: self.path,
            value: match self.value {
                PanelValue::Text(s) => UiValue::Text(s),
                PanelValue::Number(n) => UiValue::Number(n),
            },
        }
    }
}

pub trait Runtime {
    fn run(&mut self, command: &str, args: &str) -> Result<String>;
    fn cancelled(&self) -> bool {
        false
    }
    fn progress(&mut self, _fraction: f32, _message: &str) {}
    fn warn(&mut self, _message: &str) {}
    fn open_form(&mut self, _entry: &str, _params: &str) -> Result<()> {
        Ok(())
    }
    fn ui_set_data(&mut self, _panel: &str, _updates: &[PanelDatum]) -> Result<()> {
        Ok(())
    }
    fn ui_clear_data(&mut self, _panel: &str) -> Result<()> {
        Ok(())
    }
    fn ui_show_panel(&mut self, _panel: &str, _visible: bool) -> Result<()> {
        Ok(())
    }
}
pub struct SolidCraft;
impl Runtime for SolidCraft {
    fn run(&mut self, command: &str, args: &str) -> Result<String> {
        commands::run(command, args)
    }
    fn cancelled(&self) -> bool {
        control::cancelled()
    }
    fn progress(&mut self, fraction: f32, message: &str) {
        control::progress(fraction, message)
    }
    fn warn(&mut self, message: &str) {
        log::log(log::Level::Warn, message)
    }
    fn open_form(&mut self, entry: &str, params: &str) -> Result<()> {
        forms::open(entry, params)
    }
    fn ui_set_data(&mut self, panel: &str, updates: &[PanelDatum]) -> Result<()> {
        let wit_updates: Vec<Datum> = updates.iter().cloned().map(PanelDatum::into_wit).collect();
        ui::set_data(panel, &wit_updates)
    }
    fn ui_clear_data(&mut self, panel: &str) -> Result<()> {
        ui::clear_data(panel)
    }
    fn ui_show_panel(&mut self, panel: &str, visible: bool) -> Result<()> {
        ui::show_panel(panel, visible)
    }
}

pub const CALL_CAP: usize = 244;
pub struct Host<'a> {
    runtime: &'a mut dyn Runtime,
    pub calls: usize,
}
impl<'a> Host<'a> {
    pub fn new(runtime: &'a mut dyn Runtime) -> Self {
        Self { runtime, calls: 0 }
    }
    pub fn check(&self) -> Result<()> {
        if self.runtime.cancelled() {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }
    pub fn warn(&mut self, message: &str) {
        if self.calls < 254 {
            self.calls += 1;
            self.runtime.warn(message)
        }
    }
    pub fn progress(&mut self, fraction: f32, message: &str) {
        if self.calls < 253 {
            self.calls += 1;
            self.runtime.progress(fraction, message)
        }
    }
    pub fn open_form(&mut self, entry: &str, params: &impl Serialize) -> Result<()> {
        let json =
            serde_json::to_string(params).map_err(|e| failure("forms.open", e.to_string()))?;
        self.runtime.open_form(entry, &json)
    }
    pub fn ui_set_data(&mut self, panel: &str, updates: &[PanelDatum]) -> Result<()> {
        self.runtime.ui_set_data(panel, updates)
    }
    pub fn ui_clear_data(&mut self, panel: &str) -> Result<()> {
        self.runtime.ui_clear_data(panel)
    }
    pub fn ui_show_panel(&mut self, panel: &str, visible: bool) -> Result<()> {
        self.runtime.ui_show_panel(panel, visible)
    }
    fn invoke(&mut self, cmd: &str, args: &impl Serialize) -> Result<String> {
        // SolidCraft checks cancellation on every command before dispatch.
        if self.calls >= 255 {
            return Err(Error::LimitExceeded(
                "SolidCraft command budget exhausted".into(),
            ));
        }
        let args = serde_json::to_string(args).map_err(|e| failure(cmd, e.to_string()))?;
        self.calls += 1;
        self.runtime.run(cmd, &args)
    }
    pub fn run<T: DeserializeOwned>(&mut self, cmd: &str, args: &impl Serialize) -> Result<T> {
        let reply = self.invoke(cmd, args)?;
        serde_json::from_str(&reply)
            .map_err(|e| failure(cmd, format!("Invalid command response: {e}")))
    }
    pub fn send(&mut self, cmd: &str, args: &impl Serialize) -> Result<()> {
        self.invoke(cmd, args).map(drop)
    }
    pub fn classify(
        &mut self,
        body: &str,
        points: &[Vec3],
        face: Option<&str>,
    ) -> Result<Vec<ClassifyItem>> {
        #[derive(Serialize)]
        struct Query<'p> {
            body: &'p str,
            points: &'p [Vec3],
            #[serde(skip_serializing_if = "Option::is_none")]
            face: Option<&'p str>,
        }
        #[derive(Deserialize)]
        struct Reply {
            results: Vec<ClassifyItem>,
        }
        let mut out = Vec::with_capacity(points.len());
        const CMD: &str = "inspect.classify_points";
        for points in points.chunks(256) {
            let reply: Reply = self.run(CMD, &Query { body, points, face })?;
            if reply.results.len() != points.len() {
                return Err(failure(CMD, "Unexpected point count"));
            }
            out.extend(reply.results);
        }
        Ok(out)
    }
}
