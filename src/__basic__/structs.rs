use std::path::PathBuf;

use semver::Version;

use crate::basic;

#[derive(Clone, Debug)]
pub struct Package {
    pub name: String,
    pub manifest: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dependency {
    pub dependent: String,
    pub dependency: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadinessRefusal {
    pub repo: String,
    pub check: String,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct Pin {
    pub manifest: PathBuf,
    pub dependent: String,
    pub dependency: String,
    pub form: basic::enums::PinForm,
}

#[derive(Clone, Debug)]
pub struct ReleaseStep {
    pub repo: String,
    pub current: Version,
    pub next: Version,
    pub reason: String,
}

#[derive(Clone, Copy, Debug)]
pub struct ShimmedTool {
    pub tool: &'static str,
    pub repo: &'static str,
    pub package: &'static str,
}
