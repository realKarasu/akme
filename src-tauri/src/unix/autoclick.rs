//! Stand-in outside Windows, where the Auto Clicker page is hidden.

use crate::settings::{ClickAction, ClickButton};
use std::time::Duration;

/// No-op on macOS and Linux.
pub fn click(_button: ClickButton, _action: ClickAction, _hold: Duration, _target: Option<(i32, i32)>) {}
