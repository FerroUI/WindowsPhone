//! Typed activation for the registered Camera provider. The system owns input
//! admission; Camera owns provider requests. No shell-to-application dependency.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CameraCommand {
    Start,
    Capture,
    Stop,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CameraActivation {
    camera: CameraCommand,
}

impl CameraCommand {
    pub fn payload(self) -> serde_json::Value {
        serde_json::to_value(CameraActivation { camera: self })
            .expect("Camera command has a fixed JSON representation")
    }

    pub fn from_payload(value: serde_json::Value) -> Result<Self, String> {
        serde_json::from_value::<CameraActivation>(value)
            .map(|activation| activation.camera)
            .map_err(|_| "Invalid Camera activation.".into())
    }
}
