/// What the app is running on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// The operating system, such as `iOS` or `Android`.
    pub system: String,
    /// The version of the operating system, such as `26.1`.
    pub version: String,
    /// The kind of phone, such as `iPhone` or `Pixel 7`.
    pub model: String,
    /// The user's first language, such as `da-DK`.
    pub language: String,
    /// Whether the phone can play a [`Haptic`](crate::Haptic). iPads, some tablets and
    /// simulators can't, and quietly skip them.
    pub has_haptics: bool,
}
