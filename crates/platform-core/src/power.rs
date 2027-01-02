//! Platform-independent power actions and their UEFI reset requests.

/// A power operation exposed by the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerAction {
    /// Ask firmware to power off the machine.
    Shutdown,
    /// Ask firmware to reboot the machine with a cold reset.
    Restart,
}

/// The corresponding reset request to send to UEFI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetRequest {
    /// UEFI shutdown reset.
    Shutdown,
    /// UEFI cold reset.
    Cold,
}

impl PowerAction {
    /// Return the reset request that implements this user-facing action.
    pub const fn reset_request(self) -> ResetRequest {
        match self {
            Self::Shutdown => ResetRequest::Shutdown,
            Self::Restart => ResetRequest::Cold,
        }
    }
}

/// Invoke the reset backend and return its request if it returns unexpectedly.
///
/// UEFI `ResetSystem` does not return when successful. A returned request means
/// the caller must treat the operation as unavailable and report the failure.
pub fn invoke_reset(action: PowerAction, reset: impl FnOnce(ResetRequest)) -> ResetRequest {
    let request = action.reset_request();
    reset(request);
    request
}

#[cfg(test)]
mod tests {
    use super::{PowerAction, ResetRequest, invoke_reset};

    #[test]
    fn actions_map_to_shutdown_and_cold_reset() {
        assert_eq!(
            PowerAction::Shutdown.reset_request(),
            ResetRequest::Shutdown
        );
        assert_eq!(PowerAction::Restart.reset_request(), ResetRequest::Cold);
    }

    #[test]
    fn returned_reset_backend_identifies_the_unavailable_request() {
        let mut requested = None;
        let returned = invoke_reset(PowerAction::Restart, |request| requested = Some(request));

        assert_eq!(requested, Some(ResetRequest::Cold));
        assert_eq!(returned, ResetRequest::Cold);
    }
}
