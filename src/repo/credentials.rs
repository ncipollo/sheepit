use crate::repo::ssh;
use git2::{Cred, Config, CredentialType, Error, RemoteCallbacks};

/// Order in which credential types are attempted when the remote allows several.
const PREFERRED_TYPES: [CredentialType; 3] = [
    CredentialType::SSH_KEY,
    CredentialType::USER_PASS_PLAINTEXT,
    CredentialType::DEFAULT,
];

/// Picks the next credential type to try: allowed by the remote and not yet attempted.
fn select_credential_type(allowed: CredentialType, tried: CredentialType) -> Option<CredentialType> {
    PREFERRED_TYPES
        .into_iter()
        .find(|t| allowed.contains(*t) && !tried.contains(*t))
}

/// Registers a credentials callback which answers with whatever the remote asks for:
/// ssh keys for ssh endpoints, the user's git credential helper for http(s) endpoints.
pub fn add_credentials_to_callbacks(callbacks: &mut RemoteCallbacks, config: Config) {
    let mut tried = CredentialType::empty();
    callbacks.credentials(move |url, username_from_url, allowed| {
        let selected = select_credential_type(allowed, tried)
            .ok_or_else(|| Error::from_str(&format!("no supported credentials for {url}")))?;
        tried |= selected;
        match selected {
            CredentialType::SSH_KEY => ssh::ssh_credential(username_from_url.unwrap_or("git")),
            CredentialType::USER_PASS_PLAINTEXT => {
                Cred::credential_helper(&config, url, username_from_url)
            }
            _ => Cred::default(),
        }
    });
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn selects_ssh_when_only_ssh_allowed() {
        let selected = select_credential_type(CredentialType::SSH_KEY, CredentialType::empty());
        assert_eq!(Some(CredentialType::SSH_KEY), selected);
    }

    #[test]
    fn selects_user_pass_for_https() {
        let selected =
            select_credential_type(CredentialType::USER_PASS_PLAINTEXT, CredentialType::empty());
        assert_eq!(Some(CredentialType::USER_PASS_PLAINTEXT), selected);
    }

    #[test]
    fn skips_already_tried_types() {
        let allowed = CredentialType::SSH_KEY | CredentialType::USER_PASS_PLAINTEXT;
        let selected = select_credential_type(allowed, CredentialType::SSH_KEY);
        assert_eq!(Some(CredentialType::USER_PASS_PLAINTEXT), selected);
    }

    #[test]
    fn none_when_everything_tried() {
        let selected = select_credential_type(CredentialType::SSH_KEY, CredentialType::SSH_KEY);
        assert_eq!(None, selected);
    }
}
