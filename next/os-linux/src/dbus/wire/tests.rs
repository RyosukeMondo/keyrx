#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
use super::*;

const CALLED: Call = Call {
    to: "a.b",
    path: "/x",
    interface: "c.d",
    member: "Go",
};

fn parsed(all: &[u8]) -> Option<Message> {
    let mut message = head(all)?;
    message.read_body(all)?;
    Some(message)
}

#[test]
fn what_is_written_can_be_read() {
    let bytes = written(7, CALLED, &["one", "", "drei"].map(Argument::Text));
    assert_eq!(length(&bytes), Some(bytes.len()));
    let read = parsed(&bytes).unwrap();
    assert_eq!((read.serial, read.member.as_str()), (7, "Go"));
    let texts: Vec<_> = read.body.iter().filter_map(Value::text).collect();
    assert_eq!(texts, ["one", "", "drei"]);
}

#[test]
fn arguments_of_all_kinds() {
    let hint = Some(("urgency", 2));
    let arguments = [
        Argument::Text("keyrx"),
        Argument::Number(7),
        Argument::NoTexts,
        Argument::Hint(hint),
        Argument::Signed(-1),
        Argument::Hint(None),
    ];
    let read = parsed(&written(1, CALLED, &arguments)).unwrap();
    assert_eq!(read.signature, "suasa{sv}ia{sv}");
    let [text, number, none, hint, signed, no_hint] = &read.body[..] else {
        panic!("{:?}", read.body);
    };
    assert_eq!((text.text(), number), (Some("keyrx"), &Value::Number(7)));
    assert_eq!(hint.get("urgency"), Some(&Value::Number(2)));
    assert_eq!(signed, &Value::Number(u64::from(u32::MAX)));
    assert!(none.many().is_empty() && no_hint.many().is_empty());
}

/// These would be read for ever: the length says 8 bytes, and no value takes
/// any of them.
#[test]
fn things_without_bytes_end_the_reading() {
    let mut all = vec![0; 64];
    all[0] = b'l';
    all[4] = 8;
    for signature in ["a()", "a{}", "a(())", "a(())s", "()", "a", "(", "a("] {
        let mut reader = reader(&all).unwrap();
        reader.at = 4;
        let read = reader.value(&mut { signature }, DEEPEST);
        assert_eq!(read, None, "{signature}");
    }
}

#[test]
fn a_dictionary_with_values_of_many_types() {
    let mut body = vec![0; 4];
    for (name, kind, value) in [("Active", 'b', &[1, 0, 0, 0][..]), ("T", 'q', &[5, 1])] {
        pad(&mut body, 8);
        put_text(&mut body, name);
        body.extend([1, kind as u8, 0]);
        pad(&mut body, value.len());
        body.extend(value);
    }
    // The length does not count the space before the first entry.
    let length = u32::try_from(body.len() - 8).unwrap().to_le_bytes();
    body.splice(..4, length);
    let mut reader = Reader {
        all: &body,
        at: 0,
        big: false,
    };
    let value = reader.value(&mut "a{sv}", DEEPEST).unwrap();
    assert_eq!(value.get("Active"), Some(&Value::Bool(true)));
    assert_eq!(value.get("T"), Some(&Value::Number(261)));
    assert_eq!(value.get("None"), None);
}

#[test]
fn nonsense_is_refused_and_ends() {
    let good = written(7, CALLED, &[Argument::Text("one")]);
    for at in 0..good.len() {
        assert!(parsed(good.get(..at).unwrap()).is_none(), "cut at {at}");
        for byte in [0, 1, 7, 0x7f, 0xff] {
            let mut bytes = good.clone();
            *bytes.get_mut(at).unwrap() = byte;
            // Whatever it says, it comes back without a panic.
            let _ = (length(&bytes), parsed(&bytes));
        }
    }
    let deep = "a".repeat(300);
    let zeros = vec![0; 4000];
    let mut reader = reader(b"l").unwrap();
    reader.all = &zeros;
    reader.value(&mut deep.as_str(), DEEPEST);
    assert!(reader.at < 100);
    assert_eq!(after_one("a{s(ov)}us"), Some("us"));
    assert_eq!(after_one("a{s"), None);
}
