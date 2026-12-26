//! Two keyboards of one model: the same name, and no serial number that tells
//! them apart.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod pretend;

use pretend::service::{rules, Service, KEYRX};
use pretend::{wait_until, Pretend};

/// Pulling out one of them ends its keys and nothing of the other.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn one_of_two_equal_keyboards_can_be_pulled_out() {
    for the_first_goes in [true, false] {
        let first = Pretend::new("twin");
        let second = Pretend::named(&first.name);
        let service = Service::new(KEYRX.as_ref(), &first, &[]);
        service.profile("p", &rules("A = \"B\"\nC = \"D\""));
        service.use_and_keep("p");
        wait_until("both to be held", || service.held() == 2);
        let mut out = service.output();
        let (mut goes, mut stays) = if the_first_goes {
            (first, second)
        } else {
            (second, first)
        };
        goes.down("A");
        out.expect("+B");
        stays.down("C");
        out.expect("+D");
        drop(goes);
        out.expect("-B");
        wait_until("one to be missed", || service.held() == 1);
        stays.up("C");
        stays.tap("A");
        out.expect("-D +B -B");
    }
}
