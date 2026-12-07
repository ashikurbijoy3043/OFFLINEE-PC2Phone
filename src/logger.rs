/// Disabled file logger so standalone offline.exe creates zero extra files next to itself.
pub fn log(_tag: &str, _msg: impl AsRef<str>) {}
