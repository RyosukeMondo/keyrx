# The outside look at the old crates, checked on the new ones

In December 2026 another model read `main` (a3c42fec): `keyrx_core`, `keyrx_daemon` and the old screens. It
reported 17 defects. The old crates are the same on this branch, byte for byte, so all 17 are still in them.
**None of the 17 is in `next/*`**, which is what gets released.

The old crates are not repaired: they go at stage 7 (`20-roadmap.md`), the old engine is the fixed measure for
`keyrx-migrate fuzz` with its defects listed in `next/migrate/src/known.rs`, and the tests of `keyrx_daemon` may
not run, because they touch real keyboards. Whoever still uses the old daemon has these defects.

| # | Defect of the old crates | In `next/*` | Held by |
|---|---|---|---|
| 1 | a layer key that means something else at its release leaves the layer on | what a key did is kept with the key (`Did`), its release undoes that | `review_2026_12.rs` |
| 2 | a one-shot key that is another modifier on a layer leaves both down | the waiting modifier ends first | the same |
| 3 | a tap-hold key keeps the settings it used first; room for 32 such keys | the rule is looked up at each press; no fixed room | the same, with 36 keys |
| 4 | two keys hold one layer, the first to go ends it | holders are counted | the same |
| 5 | an edit of the first of two keyboards reaches into the second; two layers read as one | the file is read as TOML, not line by line; scripts are never written | `edit/examples.rs`: `a_change_meets_only_its_own_keyboard_and_layer` |
| 6, 7, 8 | empty JWT secret, login that locks out the page, unlimited password tries | no network, password or token: a socket for this user only, the kernel says who asks | `private.rs`: `there_is_no_network_and_the_socket_is_private`, `another_user_gets_no_answer` |
| 9 | after one lost message all later news are dropped | each message is the whole status; who reads too slowly is cut off and asks again | `host/tests/news.rs` |
| 10, 11 | a layer let go before a waiting tap-hold key is lost for the letter between | the release waits its turn | `review_2026_12.rs`, `meaning.rs` |
| 12 | a modifier ends before the letter typed under it | keys that waited are judged by when they were pressed | the same |
| 13 | "switched" is told although switching failed | news come from the state of the loop, not from the request | `host/tests/news.rs` |
| 14 | an address with `&` is refused | there are no addresses | - |
| 15 | settings are written in place | a new file, then a rename (`host/src/files.rs`, app `replace.rs`) | their own tests |
| 16 | a known folder in `/tmp` | none; without a private folder it does not start | `options.rs`; read, no test of its own |
| 17 | of two keyboards with one serial number the wrong one is let go | a keyboard is known by its place in sysfs | `os-linux/tests/twins.rs`, pretend keyboards |

The new tests passed when they were first run. So 9 mistakes were put in on purpose, for 1, 2, 3, 4, 5, 9, 10 and
11, 12, 17, and all 9 were noticed. For the others there was no such trial this time.
