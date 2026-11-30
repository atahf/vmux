use std::collections::HashMap;
use std::time::Duration;

pub const UNLOAD_HIDDEN_PAGES_AFTER: Duration = Duration::from_secs(30 * 60);

pub type Ticket = u64;

#[derive(Default)]
pub struct PagesLeftHidden {
    waiting: HashMap<String, Ticket>,
    address_to_reopen: HashMap<String, String>,
    last_ticket: Ticket,
}

impl PagesLeftHidden {
    pub fn hidden(&mut self, id: &str) -> Ticket {
        self.last_ticket += 1;
        self.waiting.insert(id.to_string(), self.last_ticket);
        self.last_ticket
    }

    pub fn is_due(&mut self, id: &str, ticket: Ticket) -> bool {
        let is_still_waiting_for_this_ticket = self.waiting.get(id) == Some(&ticket);
        if is_still_waiting_for_this_ticket {
            self.waiting.remove(id);
        }
        is_still_waiting_for_this_ticket
    }

    pub fn unloaded(&mut self, id: &str, address: Option<String>) {
        self.waiting.remove(id);
        if let Some(address) = address {
            self.address_to_reopen.insert(id.to_string(), address);
        }
    }

    pub fn shown(&mut self, id: &str) -> Option<String> {
        self.waiting.remove(id);
        self.address_to_reopen.remove(id)
    }

    pub fn forget(&mut self, id: &str) {
        self.waiting.remove(id);
        self.address_to_reopen.remove(id);
    }

    #[cfg(test)]
    pub fn waiting_count(&self) -> usize {
        self.waiting.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unloads_a_page_left_hidden_and_reopens_it_where_it_was() {
        let mut pages = PagesLeftHidden::default();
        let ticket = pages.hidden("netflix");
        assert!(pages.is_due("netflix", ticket));
        pages.unloaded("netflix", Some("https://netflix.example/watch".into()));

        assert_eq!(
            pages.shown("netflix").as_deref(),
            Some("https://netflix.example/watch")
        );
        assert_eq!(pages.shown("netflix"), None);
    }

    #[test]
    fn keeps_a_page_that_is_shown_again_before_the_time_is_up() {
        let mut pages = PagesLeftHidden::default();
        let ticket = pages.hidden("youtube");
        assert_eq!(pages.shown("youtube"), None);

        assert!(!pages.is_due("youtube", ticket));
        assert_eq!(pages.waiting_count(), 0);
    }

    #[test]
    fn starts_over_when_a_page_is_hidden_twice() {
        let mut pages = PagesLeftHidden::default();
        let first = pages.hidden("twitch");
        let second = pages.hidden("twitch");

        assert_eq!(pages.waiting_count(), 1);
        assert!(!pages.is_due("twitch", first));
        assert!(pages.is_due("twitch", second));
    }

    #[test]
    fn forgets_the_address_of_a_page_whose_data_was_cleared() {
        let mut pages = PagesLeftHidden::default();
        let ticket = pages.hidden("kick");
        assert!(pages.is_due("kick", ticket));
        pages.unloaded("kick", Some("https://kick.example/live".into()));
        pages.forget("kick");

        assert_eq!(pages.shown("kick"), None);
    }

    #[test]
    fn unloading_at_once_stops_the_wait_and_reopens_it_where_it_was() {
        let mut pages = PagesLeftHidden::default();
        let ticket = pages.hidden("netflix");
        pages.unloaded("netflix", Some("https://netflix.example/watch/1".into()));

        assert_eq!(pages.waiting_count(), 0);
        assert!(!pages.is_due("netflix", ticket));
        assert_eq!(
            pages.shown("netflix").as_deref(),
            Some("https://netflix.example/watch/1")
        );
    }

    #[test]
    fn keeps_the_address_from_an_earlier_unload_when_nothing_is_left_to_unload() {
        let mut pages = PagesLeftHidden::default();
        pages.unloaded("prime", Some("https://prime.example/watch/2".into()));
        pages.unloaded("prime", None);

        assert_eq!(
            pages.shown("prime").as_deref(),
            Some("https://prime.example/watch/2")
        );
    }
}
