//! Hex 2 never reads or changes a Windows startup registration.
use crate::desktop::login_item::LoginItemStatus;
use color_eyre::Result;

pub fn status() -> LoginItemStatus {
    LoginItemStatus::Disabled
}

pub fn is_enabled() -> Result<bool> {
    Ok(false)
}

pub fn set_status(enabled: bool) -> Result<LoginItemStatus> {
    color_eyre::eyre::ensure!(!enabled, "Launch at login is disabled for Hex 2");
    Ok(status())
}

pub fn repoint(_: &std::path::Path) -> Result<()> {
    Ok(())
}

#[test]
fn hex2_cannot_register_at_login() {
    assert!(set_status(true).is_err());
    assert!(!is_enabled().unwrap());
    assert_eq!(set_status(false).unwrap(), LoginItemStatus::Disabled);
}
