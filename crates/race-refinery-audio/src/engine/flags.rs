/// iRacing `SessionFlags` bit masks (irsdk_Flags) used for edge detection.
pub const CHECKERED: u32 = 0x0000_0001;
pub const WHITE: u32 = 0x0000_0002;
pub const GREEN: u32 = 0x0000_0004;
pub const YELLOW: u32 = 0x0000_0008;
pub const RED: u32 = 0x0000_0010;
pub const BLUE: u32 = 0x0000_0020;
pub const DEBRIS: u32 = 0x0000_0040;
pub const YELLOW_WAVING: u32 = 0x0000_0100;
pub const GREEN_HELD: u32 = 0x0000_0400;
pub const BLACK: u32 = 0x0001_0000;
pub const DISQUALIFY: u32 = 0x0002_0000;
/// Furled (rolled-up) black flag, called as a warning.
pub const FURLED: u32 = 0x0008_0000;
/// The meatball: black flag with an orange disc, damage that must be repaired.
pub const REPAIR: u32 = 0x0010_0000;
