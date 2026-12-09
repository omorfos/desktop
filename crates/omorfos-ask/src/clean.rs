//! Cleaning untrusted text from polkit, PAM and GnuPG before it is shown:
//! done as the lock screen does it, by what the two share (ADR 119).

pub use omorfos_shell::clean::clean;
