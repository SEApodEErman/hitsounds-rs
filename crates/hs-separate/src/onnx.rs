//! The exported HT-Demucs FT drums model, run with ONNX Runtime on the CPU (D-72).
//!
//! The runtime (`onnxruntime.dll`) is loaded at run time, so a missing runtime only
//! disables separation. The model file is the user's own export from
//! `tools/demucs-export/export_drums_onnx.py` (D-71); [`DrumsModel::load`] checks
//! its inputs and outputs before anything runs.

use std::path::Path;
use std::sync::Mutex;

use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::{Tensor, ValueType};

use crate::SeparateError;
use crate::apply::{FRAMES, SEGMENT, SegmentModel, SegmentOutput};
use crate::stft::BINS;

/// The model's inputs and outputs, as `export_drums_onnx.py` writes them.
const INPUTS: [(&str, &[i64]); 2] = [
    ("mix", &[1, 2, SEGMENT as i64]),
    ("spec", &[1, 4, BINS as i64, FRAMES as i64]),
];
const OUTPUTS: [(&str, &[i64]); 2] = [
    ("spec_out", &[1, 4, BINS as i64, FRAMES as i64]),
    ("time_out", &[1, 2, SEGMENT as i64]),
];

enum RuntimeState {
    Unloaded,
    Loaded,
    /// `ort 2.0.0-rc.13`'s `OnceLock::get_or_try_init` uses `std::sync::Once::call_once_force`,
    /// which marks `once` completed even on `Err` while leaving `data` uninitialized.
    /// Once `ort::init_from` itself fails, we must never call it again.
    Poisoned(String),
}

static RUNTIME: Mutex<RuntimeState> = Mutex::new(RuntimeState::Unloaded);

/// Loads ONNX Runtime from `dll` (`onnxruntime.dll`, 1.17 or newer). Missing paths fail
/// before touching `ort` so a later call with a valid path succeeds without restarting.
pub fn load_runtime(dll: &Path) -> Result<(), SeparateError> {
    let fail = |message: String| SeparateError::Runtime {
        path: dll.display().to_string(),
        message,
    };
    let mut state = RUNTIME.lock().unwrap_or_else(|e| e.into_inner());
    match &*state {
        RuntimeState::Loaded => return Ok(()),
        RuntimeState::Poisoned(err) => return Err(fail(err.clone())),
        RuntimeState::Unloaded => {}
    }
    if !dll.is_file() {
        return Err(fail("file not found".into()));
    }
    match ort::init_from(dll) {
        Ok(builder) => {
            builder.commit();
            *state = RuntimeState::Loaded;
            Ok(())
        }
        Err(e) => {
            let msg = e.to_string();
            *state = RuntimeState::Poisoned(msg.clone());
            Err(fail(msg))
        }
    }
}

/// The drums model, ready to run segments.
pub struct DrumsModel {
    session: Session,
}

impl DrumsModel {
    /// Opens `path` and checks it is a hitsounds-rs drums export. Call
    /// [`load_runtime`] first.
    pub fn load(path: &Path) -> Result<Self, SeparateError> {
        let shown = path.display().to_string();
        if !matches!(
            *RUNTIME.lock().unwrap_or_else(|e| e.into_inner()),
            RuntimeState::Loaded
        ) {
            return Err(SeparateError::Runtime {
                path: shown,
                message: "ONNX Runtime is not loaded".into(),
            });
        }
        let model = |reason: String| SeparateError::Model {
            path: shown.clone(),
            reason,
        };
        let session = Session::builder()
            .and_then(|b| {
                b.with_optimization_level(GraphOptimizationLevel::Level3)
                    .map_err(Into::into)
            })
            .and_then(|mut b| b.commit_from_file(path))
            .map_err(|e| model(e.to_string()))?;
        fn describe(outlets: &[ort::value::Outlet]) -> Vec<(&str, Option<Vec<i64>>)> {
            outlets
                .iter()
                .map(|o| {
                    let shape = match o.dtype() {
                        ValueType::Tensor {
                            ty: ort::value::TensorElementType::Float32,
                            shape,
                            ..
                        } => Some(shape.iter().copied().collect()),
                        _ => None,
                    };
                    (o.name(), shape)
                })
                .collect()
        }
        let inputs = describe(session.inputs());
        if inputs.len() != INPUTS.len() {
            return Err(model(format!(
                "expected {} inputs, found {}",
                INPUTS.len(),
                inputs.len()
            )));
        }
        let outputs = describe(session.outputs());
        for (kind, found, expected) in [
            ("input", &inputs, &INPUTS[..]),
            ("output", &outputs, &OUTPUTS[..]),
        ] {
            for &(name, shape) in expected {
                match found.iter().find(|(n, _)| *n == name) {
                    None => return Err(model(format!("it has no {kind} `{name}`"))),
                    Some((_, None)) => {
                        return Err(model(format!("{kind} `{name}` is not a float32 tensor")));
                    }
                    Some((_, Some(s))) if s != shape => {
                        return Err(model(format!(
                            "{kind} `{name}` has shape {s:?}, expected {shape:?}"
                        )));
                    }
                    Some(_) => {}
                }
            }
        }
        Ok(Self { session })
    }
}

impl SegmentModel for DrumsModel {
    fn run(&mut self, mix: &[f32], spec: &[f32]) -> Result<SegmentOutput, SeparateError> {
        let fail = |e: ort::Error| SeparateError::Inference(e.to_string());
        let mix = Tensor::from_array(([1usize, 2, SEGMENT], mix.to_vec().into_boxed_slice()))
            .map_err(fail)?;
        let spec =
            Tensor::from_array(([1usize, 4, BINS, FRAMES], spec.to_vec().into_boxed_slice()))
                .map_err(fail)?;
        let outputs = self
            .session
            .run(ort::inputs!["mix" => mix, "spec" => spec])
            .map_err(fail)?;
        let take = |name: &str| -> Result<Vec<f32>, SeparateError> {
            let value = outputs.get(name).ok_or_else(|| {
                SeparateError::Inference(format!("model returned no `{name}` output"))
            })?;
            let (_, data) = value.try_extract_tensor::<f32>().map_err(fail)?;
            Ok(data.to_vec())
        };
        Ok(SegmentOutput {
            spec: take("spec_out")?,
            time: take("time_out")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_runtime_load_does_not_poison_future_attempts() {
        let a = Path::new("no-such-dir-a/onnxruntime.dll");
        let b = Path::new("no-such-dir-b/onnxruntime.dll");
        assert!(matches!(
            load_runtime(a),
            Err(SeparateError::Runtime { .. })
        ));
        assert!(matches!(
            load_runtime(b),
            Err(SeparateError::Runtime { .. })
        ));
        assert!(matches!(
            DrumsModel::load(Path::new("model.onnx")),
            Err(SeparateError::Runtime { .. })
        ));
    }
}
