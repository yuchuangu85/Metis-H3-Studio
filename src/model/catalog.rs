//! Checked-in catalog types shared by workflow validation, download, and UI.
use super::Mode;
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Clone, Deserialize, Debug)]
pub struct Entry {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
    pub url: String,
}

#[derive(Clone, Deserialize, Debug)]
pub struct MlxModel {
    pub id: String,
    pub name: String,
    pub mode: Mode,
    pub files: Vec<Entry>,
}

pub fn mlx_models() -> Vec<MlxModel> {
    static MODELS: OnceLock<Vec<MlxModel>> = OnceLock::new();
    MODELS
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../assets/mlx_models.json"))
                .expect("checked-in MLX model catalog")
        })
        .clone()
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
pub enum LtxModelKind {
    Pack,
    TextEncoder,
}

#[derive(Clone, Deserialize, Debug)]
pub struct LtxModel {
    pub id: String,
    pub name: String,
    pub kind: LtxModelKind,
    pub files: Vec<Entry>,
}

pub fn ltx_models() -> Vec<LtxModel> {
    static MODELS: OnceLock<Vec<LtxModel>> = OnceLock::new();
    MODELS
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../assets/ltx_models.json"))
                .expect("checked-in LTX model catalog")
        })
        .clone()
}

pub fn wan_models() -> Vec<LtxModel> {
    static MODELS: OnceLock<Vec<LtxModel>> = OnceLock::new();
    MODELS
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../assets/wan_models.json"))
                .expect("checked-in Wan model catalog")
        })
        .clone()
}

pub fn hunyuan_models() -> Vec<LtxModel> {
    static MODELS: OnceLock<Vec<LtxModel>> = OnceLock::new();
    MODELS
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../assets/hunyuan_models.json"))
                .expect("checked-in HunyuanVideo model catalog")
        })
        .clone()
}
