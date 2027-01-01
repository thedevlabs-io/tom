use crate::system::{clipboard, desktop, microphone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Allowed,
    NotAsked,
    Refused,
}

/// What the system allows Tom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Permissions {
    pub microphone: Permission,
    pub can_paste: bool,
}

const FIRST_CODE: i32 = 10;

impl Permissions {
    /// What this process was told. On a Mac it may be out of date.
    pub fn known() -> Self {
        Self { microphone: microphone::permission(), can_paste: clipboard::may_paste() }
    }

    /// What is true right now. This takes a moment.
    pub fn current() -> Self {
        desktop::current_permissions()
    }

    /// Between 10 and 15, so that it can't be mistaken for a process that failed.
    pub fn code(self) -> i32 {
        FIRST_CODE + self.microphone as i32 * 2 + i32::from(self.can_paste)
    }

    pub fn from_code(code: i32) -> Option<Self> {
        let all = [Permission::Allowed, Permission::NotAsked, Permission::Refused]
            .into_iter()
            .flat_map(|microphone| [true, false].map(|can_paste| Self { microphone, can_paste }));
        all.into_iter().find(|permissions| permissions.code() == code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_the_trip_as_an_exit_code() {
        for microphone in [Permission::Allowed, Permission::NotAsked, Permission::Refused] {
            for can_paste in [true, false] {
                let permissions = Permissions { microphone, can_paste };
                assert!((10..=15).contains(&permissions.code()));
                assert_eq!(Permissions::from_code(permissions.code()), Some(permissions));
            }
        }
        for failure in [0, 1, 9, 16, 64, 101] {
            assert_eq!(Permissions::from_code(failure), None);
        }
    }
}
